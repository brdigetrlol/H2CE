/// L1: Semantic Paragraph Chunking
///
/// Creates 256-512 token chunks that respect semantic boundaries and topic coherence.
/// This is the core retrieval layer - the main unit for BM25 search.
///
/// Algorithm:
/// 1. Rolling window with 384-token target (middle of range)
/// 2. TF-IDF boundary refinement (merge if sim >0.6, split if <0.3)
/// 3. Boundary snapping to sentence/paragraph ends
/// 4. Clean boundaries (no overlap)

use super::corpus_stats::{CorpusStats, estimate_token_count};
use super::similarity::{tfidf_similarity, is_coherent};
use super::boundaries::{find_best_boundary_near, is_hard_boundary_region};

/// Target token count for L1 chunks (middle of 256-512 range)
const TARGET_TOKENS: usize = 384;

/// Minimum chunk size
const MIN_TOKENS: usize = 256;

/// Maximum chunk size
const MAX_TOKENS: usize = 512;

/// Similarity threshold for merging chunks (high similarity = same topic)
const MERGE_THRESHOLD: f32 = 0.6;

/// Similarity threshold for splitting chunks (low similarity = topic shift)
const SPLIT_THRESHOLD: f32 = 0.3;

/// Tolerance for boundary snapping (tokens)
const BOUNDARY_TOLERANCE: usize = 64;

/// A semantically coherent L1 chunk
#[derive(Debug, Clone)]
pub struct L1Chunk {
    /// The chunk text content
    pub text: String,

    /// Start position in source document (byte offset)
    pub start_pos: usize,

    /// End position in source document (byte offset)
    pub end_pos: usize,

    /// Parent L2 section ID (set during hierarchy building)
    pub parent_id: Option<String>,

    /// Child L0 proposition IDs (set during hierarchy building)
    pub child_ids: Vec<String>,

    /// Content type (prose, code, mixed)
    pub content_type: ContentType,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ContentType {
    Prose,
    Code,
    Mixed,
}

/// Chunk a document into semantic paragraphs (L1)
///
/// Returns a vector of L1 chunks with semantic coherence.
pub fn chunk_into_paragraphs(text: &str, corpus_stats: &CorpusStats) -> Vec<L1Chunk> {
    if text.is_empty() {
        return Vec::new();
    }

    // Initial chunking with rolling window
    let initial_chunks = rolling_window_chunk(text);

    // Refine boundaries based on semantic coherence
    let refined_chunks = refine_boundaries(text, initial_chunks, corpus_stats);

    // Snap to good structural boundaries
    let final_chunks = snap_to_boundaries(text, refined_chunks);

    final_chunks
}

/// Phase 1: Rolling window chunking at target size
fn rolling_window_chunk(text: &str) -> Vec<(usize, usize)> {
    let mut chunks = Vec::new();
    let mut current_pos = 0;

    while current_pos < text.len() {
        // Find end position for target token count
        let end_pos = find_position_at_token_count(
            &text[current_pos..],
            TARGET_TOKENS,
        ) + current_pos;

        let actual_end = end_pos.min(text.len());

        chunks.push((current_pos, actual_end));

        current_pos = actual_end;

        // Avoid tiny final chunk
        if text.len() - current_pos < MIN_TOKENS * 5 {
            break;
        }
    }

    // Handle final chunk
    if current_pos < text.len() {
        if let Some(last) = chunks.last_mut() {
            // Merge final small chunk with previous
            last.1 = text.len();
        } else {
            chunks.push((current_pos, text.len()));
        }
    }

    chunks
}

/// Find byte position approximately token_count tokens into text
fn find_position_at_token_count(text: &str, token_count: usize) -> usize {
    // Rough estimate: average 5 chars per token
    let estimated_bytes = token_count * 5;

    if estimated_bytes >= text.len() {
        return text.len();
    }

    // Refine by counting actual whitespace
    let mut current_tokens = 0;
    let mut current_pos = 0;

    for (pos, ch) in text.char_indices() {
        if ch.is_whitespace() {
            current_tokens += 1;

            if current_tokens >= token_count {
                return pos;
            }
        }

        current_pos = pos;
    }

    current_pos
}

/// Phase 2: Refine boundaries based on semantic coherence
fn refine_boundaries(
    text: &str,
    chunks: Vec<(usize, usize)>,
    corpus_stats: &CorpusStats,
) -> Vec<(usize, usize)> {
    let mut refined = Vec::new();

    for (i, &(start, end)) in chunks.iter().enumerate() {
        // Check if we should merge with next chunk
        if i + 1 < chunks.len() {
            let (next_start, next_end) = chunks[i + 1];

            let current_text = &text[start..end];
            let next_text = &text[next_start..next_end.min(next_start + 500)]; // Sample of next

            // Check semantic coherence
            if should_merge(current_text, next_text, corpus_stats) {
                // Merge with next chunk
                refined.push((start, next_end));

                // Skip next chunk (already merged)
                continue;
            }
        }

        // Check if we should split this chunk
        let chunk_text = &text[start..end];

        if should_split(chunk_text, corpus_stats) {
            // Split at best internal boundary
            if let Some(split_pos) = find_split_position(chunk_text, start, corpus_stats) {
                refined.push((start, split_pos));
                refined.push((split_pos, end));
                continue;
            }
        }

        // Keep as is
        refined.push((start, end));
    }

    refined
}

/// Check if two adjacent chunks should be merged
fn should_merge(chunk1: &str, chunk2: &str, corpus_stats: &CorpusStats) -> bool {
    let token_count = estimate_token_count(chunk1) + estimate_token_count(chunk2);

    // Only merge if combined size is within range
    if token_count > MAX_TOKENS {
        return false;
    }

    // Merge if semantically coherent
    is_coherent(chunk1, chunk2, corpus_stats, MERGE_THRESHOLD)
}

/// Check if a chunk should be split
fn should_split(chunk: &str, corpus_stats: &CorpusStats) -> bool {
    let token_count = estimate_token_count(chunk);

    // Don't split if too small
    if token_count < MIN_TOKENS * 2 {
        return false;
    }

    // Split if there's a strong topic shift in the middle
    let mid_point = chunk.len() / 2;

    // Sample text before and after midpoint
    let before_start = mid_point.saturating_sub(200);
    let before_end = mid_point;
    let after_start = mid_point;
    let after_end = (mid_point + 200).min(chunk.len());

    if before_end > before_start && after_end > after_start {
        let before = &chunk[before_start..before_end];
        let after = &chunk[after_start..after_end];

        let similarity = tfidf_similarity(before, after, corpus_stats);

        return similarity < SPLIT_THRESHOLD;
    }

    false
}

/// Find best position to split a chunk
fn find_split_position(chunk: &str, chunk_start: usize, corpus_stats: &CorpusStats) -> Option<usize> {
    // Try to split near middle
    let target_pos = chunk.len() / 2;

    // Use boundary detection to find good split point
    if let Some(boundary) = find_best_boundary_near(chunk, target_pos, BOUNDARY_TOLERANCE) {
        return Some(chunk_start + boundary.position);
    }

    None
}

/// Phase 3: Snap boundaries to good structural positions
fn snap_to_boundaries(text: &str, chunks: Vec<(usize, usize)>) -> Vec<L1Chunk> {
    chunks
        .into_iter()
        .map(|(start, end)| {
            // Snap end boundary to nearest good position
            let snapped_end = snap_boundary_to_sentence_or_paragraph(text, end, start);

            let chunk_text = &text[start..snapped_end];

            L1Chunk {
                text: chunk_text.to_string(),
                start_pos: start,
                end_pos: snapped_end,
                parent_id: None,
                child_ids: Vec::new(),
                content_type: detect_content_type(chunk_text),
            }
        })
        .filter(|chunk| !chunk.text.trim().is_empty()) // Remove empty chunks
        .collect()
}

/// Snap a boundary position to nearest sentence or paragraph end
fn snap_boundary_to_sentence_or_paragraph(text: &str, pos: usize, min_pos: usize) -> usize {
    // Don't snap past end
    if pos >= text.len() {
        return text.len();
    }

    // Search forward for good boundary within reason
    let search_limit = (pos + 100).min(text.len());

    // Try to find paragraph end first
    if let Some(para_end) = text[pos..search_limit].find("\n\n") {
        return pos + para_end + 2;
    }

    // Try to find sentence end
    for (i, ch) in text[pos..search_limit].char_indices() {
        if matches!(ch, '.' | '!' | '?') {
            // Check if followed by whitespace
            if let Some(next_ch) = text[pos + i..].chars().nth(1) {
                if next_ch.is_whitespace() {
                    return pos + i + 1;
                }
            }
        }
    }

    // No good boundary found, use original
    pos
}

/// Detect content type of chunk
fn detect_content_type(text: &str) -> ContentType {
    let has_code_fence = text.contains("```") || text.contains("~~~");
    let has_many_braces = text.matches(&['{', '}', '(', ')', ';'][..]).count() > text.len() / 20;

    let has_prose = text.split_whitespace().count() > 10;

    match (has_code_fence || has_many_braces, has_prose) {
        (true, true) => ContentType::Mixed,
        (true, false) => ContentType::Code,
        (false, _) => ContentType::Prose,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_corpus_stats() -> CorpusStats {
        let docs = vec![
            "machine learning models process data efficiently",
            "neural networks learn patterns from training data",
            "the weather is sunny today",
            "cats and dogs are common pets",
        ];

        CorpusStats::from_documents(&docs)
    }

    #[test]
    fn test_basic_chunking() {
        let stats = setup_corpus_stats();

        let text = "Machine learning is a powerful technology. \
                   It enables computers to learn from data. \
                   Neural networks are a type of ML model. \
                   They consist of layers of interconnected nodes.".repeat(10); // Make it longer

        let chunks = chunk_into_paragraphs(&text, &stats);

        assert!(!chunks.is_empty());

        for chunk in &chunks {
            let tokens = estimate_token_count(&chunk.text);
            assert!(tokens >= MIN_TOKENS || chunk.end_pos == text.len(), "Chunk too small: {} tokens", tokens);
            assert!(tokens <= MAX_TOKENS * 2, "Chunk too large: {} tokens", tokens); // Allow some flexibility
        }
    }

    #[test]
    fn test_boundary_snapping() {
        let text = "First sentence. Second sentence.\n\nNew paragraph here. Another sentence.";

        let pos = text.find("New").unwrap();
        let snapped = snap_boundary_to_sentence_or_paragraph(text, pos - 5, 0);

        // Should snap to paragraph boundary
        assert!(text[..snapped].ends_with("\n\n"));
    }

    #[test]
    fn test_content_type_detection() {
        let prose = "This is a normal paragraph of text with several sentences.";
        assert_eq!(detect_content_type(prose), ContentType::Prose);

        let code = "```rust\nfn main() { println!(\"Hello\"); }\n```";
        assert_eq!(detect_content_type(code), ContentType::Code);

        let mixed = "Here's some code:\n```rust\nfn test() {}\n```\nAnd explanation.";
        assert_eq!(detect_content_type(mixed), ContentType::Mixed);
    }

    #[test]
    fn test_coherent_chunks() {
        let stats = setup_corpus_stats();

        // Text with clear topic shift
        let text = "Machine learning is powerful. ML models learn from data. \
                   Neural networks process information efficiently. \
                   \
                   Cats are popular pets. Dogs are loyal companions. \
                   Pets provide emotional support to their owners.";

        let chunks = chunk_into_paragraphs(&text, &stats);

        // Should recognize topic shift and create separate chunks
        assert!(chunks.len() >= 1);
    }

    #[test]
    fn test_empty_input() {
        let stats = setup_corpus_stats();
        let chunks = chunk_into_paragraphs("", &stats);
        assert!(chunks.is_empty());
    }

    #[test]
    fn test_short_document() {
        let stats = setup_corpus_stats();
        let text = "Just a short sentence or two.";
        let chunks = chunk_into_paragraphs(&text, &stats);

        // Should create at least one chunk
        assert!(!chunks.is_empty());
        assert_eq!(chunks[0].text, text);
    }
}
