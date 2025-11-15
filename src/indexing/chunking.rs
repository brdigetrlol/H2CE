/// Multi-Resolution Chunking Orchestrator
///
/// Coordinates the chunking pipeline across all 5 granularity levels:
/// - L0: Atomic facts (64-128 tokens)
/// - L1: Semantic paragraphs (256-512 tokens)
/// - L2: Section summaries (512-1024 tokens)
/// - L3: RAPTOR tree (deferred to Phase 2)
/// - L4: Document envelope (metadata + outline)
///
/// This is the main entry point for document indexing.

use std::sync::Arc;
use super::corpus_stats::CorpusStats;
use super::l0_propositions::{extract_propositions, L0Proposition};
use super::l1_paragraphs::{chunk_into_paragraphs, L1Chunk};
use super::l2_summaries::{create_section_summaries, L2Summary};
use super::l4_envelope::{extract_envelope, L4Envelope};

/// Complete multi-resolution chunk hierarchy for a document
#[derive(Debug, Clone)]
pub struct ChunkHierarchy {
    /// L4: Document envelope
    pub l4: L4Envelope,

    /// L2: Section summaries
    pub l2_chunks: Vec<L2Summary>,

    /// L1: Semantic paragraphs
    pub l1_chunks: Vec<L1Chunk>,

    /// L0: Atomic facts/propositions
    pub l0_chunks: Vec<L0Proposition>,

    /// Original document ID
    pub document_id: String,
}

/// Multi-resolution chunker
pub struct MultiResolutionChunker {
    /// Shared corpus statistics for similarity computation
    corpus_stats: Arc<CorpusStats>,
}

impl MultiResolutionChunker {
    /// Create a new multi-resolution chunker
    pub fn new(corpus_stats: Arc<CorpusStats>) -> Self {
        Self { corpus_stats }
    }

    /// Chunk a document into multi-resolution hierarchy
    ///
    /// This is the main entry point for document processing.
    /// Returns a complete hierarchy with all levels (L0-L4) and
    /// parent-child relationships established.
    pub fn chunk_document(
        &self,
        text: &str,
        document_id: String,
        file_path: Option<&str>,
    ) -> ChunkHierarchy {
        // L4: Extract document envelope
        let l4 = extract_envelope(text, file_path);

        // L2: Create section summaries
        let mut l2_chunks = create_section_summaries(text);

        // L1: Chunk into semantic paragraphs
        let mut l1_chunks = chunk_into_paragraphs(text, &self.corpus_stats);

        // L0: Extract atomic propositions
        let mut l0_chunks = Vec::new();

        for l1_chunk in &l1_chunks {
            let propositions = extract_propositions(&l1_chunk.text);
            l0_chunks.extend(propositions);
        }

        // Build hierarchical relationships
        self.build_relationships(&mut l4.clone(), &mut l2_chunks, &mut l1_chunks, &mut l0_chunks);

        ChunkHierarchy {
            l4,
            l2_chunks,
            l1_chunks,
            l0_chunks,
            document_id,
        }
    }

    /// Build parent-child relationships between chunk levels
    fn build_relationships(
        &self,
        l4: &mut L4Envelope,
        l2_chunks: &mut [L2Summary],
        l1_chunks: &mut [L1Chunk],
        l0_chunks: &mut [L0Proposition],
    ) {
        // L4 -> L2: Document envelope contains all sections
        l4.child_ids = (0..l2_chunks.len())
            .map(|i| format!("l2_{}", i))
            .collect();

        // L2 -> L1: Assign L1 chunks to their parent sections
        for (l2_idx, l2) in l2_chunks.iter_mut().enumerate() {
            let l2_id = format!("l2_{}", l2_idx);

            for (l1_idx, l1) in l1_chunks.iter_mut().enumerate() {
                // Check if L1 chunk falls within this L2 section
                if l1.start_pos >= l2.start_pos && l1.end_pos <= l2.end_pos {
                    l1.parent_id = Some(l2_id.clone());
                    l2.child_ids.push(format!("l1_{}", l1_idx));
                }
            }
        }

        // L1 -> L0: Assign propositions to their parent chunks
        for (l1_idx, l1) in l1_chunks.iter_mut().enumerate() {
            let l1_id = format!("l1_{}", l1_idx);

            for (l0_idx, l0) in l0_chunks.iter_mut().enumerate() {
                // Check if proposition came from this chunk
                // (simplified: assign based on source text containment)
                if l1.text.contains(&l0.text) {
                    l0.parent_id = Some(l1_id.clone());
                    l1.child_ids.push(format!("l0_{}", l0_idx));
                }
            }
        }
    }
}

/// Configuration for chunking behavior
#[derive(Debug, Clone)]
pub struct ChunkingConfig {
    /// Whether to include L0 propositions (can be disabled for performance)
    pub include_l0: bool,

    /// Whether to include L2 summaries
    pub include_l2: bool,

    /// Whether to include L4 envelope
    pub include_l4: bool,
}

impl Default for ChunkingConfig {
    fn default() -> Self {
        Self {
            include_l0: true,
            include_l2: true,
            include_l4: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_corpus_stats() -> Arc<CorpusStats> {
        let docs = vec![
            "machine learning models process data efficiently",
            "neural networks learn patterns from training data",
            "the weather is sunny today",
        ];

        Arc::new(CorpusStats::from_documents(&docs))
    }

    #[test]
    fn test_full_chunking_pipeline() {
        let stats = create_test_corpus_stats();
        let chunker = MultiResolutionChunker::new(stats);

        let text = "# Machine Learning Guide\n\n\
                   Machine learning is a powerful technology. \
                   It enables computers to learn from data and make predictions.\n\n\
                   ## Neural Networks\n\n\
                   Neural networks are inspired by biological neurons. \
                   They consist of layers of interconnected nodes.";

        let hierarchy = chunker.chunk_document(text, "doc1".to_string(), Some("ml_guide.md"));

        // Verify all levels created
        assert_eq!(hierarchy.l4.title, "Machine Learning Guide");
        assert!(!hierarchy.l2_chunks.is_empty(), "Should have L2 sections");
        assert!(!hierarchy.l1_chunks.is_empty(), "Should have L1 paragraphs");
        assert!(!hierarchy.l0_chunks.is_empty(), "Should have L0 propositions");
    }

    #[test]
    fn test_hierarchical_relationships() {
        let stats = create_test_corpus_stats();
        let chunker = MultiResolutionChunker::new(stats);

        let text = "# Document\n\nFirst paragraph with content.\n\nSecond paragraph with more content.";

        let hierarchy = chunker.chunk_document(text, "doc2".to_string(), None);

        // L4 should have children
        assert!(!hierarchy.l4.child_ids.is_empty());

        // L1 chunks should have parent IDs
        for l1 in &hierarchy.l1_chunks {
            assert!(l1.parent_id.is_some() || hierarchy.l2_chunks.is_empty());
        }

        // L0 propositions should have parent IDs
        for l0 in &hierarchy.l0_chunks {
            assert!(l0.parent_id.is_some() || hierarchy.l1_chunks.is_empty());
        }
    }

    #[test]
    fn test_empty_document() {
        let stats = create_test_corpus_stats();
        let chunker = MultiResolutionChunker::new(stats);

        let hierarchy = chunker.chunk_document("", "empty".to_string(), None);

        // Should still create L4 envelope
        assert!(!hierarchy.l4.title.is_empty());

        // Other levels should be empty
        assert!(hierarchy.l1_chunks.is_empty());
        assert!(hierarchy.l0_chunks.is_empty());
    }

    #[test]
    fn test_short_document() {
        let stats = create_test_corpus_stats();
        let chunker = MultiResolutionChunker::new(stats);

        let text = "Just a single short sentence about machine learning.";

        let hierarchy = chunker.chunk_document(text, "short".to_string(), None);

        // Should create at least L4 and L1
        assert!(!hierarchy.l4.title.is_empty());
        assert!(!hierarchy.l1_chunks.is_empty());
    }

    #[test]
    fn test_code_document() {
        let stats = create_test_corpus_stats();
        let chunker = MultiResolutionChunker::new(stats);

        let text = "# Code Example\n\n```rust\nfn main() {\n    println!(\"Hello\");\n}\n```\n\nThis function prints hello.";

        let hierarchy = chunker.chunk_document(text, "code".to_string(), None);

        // Should handle mixed content
        assert!(!hierarchy.l1_chunks.is_empty());

        // Document type should be detected
        use crate::indexing::l4_envelope::DocumentType;
        assert!(matches!(
            hierarchy.l4.metadata.doc_type,
            DocumentType::Mixed | DocumentType::Code
        ));
    }
}
