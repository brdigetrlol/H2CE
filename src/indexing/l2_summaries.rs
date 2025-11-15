/// L2: Section Summaries using TextRank
///
/// Creates 512-1024 token extractive summaries of document sections.
/// Uses TextRank algorithm (PageRank on sentence similarity graph).
///
/// Algorithm:
/// 1. Detect sections (split on headings, 256-4096 token range)
/// 2. Build sentence similarity graph (Jaccard similarity)
/// 3. Run PageRank (damping=0.85, 20 iterations)
/// 4. Extract top sentences (30-50% compression)
/// 5. Reorder by original position

use super::corpus_stats::estimate_token_count;
use super::similarity::jaccard_similarity;
use super::l0_propositions::segment_sentences;
use std::collections::HashMap;

/// Target summary size range
const MIN_SUMMARY_TOKENS: usize = 512;
const MAX_SUMMARY_TOKENS: usize = 1024;

/// Minimum section size to summarize
const MIN_SECTION_TOKENS: usize = 256;

/// Maximum section size (split if larger)
const MAX_SECTION_TOKENS: usize = 4096;

/// TextRank parameters
const DAMPING_FACTOR: f32 = 0.85;
const PAGERANK_ITERATIONS: usize = 20;
const MIN_EDGE_WEIGHT: f32 = 0.1;

/// Target compression ratio (30-50% of original)
const MIN_COMPRESSION_RATIO: f32 = 0.3;
const MAX_COMPRESSION_RATIO: f32 = 0.5;

/// A summarized section (L2 chunk)
#[derive(Debug, Clone)]
pub struct L2Summary {
    /// The summary text (extracted sentences)
    pub summary: String,

    /// Original full section text
    pub full_text: String,

    /// Section heading (if any)
    pub heading: Option<String>,

    /// Section heading hierarchy path (e.g., ["Chapter 1", "Section 1.1"])
    pub heading_path: Vec<String>,

    /// Start position in document
    pub start_pos: usize,

    /// End position in document
    pub end_pos: usize,

    /// Child L1 chunk IDs (set during hierarchy building)
    pub child_ids: Vec<String>,

    /// Parent L4 document ID
    pub parent_id: Option<String>,
}

/// Create section summaries from a document
pub fn create_section_summaries(text: &str) -> Vec<L2Summary> {
    // Detect sections
    let sections = detect_sections(text);

    // Summarize each section
    sections
        .into_iter()
        .filter_map(|(heading, heading_path, start, end)| {
            let section_text = &text[start..end];

            // Skip very short sections
            if estimate_token_count(section_text) < MIN_SECTION_TOKENS {
                return None;
            }

            // Summarize
            let summary = summarize_section(section_text);

            Some(L2Summary {
                summary,
                full_text: section_text.to_string(),
                heading,
                heading_path,
                start_pos: start,
                end_pos: end,
                child_ids: Vec::new(),
                parent_id: None,
            })
        })
        .collect()
}

/// Detect sections in a document (split on headings)
fn detect_sections(text: &str) -> Vec<(Option<String>, Vec<String>, usize, usize)> {
    let mut sections = Vec::new();
    let mut current_start = 0;
    let mut current_heading = None;
    let mut current_path = Vec::new();

    let lines: Vec<_> = text.lines().collect();
    let mut byte_offset = 0;

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();

        // Check if this is a heading
        if trimmed.starts_with('#') {
            // Save previous section
            if byte_offset > current_start {
                sections.push((
                    current_heading.clone(),
                    current_path.clone(),
                    current_start,
                    byte_offset,
                ));
            }

            // Extract heading text and level
            let level = trimmed.chars().take_while(|&c| c == '#').count();
            let heading_text = trimmed.trim_start_matches('#').trim().to_string();

            // Update heading path
            if level <= current_path.len() {
                current_path.truncate(level - 1);
            }
            current_path.push(heading_text.clone());

            current_heading = Some(heading_text);
            current_start = byte_offset + line.len() + 1;
        }

        byte_offset += line.len() + 1; // +1 for newline
    }

    // Add final section
    if text.len() > current_start {
        sections.push((current_heading, current_path, current_start, text.len()));
    }

    // If no headings found, treat entire document as one section
    if sections.is_empty() {
        sections.push((None, Vec::new(), 0, text.len()));
    }

    sections
}

/// Summarize a section using TextRank
fn summarize_section(text: &str) -> String {
    // Segment into sentences
    let sentences = segment_sentences(text);

    if sentences.is_empty() {
        return String::new();
    }

    // If already small enough, return as-is
    let total_tokens = estimate_token_count(text);
    if total_tokens <= MAX_SUMMARY_TOKENS {
        return text.to_string();
    }

    // Build similarity graph
    let graph = build_sentence_graph(&sentences);

    // Run PageRank
    let scores = pagerank(&graph, sentences.len());

    // Select top sentences
    let selected = select_top_sentences(&sentences, &scores, total_tokens);

    // Reorder by original position and join
    selected.join(" ")
}

/// Build sentence similarity graph
fn build_sentence_graph(sentences: &[String]) -> Vec<Vec<(usize, f32)>> {
    let n = sentences.len();
    let mut graph = vec![Vec::new(); n];

    for i in 0..n {
        for j in (i + 1)..n {
            let similarity = jaccard_similarity(&sentences[i], &sentences[j]);

            if similarity > MIN_EDGE_WEIGHT {
                graph[i].push((j, similarity));
                graph[j].push((i, similarity));
            }
        }
    }

    graph
}

/// Run PageRank algorithm on sentence graph
fn pagerank(graph: &[Vec<(usize, f32)>], n: usize) -> Vec<f32> {
    // Initialize scores uniformly
    let mut scores = vec![1.0 / n as f32; n];
    let mut new_scores = vec![0.0; n];

    for _ in 0..PAGERANK_ITERATIONS {
        // Compute new scores
        for i in 0..n {
            let mut sum = 0.0;

            // Sum contributions from neighbors
            for &(j, weight) in &graph[i] {
                // Normalize by outgoing degree
                let out_degree: f32 = graph[j].iter().map(|(_, w)| w).sum();

                if out_degree > 0.0 {
                    sum += (scores[j] * weight) / out_degree;
                }
            }

            new_scores[i] = (1.0 - DAMPING_FACTOR) / n as f32 + DAMPING_FACTOR * sum;
        }

        // Swap scores
        std::mem::swap(&mut scores, &mut new_scores);
    }

    scores
}

/// Select top sentences based on PageRank scores
fn select_top_sentences(sentences: &[String], scores: &[f32], total_tokens: usize) -> Vec<String> {
    // Create (index, score, sentence) tuples
    let mut ranked: Vec<_> = sentences
        .iter()
        .enumerate()
        .map(|(i, s)| (i, scores[i], s))
        .collect();

    // Sort by score (descending)
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Target token count (30-50% compression)
    let target_tokens = (total_tokens as f32 * MAX_COMPRESSION_RATIO) as usize;
    let min_tokens = (total_tokens as f32 * MIN_COMPRESSION_RATIO) as usize;

    // Select sentences until we reach target
    let mut selected = Vec::new();
    let mut current_tokens = 0;

    for (idx, _score, sentence) in ranked {
        let sentence_tokens = estimate_token_count(sentence);

        if current_tokens + sentence_tokens > target_tokens && current_tokens >= min_tokens {
            break;
        }

        selected.push((idx, sentence.clone()));
        current_tokens += sentence_tokens;
    }

    // Reorder by original position
    selected.sort_by_key(|(idx, _)| *idx);

    selected.into_iter().map(|(_, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_section_detection() {
        let text = "# Heading 1\n\nContent 1.\n\n## Heading 2\n\nContent 2.\n\n# Heading 3\n\nContent 3.";

        let sections = detect_sections(text);

        assert!(sections.len() >= 3);

        // Check heading path
        assert_eq!(sections[0].0, Some("Heading 1".to_string()));
        assert_eq!(sections[1].0, Some("Heading 2".to_string()));
        assert_eq!(sections[1].1, vec!["Heading 1", "Heading 2"]);
    }

    #[test]
    fn test_section_detection_no_headings() {
        let text = "Just some plain text without any headings.";

        let sections = detect_sections(text);

        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].0, None);
    }

    #[test]
    fn test_textrank_summarization() {
        let text = "Machine learning is powerful. \
                   It enables computers to learn from data. \
                   Neural networks are a type of ML. \
                   They consist of layers. \
                   Deep learning uses many layers. \
                   This improves performance significantly. \
                   Training requires large datasets. \
                   GPUs accelerate the training process.";

        let summary = summarize_section(text);

        assert!(!summary.is_empty());

        // Summary should be shorter than original
        assert!(summary.len() < text.len());

        // Summary should contain some original sentences
        assert!(text.contains(&summary.split('.').next().unwrap()));
    }

    #[test]
    fn test_pagerank() {
        // Simple 3-node graph: 0 <-> 1, 1 <-> 2
        let graph = vec![
            vec![(1, 1.0)],
            vec![(0, 1.0), (2, 1.0)],
            vec![(1, 1.0)],
        ];

        let scores = pagerank(&graph, 3);

        // Node 1 (center) should have highest score
        assert!(scores[1] > scores[0]);
        assert!(scores[1] > scores[2]);
    }

    #[test]
    fn test_sentence_graph_building() {
        let sentences = vec![
            "Machine learning is powerful".to_string(),
            "ML enables computers to learn".to_string(),
            "Cats are cute animals".to_string(),
        ];

        let graph = build_sentence_graph(&sentences);

        // First two sentences should be connected (similar)
        assert!(!graph[0].is_empty());

        // Third sentence should have fewer connections
        assert!(graph[2].len() <= graph[0].len());
    }

    #[test]
    fn test_create_summaries() {
        let text = "# Introduction\n\n\
                   Machine learning is a powerful technology. \
                   It enables computers to learn from data and make predictions. \
                   This has applications in many fields.\n\n\
                   ## History\n\n\
                   ML has been developed over decades. \
                   Early work focused on simple algorithms. \
                   Modern deep learning emerged in the 2010s.";

        let summaries = create_section_summaries(text);

        assert!(!summaries.is_empty());

        for summary in &summaries {
            assert!(!summary.summary.is_empty());
            assert!(summary.heading.is_some());
        }
    }

    #[test]
    fn test_short_section_passthrough() {
        let short_text = "This is a very short section with just one sentence.";

        let summary = summarize_section(short_text);

        // Should return original text for short sections
        assert_eq!(summary, short_text);
    }
}
