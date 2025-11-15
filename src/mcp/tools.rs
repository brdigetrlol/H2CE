/// MCP Tools Implementation
///
/// Defines and implements the H²CE MCP tools for multi-resolution retrieval.

use super::protocol::{Tool, ToolsCallParams, ToolsCallResult, ToolResponseContent};
use crate::retrieval::{BM25Engine, cache::CachedBM25Engine, ResolutionLevel};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Get list of available MCP tools
pub fn get_tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "h2ce_search".to_string(),
            description: "Search the indexed corpus using multi-resolution BM25 retrieval. \
                         Returns chunks at different granularities (L0=atomic facts, L1=paragraphs, \
                         L2=summaries, L4=documents) with hierarchical relationships.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Search query string"
                    },
                    "top_k": {
                        "type": "number",
                        "description": "Number of results to return (default: 10)",
                        "default": 10
                    },
                    "level": {
                        "type": "string",
                        "enum": ["L0", "L1", "L2", "L4", "all"],
                        "description": "Resolution level filter: L0 (atomic facts), L1 (paragraphs), \
                                       L2 (summaries), L4 (documents), or 'all' (default)",
                        "default": "all"
                    }
                },
                "required": ["query"]
            }),
        },
        Tool {
            name: "h2ce_index".to_string(),
            description: "Index a document or directory into the H²CE corpus. \
                         Performs multi-resolution chunking (L0-L4) and adds to the search index.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "File or directory path to index"
                    }
                },
                "required": ["path"]
            }),
        },
    ]
}

/// Handle tools/call request
pub async fn handle_tool_call(
    params: ToolsCallParams,
    engine: &CachedBM25Engine,
) -> Result<ToolsCallResult> {
    match params.name.as_str() {
        "h2ce_search" => handle_search(params.arguments, engine).await,
        "h2ce_index" => handle_index(params.arguments, engine).await,
        _ => Ok(ToolsCallResult::error(format!(
            "Unknown tool: {}",
            params.name
        ))),
    }
}

/// Parameters for h2ce_search tool
#[derive(Debug, Deserialize)]
struct SearchParams {
    query: String,
    #[serde(default = "default_top_k")]
    top_k: usize,
    #[serde(default = "default_level")]
    level: String,
}

fn default_top_k() -> usize {
    10
}

fn default_level() -> String {
    "all".to_string()
}

/// Handle h2ce_search tool
async fn handle_search(
    arguments: Option<Value>,
    engine: &CachedBM25Engine,
) -> Result<ToolsCallResult> {
    // Parse parameters
    let params: SearchParams = match arguments {
        Some(args) => serde_json::from_value(args)
            .map_err(|e| anyhow::anyhow!("Invalid search parameters: {}", e))?,
        None => {
            return Ok(ToolsCallResult::error(
                "Missing required parameter: query".to_string(),
            ))
        }
    };

    // Perform search
    match engine.search(&params.query, params.top_k).await {
        Ok(results) => {
            // Filter by level if specified
            let filtered_results: Vec<_> = if params.level == "all" {
                results
            } else {
                results
                    .into_iter()
                    .filter(|r| {
                        let level_str = format!("{:?}", r.level);
                        level_str.contains(&params.level.to_uppercase())
                    })
                    .collect()
            };

            // Format results
            let output = format_search_results(&params.query, &filtered_results);

            Ok(ToolsCallResult::success(output))
        }
        Err(e) => Ok(ToolsCallResult::error(format!("Search failed: {}", e))),
    }
}

/// Format search results for human-readable output
fn format_search_results(
    query: &str,
    results: &[crate::retrieval::ScoredChunk],
) -> String {
    let mut output = String::new();

    output.push_str(&format!(
        "# H²CE Search Results\n\nQuery: \"{}\"\nResults: {}\n\n",
        query,
        results.len()
    ));

    if results.is_empty() {
        output.push_str("No results found.\n");
        return output;
    }

    output.push_str("---\n\n");

    for (i, result) in results.iter().enumerate() {
        output.push_str(&format!("## Result {} (Score: {:.4})\n\n", i + 1, result.score));

        // Metadata
        output.push_str(&format!("**Level:** {:?}\n", result.level));
        output.push_str(&format!("**Chunk ID:** {}\n", result.chunk_id));
        output.push_str(&format!("**Document:** {}\n", result.document_id));

        if let Some(parent) = &result.parent_id {
            output.push_str(&format!("**Parent:** {}\n", parent));
        }

        if !result.child_ids.is_empty() {
            output.push_str(&format!("**Children:** {} chunks\n", result.child_ids.len()));
        }

        if let Some(title) = &result.title {
            output.push_str(&format!("**Title:** {}\n", title));
        }

        if let Some(heading) = &result.heading {
            output.push_str(&format!("**Heading:** {}\n", heading));
        }

        // Content
        output.push_str("\n**Content:**\n\n");
        output.push_str(&format!("```\n{}\n```\n\n", result.content));

        // Position info
        output.push_str(&format!(
            "*Position: section {}, paragraph {}, chars {}—{}*\n\n",
            result.position.section_idx,
            result.position.paragraph_idx,
            result.position.start_pos,
            result.position.end_pos
        ));

        output.push_str("---\n\n");
    }

    output
}

/// Parameters for h2ce_index tool
#[derive(Debug, Deserialize)]
struct IndexParams {
    path: String,
}

/// Handle h2ce_index tool
async fn handle_index(
    arguments: Option<Value>,
    engine: &CachedBM25Engine,
) -> Result<ToolsCallResult> {
    // Parse parameters
    let params: IndexParams = match arguments {
        Some(args) => serde_json::from_value(args)
            .map_err(|e| anyhow::anyhow!("Invalid index parameters: {}", e))?,
        None => {
            return Ok(ToolsCallResult::error(
                "Missing required parameter: path".to_string(),
            ))
        }
    };

    // Create ingester (use underlying engine, not cached wrapper)
    let ingester = match crate::indexing::DocumentIngester::new(engine.engine().clone()) {
        Ok(ing) => ing,
        Err(e) => return Ok(ToolsCallResult::error(format!("Failed to create ingester: {}", e))),
    };

    let path = std::path::Path::new(&params.path);

    // Index file or directory
    let result = if path.is_file() {
        match ingester.ingest_document(path).await {
            Ok(_) => format!("✓ Successfully indexed file: {}", params.path),
            Err(e) => return Ok(ToolsCallResult::error(format!("Failed to index file: {}", e))),
        }
    } else if path.is_dir() {
        match ingester.ingest_directory(path).await {
            Ok(count) => format!("✓ Successfully indexed {} files from directory: {}", count, params.path),
            Err(e) => return Ok(ToolsCallResult::error(format!("Failed to index directory: {}", e))),
        }
    } else {
        return Ok(ToolsCallResult::error(format!("Path not found: {}", params.path)));
    };

    Ok(ToolsCallResult::success(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_tools() {
        let tools = get_tools();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].name, "h2ce_search");
        assert_eq!(tools[1].name, "h2ce_index");
    }

    #[test]
    fn test_search_params_parse() {
        let json = json!({
            "query": "test query",
            "top_k": 5,
            "level": "L1"
        });

        let params: SearchParams = serde_json::from_value(json).unwrap();
        assert_eq!(params.query, "test query");
        assert_eq!(params.top_k, 5);
        assert_eq!(params.level, "L1");
    }

    #[test]
    fn test_search_params_defaults() {
        let json = json!({
            "query": "test query"
        });

        let params: SearchParams = serde_json::from_value(json).unwrap();
        assert_eq!(params.top_k, 10);
        assert_eq!(params.level, "all");
    }
}
