// H²CE Indexing Module
// Handles document ingestion and multi-resolution index construction

// Core chunking infrastructure
pub mod corpus_stats;
pub mod similarity;
pub mod boundaries;

// Multi-resolution chunking levels
pub mod l0_propositions;
pub mod l1_paragraphs;
pub mod l2_summaries;
pub mod l4_envelope;

// Main chunking orchestrator
pub mod chunking;

// Future modules (Phase 2+)
pub mod embeddings;
pub mod entities;

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::fs;
use tantivy::{doc, IndexWriter};

use crate::retrieval::{ResolutionLevel, BM25Engine};

/// Document metadata extracted during ingestion
#[derive(Debug, Clone)]
pub struct DocumentMetadata {
    pub path: PathBuf,
    pub title: String,
    pub doc_type: DocumentType,
}

/// Type of document being indexed
#[derive(Debug, Clone)]
pub enum DocumentType {
    Markdown,
    Python,
    Rust,
    Text,
    Other(String),
}

/// Handles document ingestion and indexing
pub struct DocumentIngester {
    engine: BM25Engine,
}

impl DocumentIngester {
    pub fn new(engine: BM25Engine) -> Result<Self> {
        Ok(Self { engine })
    }

    /// Ingest a single document file
    pub async fn ingest_document(&self, path: &Path) -> Result<()> {
        // Read file contents
        let content = fs::read_to_string(path)
            .context(format!("Failed to read file: {:?}", path))?;

        let document_id = path.to_string_lossy().to_string();

        // Create corpus stats for TF-IDF computation
        // Note: In production, this should be maintained globally across documents
        let corpus_stats = std::sync::Arc::new(corpus_stats::CorpusStats::from_documents(&[&content]));

        // Create multi-resolution chunker
        let chunker = chunking::MultiResolutionChunker::new(corpus_stats);

        // Generate full hierarchy
        let hierarchy = chunker.chunk_document(
            &content,
            document_id.clone(),
            Some(path.to_str().unwrap())
        );

        // Get index writer
        let mut writer = self.engine.writer()?;

        // Index L4 envelope
        self.add_l4_to_index(&mut writer, &hierarchy.l4, &document_id)?;

        // Index all L2 summaries
        for (idx, l2) in hierarchy.l2_chunks.iter().enumerate() {
            self.add_l2_to_index(&mut writer, l2, &document_id, idx)?;
        }

        // Index all L1 chunks
        for (idx, l1) in hierarchy.l1_chunks.iter().enumerate() {
            self.add_l1_to_index(&mut writer, l1, &document_id, idx)?;
        }

        // Index all L0 propositions
        for (idx, l0) in hierarchy.l0_chunks.iter().enumerate() {
            self.add_l0_to_index(&mut writer, l0, &document_id, idx)?;
        }

        // Commit all changes
        writer.commit()?;

        println!("✓ Indexed {} with {} L0, {} L1, {} L2 chunks",
            path.file_name().unwrap().to_string_lossy(),
            hierarchy.l0_chunks.len(),
            hierarchy.l1_chunks.len(),
            hierarchy.l2_chunks.len()
        );

        Ok(())
    }

    /// Ingest all files in a directory recursively
    pub async fn ingest_directory(&self, dir_path: &Path) -> Result<usize> {
        let mut count = 0;

        for entry in fs::read_dir(dir_path)
            .context(format!("Failed to read directory: {:?}", dir_path))?
        {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Recurse into subdirectories
                count += Box::pin(self.ingest_directory(&path)).await?;
            } else if path.is_file() {
                // Check if file should be indexed
                if Self::should_index_file(&path) {
                    match self.ingest_document(&path).await {
                        Ok(_) => {
                            count += 1;
                            println!("✓ Indexed: {:?}", path);
                        }
                        Err(e) => {
                            eprintln!("✗ Failed to index {:?}: {}", path, e);
                        }
                    }
                }
            }
        }

        Ok(count)
    }

    /// Simple sentence-based chunking (temporary, Day 1-2)
    fn simple_chunk(&self, text: &str) -> Vec<String> {
        // Split on sentence boundaries (simple heuristic)
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();

        for line in text.lines() {
            let line = line.trim();

            if line.is_empty() {
                // Empty line = paragraph boundary
                if !current_chunk.is_empty() {
                    chunks.push(current_chunk.clone());
                    current_chunk.clear();
                }
            } else {
                // Add line to current chunk
                if !current_chunk.is_empty() {
                    current_chunk.push(' ');
                }
                current_chunk.push_str(line);

                // Split if chunk is getting large (> 512 tokens ≈ 2048 chars)
                if current_chunk.len() > 2048 {
                    chunks.push(current_chunk.clone());
                    current_chunk.clear();
                }
            }
        }

        // Add final chunk
        if !current_chunk.is_empty() {
            chunks.push(current_chunk);
        }

        chunks
    }

    /// Add L4 document envelope to index
    fn add_l4_to_index(
        &self,
        writer: &mut IndexWriter,
        l4: &crate::indexing::l4_envelope::L4Envelope,
        document_id: &str,
    ) -> Result<()> {
        let schema = self.engine.schema();

        let doc = doc!(
            schema.get_field("content").unwrap() => format!("{}\n\n{}", l4.title, l4.summary),
            schema.get_field("document_id").unwrap() => document_id,
            schema.get_field("chunk_id").unwrap() => "l4_root",
            schema.get_field("level").unwrap() => 4u64,
            schema.get_field("parent_id").unwrap() => "",
            schema.get_field("child_ids").unwrap() => serde_json::to_string(&l4.child_ids)?,
            schema.get_field("title").unwrap() => l4.title.as_str(),
            schema.get_field("heading").unwrap() => "",
            schema.get_field("heading_path").unwrap() => "[]",
            schema.get_field("source_sentence").unwrap() => "",
            schema.get_field("metadata_json").unwrap() => serde_json::to_string(&l4.metadata)?,
            schema.get_field("start_pos").unwrap() => 0u64,
            schema.get_field("end_pos").unwrap() => 0u64,
            schema.get_field("char_offset").unwrap() => 0u64,
            schema.get_field("section_idx").unwrap() => 0u64,
            schema.get_field("paragraph_idx").unwrap() => 0u64,
            schema.get_field("confidence").unwrap() => 1.0f64,
        );

        writer.add_document(doc)?;
        Ok(())
    }

    /// Add L2 section summary to index
    fn add_l2_to_index(
        &self,
        writer: &mut IndexWriter,
        l2: &crate::indexing::l2_summaries::L2Summary,
        document_id: &str,
        idx: usize,
    ) -> Result<()> {
        let schema = self.engine.schema();

        let chunk_id = format!("l2_{}", idx);
        let heading_text = l2.heading.as_ref().map(|s| s.as_str()).unwrap_or("");

        let doc = doc!(
            schema.get_field("content").unwrap() => l2.summary.as_str(),
            schema.get_field("document_id").unwrap() => document_id,
            schema.get_field("chunk_id").unwrap() => chunk_id.as_str(),
            schema.get_field("level").unwrap() => 2u64,
            schema.get_field("parent_id").unwrap() => "l4_root",
            schema.get_field("child_ids").unwrap() => serde_json::to_string(&l2.child_ids)?,
            schema.get_field("title").unwrap() => "",
            schema.get_field("heading").unwrap() => heading_text,
            schema.get_field("heading_path").unwrap() => serde_json::to_string(&l2.heading_path)?,
            schema.get_field("source_sentence").unwrap() => "",
            schema.get_field("metadata_json").unwrap() => serde_json::to_string(&serde_json::json!({
                "full_text_length": l2.full_text.len()
            }))?,
            schema.get_field("start_pos").unwrap() => l2.start_pos as u64,
            schema.get_field("end_pos").unwrap() => l2.end_pos as u64,
            schema.get_field("char_offset").unwrap() => l2.start_pos as u64,
            schema.get_field("section_idx").unwrap() => idx as u64,
            schema.get_field("paragraph_idx").unwrap() => 0u64,
            schema.get_field("confidence").unwrap() => 1.0f64,
        );

        writer.add_document(doc)?;
        Ok(())
    }

    /// Add L1 semantic paragraph to index
    fn add_l1_to_index(
        &self,
        writer: &mut IndexWriter,
        l1: &crate::indexing::l1_paragraphs::L1Chunk,
        document_id: &str,
        idx: usize,
    ) -> Result<()> {
        let schema = self.engine.schema();

        let chunk_id = format!("l1_{}", idx);
        let parent_id = l1.parent_id.as_ref().map(|s| s.as_str()).unwrap_or("");

        let doc = doc!(
            schema.get_field("content").unwrap() => l1.text.as_str(),
            schema.get_field("document_id").unwrap() => document_id,
            schema.get_field("chunk_id").unwrap() => chunk_id.as_str(),
            schema.get_field("level").unwrap() => 1u64,
            schema.get_field("parent_id").unwrap() => parent_id,
            schema.get_field("child_ids").unwrap() => serde_json::to_string(&l1.child_ids)?,
            schema.get_field("title").unwrap() => "",
            schema.get_field("heading").unwrap() => "",
            schema.get_field("heading_path").unwrap() => "[]",
            schema.get_field("source_sentence").unwrap() => "",
            schema.get_field("metadata_json").unwrap() => serde_json::to_string(&serde_json::json!({
                "content_type": format!("{:?}", l1.content_type)
            }))?,
            schema.get_field("start_pos").unwrap() => l1.start_pos as u64,
            schema.get_field("end_pos").unwrap() => l1.end_pos as u64,
            schema.get_field("char_offset").unwrap() => l1.start_pos as u64,
            schema.get_field("section_idx").unwrap() => 0u64,
            schema.get_field("paragraph_idx").unwrap() => idx as u64,
            schema.get_field("confidence").unwrap() => 1.0f64,
        );

        writer.add_document(doc)?;
        Ok(())
    }

    /// Add L0 atomic proposition to index
    fn add_l0_to_index(
        &self,
        writer: &mut IndexWriter,
        l0: &crate::indexing::l0_propositions::L0Proposition,
        document_id: &str,
        idx: usize,
    ) -> Result<()> {
        let schema = self.engine.schema();

        let chunk_id = format!("l0_{}", idx);
        let parent_id = l0.parent_id.as_ref().map(|s| s.as_str()).unwrap_or("");

        let doc = doc!(
            schema.get_field("content").unwrap() => l0.text.as_str(),
            schema.get_field("document_id").unwrap() => document_id,
            schema.get_field("chunk_id").unwrap() => chunk_id.as_str(),
            schema.get_field("level").unwrap() => 0u64,
            schema.get_field("parent_id").unwrap() => parent_id,
            schema.get_field("child_ids").unwrap() => "[]", // L0 has no children
            schema.get_field("title").unwrap() => "",
            schema.get_field("heading").unwrap() => "",
            schema.get_field("heading_path").unwrap() => "[]",
            schema.get_field("source_sentence").unwrap() => l0.source_sentence.as_str(),
            schema.get_field("metadata_json").unwrap() => "{}",
            schema.get_field("start_pos").unwrap() => 0u64,
            schema.get_field("end_pos").unwrap() => 0u64,
            schema.get_field("char_offset").unwrap() => l0.position as u64,
            schema.get_field("section_idx").unwrap() => 0u64,
            schema.get_field("paragraph_idx").unwrap() => 0u64,
            schema.get_field("confidence").unwrap() => 1.0f64,
        );

        writer.add_document(doc)?;
        Ok(())
    }

    /// Detect document type from file extension
    fn detect_document_type(path: &Path) -> DocumentType {
        match path.extension().and_then(|s| s.to_str()) {
            Some("md") | Some("markdown") => DocumentType::Markdown,
            Some("py") => DocumentType::Python,
            Some("rs") => DocumentType::Rust,
            Some("txt") => DocumentType::Text,
            Some(ext) => DocumentType::Other(ext.to_string()),
            None => DocumentType::Other("unknown".to_string()),
        }
    }

    /// Extract title from document
    fn extract_title(path: &Path, content: &str) -> String {
        // Try to find markdown heading
        for line in content.lines().take(10) {
            let line = line.trim();
            if line.starts_with("# ") {
                return line.trim_start_matches('#').trim().to_string();
            }
        }

        // Fall back to filename
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string()
    }

    /// Check if file should be indexed
    fn should_index_file(path: &Path) -> bool {
        // Index text-based files only
        match path.extension().and_then(|s| s.to_str()) {
            Some("md") | Some("markdown") | Some("txt") |
            Some("py") | Some("rs") | Some("js") | Some("ts") |
            Some("json") | Some("toml") | Some("yaml") | Some("yml") => true,
            _ => false,
        }
    }
}
