// H²CE Retrieval Module
// Implements polyglot retrieval fusion with BM25, semantic search, graph traversal

pub mod cache;

use anyhow::Result;
use tantivy::{
    collector::TopDocs,
    query::QueryParser,
    schema::*,
    Index, IndexReader, ReloadPolicy,
};
use std::path::Path;
use serde::{Deserialize, Serialize};

/// Resolution level for multi-resolution retrieval
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ResolutionLevel {
    L0AtomicFacts,      // 64-128 tokens - maximum precision
    L1SemanticParagraphs, // 256-512 tokens - coherent chunks
    L2SectionSummaries,  // 512-1024 tokens - thematic context
    L3RAPTORTree,       // Hierarchical clustering
    L4DocumentEnvelope, // Metadata + outline
}

/// Search result chunk
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredChunk {
    pub chunk_id: String, // Changed to String to support "l0_123" format
    pub content: String,
    pub score: f32,
    pub level: ResolutionLevel,
    pub document_id: String,
    pub position: Position,

    // Hierarchical navigation
    pub parent_id: Option<String>,
    pub child_ids: Vec<String>,

    // Level-specific fields
    pub title: Option<String>, // L4: Document title
    pub heading: Option<String>, // L2: Section heading
    pub source_sentence: Option<String>, // L0: Original sentence
}

/// Position within document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub section_idx: u32,
    pub paragraph_idx: u32,
    pub char_offset: u64,
    pub start_pos: u64,
    pub end_pos: u64,
}

/// BM25 search engine using Tantivy
#[derive(Clone)]
pub struct BM25Engine {
    index: Index,
    reader: IndexReader,
    schema: Schema,
}

impl BM25Engine {
    /// Create new BM25 engine with index at given path
    pub fn new<P: AsRef<Path>>(index_path: P) -> Result<Self> {
        // Define schema
        let mut schema_builder = Schema::builder();

        // Core search fields
        schema_builder.add_text_field("content", TEXT | STORED);
        schema_builder.add_text_field("document_id", STRING | STORED);

        // Multi-resolution chunking fields
        schema_builder.add_text_field("chunk_id", STRING | STORED); // Changed from u64 to support "l0_123" format
        schema_builder.add_u64_field("level", INDEXED | STORED); // 0-4 for L0-L4

        // Hierarchical relationship fields
        schema_builder.add_text_field("parent_id", STRING | STORED); // Parent chunk ID
        schema_builder.add_text_field("child_ids", TEXT | STORED); // JSON array of child IDs

        // Position fields
        schema_builder.add_u64_field("start_pos", INDEXED | STORED); // Start byte position
        schema_builder.add_u64_field("end_pos", INDEXED | STORED); // End byte position
        schema_builder.add_u64_field("char_offset", INDEXED | STORED); // Legacy compatibility

        // Level-specific fields
        schema_builder.add_text_field("title", TEXT | STORED); // L4: Document title
        schema_builder.add_text_field("heading", TEXT | STORED); // L2: Section heading
        schema_builder.add_text_field("heading_path", TEXT | STORED); // L2: JSON heading hierarchy
        schema_builder.add_text_field("source_sentence", TEXT | STORED); // L0: Original sentence
        schema_builder.add_text_field("metadata_json", TEXT | STORED); // Level-specific metadata as JSON

        // Legacy fields (for backward compatibility)
        schema_builder.add_u64_field("section_idx", INDEXED | STORED);
        schema_builder.add_u64_field("paragraph_idx", INDEXED | STORED);
        schema_builder.add_f64_field("confidence", INDEXED | STORED);

        let schema = schema_builder.build();

        // Create or open index
        let index = if index_path.as_ref().join("meta.json").exists() {
            // Index already exists, open it
            Index::open_in_dir(index_path)?
        } else {
            // Create new index
            std::fs::create_dir_all(&index_path)?;
            Index::create_in_dir(&index_path, schema.clone())?
        };

        // Create reader with auto-reload
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()?;

        Ok(Self {
            index,
            reader,
            schema,
        })
    }

    /// Search for query string, return top-k results
    pub async fn search(&self, query_str: &str, top_k: usize) -> Result<Vec<ScoredChunk>> {
        let searcher = self.reader.searcher();

        // Get content field
        let content = self.schema.get_field("content").unwrap();

        // Create query parser
        let query_parser = QueryParser::for_index(&self.index, vec![content]);
        let query = query_parser.parse_query(query_str)?;

        // Execute search
        let top_docs = searcher.search(&query, &TopDocs::with_limit(top_k))?;

        // Convert to ScoredChunks with SimHash deduplication
        let mut results = Vec::new();
        let mut seen_simhashes = std::collections::HashSet::new();

        for (_score, doc_address) in top_docs {
            let retrieved_doc = searcher.doc::<tantivy::TantivyDocument>(doc_address)?;

            // Extract fields
            let content_field = retrieved_doc
                .get_first(self.schema.get_field("content").unwrap())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let doc_id_field = retrieved_doc
                .get_first(self.schema.get_field("document_id").unwrap())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let chunk_id_field = retrieved_doc
                .get_first(self.schema.get_field("chunk_id").unwrap())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let level_field = retrieved_doc
                .get_first(self.schema.get_field("level").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(1);

            // Hierarchical fields
            let parent_id = retrieved_doc
                .get_first(self.schema.get_field("parent_id").unwrap())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let child_ids_str = retrieved_doc
                .get_first(self.schema.get_field("child_ids").unwrap())
                .and_then(|v| v.as_str())
                .unwrap_or("[]");

            let child_ids: Vec<String> = serde_json::from_str(child_ids_str).unwrap_or_default();

            // Position fields
            let section_idx = retrieved_doc
                .get_first(self.schema.get_field("section_idx").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            let paragraph_idx = retrieved_doc
                .get_first(self.schema.get_field("paragraph_idx").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            let char_offset = retrieved_doc
                .get_first(self.schema.get_field("char_offset").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let start_pos = retrieved_doc
                .get_first(self.schema.get_field("start_pos").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let end_pos = retrieved_doc
                .get_first(self.schema.get_field("end_pos").unwrap())
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            // Level-specific fields
            let title = retrieved_doc
                .get_first(self.schema.get_field("title").unwrap())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let heading = retrieved_doc
                .get_first(self.schema.get_field("heading").unwrap())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let source_sentence = retrieved_doc
                .get_first(self.schema.get_field("source_sentence").unwrap())
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let level = match level_field {
                0 => ResolutionLevel::L0AtomicFacts,
                1 => ResolutionLevel::L1SemanticParagraphs,
                2 => ResolutionLevel::L2SectionSummaries,
                3 => ResolutionLevel::L3RAPTORTree,
                4 => ResolutionLevel::L4DocumentEnvelope,
                _ => ResolutionLevel::L1SemanticParagraphs,
            };

            // Deduplicate using SimHash for near-duplicate detection
            let content_hash = simhash::simhash(&content_field);

            // Check if this content is too similar to any existing chunk
            // Hamming distance < 3 means >90% similar
            let is_duplicate = seen_simhashes.iter().any(|&existing_hash| {
                hamming_distance(content_hash, existing_hash) < 3
            });

            if !is_duplicate {
                seen_simhashes.insert(content_hash);
                results.push(ScoredChunk {
                    chunk_id: chunk_id_field,
                    content: content_field,
                    score: _score as f32,
                    level,
                    document_id: doc_id_field,
                    position: Position {
                        section_idx,
                        paragraph_idx,
                        char_offset,
                        start_pos,
                        end_pos,
                    },
                    parent_id,
                    child_ids,
                    title,
                    heading,
                    source_sentence,
                });
            }
        }

        Ok(results)
    }

    /// Get index writer for adding documents
    pub fn writer(&self) -> Result<tantivy::IndexWriter> {
        Ok(self.index.writer(50_000_000)?) // 50MB buffer
    }

    /// Get schema for field access
    pub fn schema(&self) -> &Schema {
        &self.schema
    }
}

/// Calculate Hamming distance between two u64 hashes
fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use tantivy::doc;

    #[tokio::test]
    async fn test_bm25_basic_search() -> Result<()> {
        let temp_dir = TempDir::new()?;
        let engine = BM25Engine::new(temp_dir.path())?;

        // Add a test document
        let mut writer = engine.writer()?;
        let schema = engine.schema();

        let content = schema.get_field("content").unwrap();
        let document_id = schema.get_field("document_id").unwrap();
        let chunk_id = schema.get_field("chunk_id").unwrap();
        let level = schema.get_field("level").unwrap();

        writer.add_document(doc!(
            content => "This is a test document about NEAT speciation.",
            document_id => "test_doc_1",
            chunk_id => 1u64,
            level => 1u64,
        ))?;
        writer.commit()?;
        drop(writer);

        // Reload the reader to see committed changes
        engine.reader.reload()?;

        // Search
        let results = engine.search("speciation", 10).await?;

        assert!(!results.is_empty(), "Should find results");
        assert!(results[0].content.contains("speciation"));

        Ok(())
    }
}
