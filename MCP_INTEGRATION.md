# H²CE MCP Integration Guide

## Overview

H²CE exposes its multi-resolution retrieval capabilities through the Model Context Protocol (MCP). This allows Claude and other MCP clients to search your indexed documents with hierarchical precision.

## Available Tools

### 1. `h2ce_search`

Search the indexed corpus using BM25 full-text search with multi-resolution chunking.

**Parameters:**

- `query` (string, required): The search query
- `top_k` (number, optional, default: 10): Number of results to return
- `level` (string, optional, default: "all"): Resolution level filter
  - `"L0"` - Atomic facts (64-128 tokens, single propositions)
  - `"L1"` - Semantic paragraphs (256-512 tokens, coherent chunks)
  - `"L2"` - Section summaries (512-1024 tokens, compressed sections)
  - `"L4"` - Document envelopes (metadata + outline)
  - `"all"` - All levels (default)

**Example Requests:**

```
# Basic search
Use h2ce_search to find information about "dependency injection patterns"

# Limit results
Use h2ce_search with query "REST API design" and top_k 5

# Filter by level
Use h2ce_search for "algorithm complexity" at level L2 to get section summaries
```

**Response Format:**

```markdown
# H²CE Search Results

Query: "your query here"
Results: 5

---

## Result 1 (Score: 0.8542)

**Level:** L1SemanticParagraphs
**Chunk ID:** l1_23
**Document:** /path/to/document.md
**Parent:** l2_5
**Children:** 3 chunks
**Heading:** Algorithm Complexity

**Content:**

```
[The actual chunk content appears here as plain text]
```

*Position: section 2, paragraph 5, chars 1024—1536*

---
```

### 2. `h2ce_index`

Index a document or directory into the H²CE corpus.

**Status:** Implementation placeholder (returns message indicating not yet implemented)

**Parameters:**

- `path` (string, required): File or directory path to index

**Planned Functionality:**

```
# Index a single document
Use h2ce_index to add the file at "/path/to/document.md"

# Index a directory
Use h2ce_index to add all files in "/path/to/documents/"
```

## Multi-Resolution Retrieval

H²CE indexes documents at 4 different resolution levels:

### L0: Atomic Facts

- **Granularity:** 64-128 tokens
- **Content:** Single factual propositions extracted from sentences
- **Use Case:** Maximum precision, fact checking, specific detail lookup

**Example:**
```
Query: "What is Docker?"
L0 Result: "Docker is a containerization platform"
```

### L1: Semantic Paragraphs

- **Granularity:** 256-512 tokens
- **Content:** Coherent multi-sentence chunks preserving topical boundaries
- **Use Case:** Balanced context, most common retrieval level

**Example:**
```
Query: "How does Docker work?"
L1 Result: "Docker uses containers to package applications... [3-4 sentences]"
```

### L2: Section Summaries

- **Granularity:** 512-1024 tokens
- **Content:** Compressed section summaries using extractive TextRank
- **Use Case:** Broad overview, understanding section structure

**Example:**
```
Query: "Docker architecture"
L2 Result: "Docker architecture consists of... [summarized section content]"
```

### L4: Document Envelopes

- **Granularity:** Document-level metadata
- **Content:** Title, outline, high-level summary, metadata
- **Use Case:** Document discovery, navigation, understanding corpus structure

**Example:**
```
Query: "Container orchestration"
L4 Result: Title: "Docker and Kubernetes Guide"
            Summary: "Comprehensive guide to container orchestration..."
```

## Hierarchical Navigation

Each search result includes hierarchical relationship metadata:

- **parent_id**: The ID of the parent chunk (one level up)
- **child_ids**: List of child chunk IDs (one level down)

This allows navigation up and down the resolution hierarchy:

```
1. Search at L1 for specific content
2. Navigate to parent L2 for broader section context
3. Navigate to children L0 for atomic facts
4. Navigate to document L4 for overall structure
```

## Usage Patterns

### Pattern 1: Precision Search

When you need specific facts or details:

```
"Use h2ce_search with level L0 to find atomic facts about 'JWT token expiration'"
```

Retrieves only proposition-level facts, maximizing precision.

### Pattern 2: Contextual Search

When you need balanced context:

```
"Search h2ce for 'microservice communication patterns' at level L1"
```

Retrieves semantic paragraph chunks with coherent context.

### Pattern 3: Overview Search

When you need high-level understanding:

```
"Use h2ce_search at level L2 to get section summaries about 'distributed systems'"
```

Retrieves compressed section summaries for quick scanning.

### Pattern 4: Discovery Search

When you need to find relevant documents:

```
"Search h2ce at level L4 to find documents about 'neural networks'"
```

Retrieves document envelopes with titles, outlines, and summaries.

### Pattern 5: Multi-Resolution Search

When you want all granularities:

```
"Use h2ce_search for 'caching strategies' at all levels"
```

Retrieves results across L0, L1, L2, and L4, sorted by BM25 score.

## Integration Examples

### Example 1: Research Assistant

**Task:** "Help me understand dependency injection in Python"

**Approach:**
1. Search at L2 for high-level overview
2. Drill down to L1 for implementation details
3. Extract L0 facts for specific examples

```
User: "What is dependency injection?"
Claude: Uses h2ce_search("dependency injection", level="L2")
        → Returns section summaries
        Provides high-level explanation

User: "Show me a Python example"
Claude: Uses h2ce_search("dependency injection Python example", level="L1")
        → Returns semantic paragraphs with code
        Provides detailed examples

User: "What are the benefits?"
Claude: Uses h2ce_search("dependency injection benefits", level="L0")
        → Returns atomic facts
        Lists specific benefits
```

### Example 2: Codebase Navigation

**Task:** "Find all references to authentication in my docs"

**Approach:**
1. Search at L4 to find relevant documents
2. Search at L1 within those documents for specifics

```
Claude: Uses h2ce_search("authentication", level="L4", top_k=20)
        → Finds all documents mentioning authentication
        Lists document titles and summaries

Claude: Uses h2ce_search("authentication implementation", level="L1")
        → Retrieves detailed paragraphs
        Shows implementation approaches across documents
```

### Example 3: Fact Verification

**Task:** "Is this claim in my documentation?"

**Approach:**
1. Search at L0 for atomic facts
2. Verify exact claims

```
User: "Does my documentation mention that PostgreSQL supports JSON?"
Claude: Uses h2ce_search("PostgreSQL JSON support", level="L0")
        → Returns atomic propositions
        Finds: "PostgreSQL supports JSON data types"
        Confirms claim with source location
```

## Performance Considerations

### Search Speed

- **BM25 search:** ~10-50ms for typical queries
- **Index size:** ~10-20MB per 1000 documents
- **Startup time:** 1-5 seconds + corpus indexing time

### Indexing Speed

- **Multi-resolution chunking:** ~100-500ms per document
- **Initial corpus indexing:** ~2-10 documents/second
- **Memory usage:** ~50-200MB during indexing

### Best Practices

1. **Use specific queries**: BM25 works best with concrete terms
2. **Choose appropriate level**: Don't use L0 when you need overview
3. **Limit top_k**: Start with 5-10 results, increase if needed
4. **Cache results**: If asking follow-up questions, reference previous results
5. **Index incrementally**: Don't re-index entire corpus frequently

## Limitations (Current)

1. **No semantic search**: Only BM25 (keyword-based), no embedding similarity
2. **No entity linking**: Entities are not extracted or linked
3. **No graph traversal**: Can't follow entity relationships
4. **No RAPTOR tree**: L3 hierarchical clustering not yet implemented
5. **Basic deduplication**: Limited duplicate detection
6. **Single corpus**: Only one corpus path at startup

## Future Enhancements

### Week 2 (Planned)

- Semantic search with embeddings
- Hybrid retrieval (BM25 + semantic)
- Better result reranking

### Week 3 (Planned)

- Entity extraction and linking
- Knowledge graph traversal
- RAPTOR tree (L3) clustering
- Improved context assembly

### Week 4 (Planned)

- Performance optimization
- Incremental indexing
- Multi-corpus support
- Query suggestions

## Debugging

### Enable Verbose Logging

Set the `RUST_LOG` environment variable in your Claude Desktop config:

```json
{
  "env": {
    "RUST_LOG": "h2ce=debug,tantivy=info"
  }
}
```

This will show detailed logs in Claude Desktop's MCP log files.

### Common Issues

**No results found:**
- Check that corpus was indexed (look for "Indexed N documents" in logs)
- Try simpler, more specific queries
- Verify the content is actually in your indexed files

**Wrong level returns empty:**
- Not all documents have all levels (small docs may skip L2)
- Try level="all" to see what's available

**Slow searches:**
- Reduce top_k
- Consider rebuilding index (old indexes can fragment)
- Check index size (very large indexes are slower)

## Advanced Usage

### Programmatic Access

While designed for MCP, you can also use H²CE programmatically:

```rust
use h2ce::retrieval::BM25Engine;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let engine = BM25Engine::new(".h2ce_index")?;
    let results = engine.search("your query", 10).await?;

    for result in results {
        println!("{}: {}", result.chunk_id, result.content);
    }

    Ok(())
}
```

### Custom Tools

You can extend H²CE with custom MCP tools by modifying `src/mcp/tools.rs`:

```rust
// Add new tool definition in get_tools()
Tool {
    name: "h2ce_custom".to_string(),
    description: "Your custom tool".to_string(),
    input_schema: json!({ /* your schema */ }),
}

// Add handler in handle_tool_call()
"h2ce_custom" => handle_custom(params.arguments, engine).await,
```

## Support

For issues, questions, or feature requests:
- Check [INSTALL.md](INSTALL.md) for setup problems
- Review [README.md](README.md) for architecture details
- See [PROGRESS.md](PROGRESS.md) for roadmap and status
