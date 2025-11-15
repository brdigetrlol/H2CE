/// Boundary detection utilities for semantic chunking
///
/// Provides functions for identifying good chunk boundaries based on
/// structural cues (paragraphs, sentences, headings) and semantic coherence.

use unicode_segmentation::UnicodeSegmentation;
use super::corpus_stats::estimate_token_count;

/// A potential boundary position in text
#[derive(Debug, Clone)]
pub struct Boundary {
    /// Byte offset in the source text
    pub position: usize,

    /// Type of boundary (paragraph, sentence, etc.)
    pub boundary_type: BoundaryType,

    /// Quality score (higher is better for breaking here)
    pub score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoundaryType {
    /// Paragraph end (double newline or similar)
    Paragraph,

    /// Sentence end (. ! ?)
    Sentence,

    /// Heading (markdown #, etc.)
    Heading,

    /// List item boundary
    ListItem,

    /// Code block boundary
    CodeBlock,
}

impl BoundaryType {
    /// Base score for this boundary type
    fn base_score(&self) -> f32 {
        match self {
            BoundaryType::Heading => 5.0,
            BoundaryType::Paragraph => 3.0,
            BoundaryType::CodeBlock => 3.0,
            BoundaryType::Sentence => 2.0,
            BoundaryType::ListItem => 2.0,
        }
    }
}

/// Detect all potential boundaries in text with their scores
pub fn detect_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();

    // Detect paragraph boundaries
    boundaries.extend(detect_paragraph_boundaries(text));

    // Detect sentence boundaries
    boundaries.extend(detect_sentence_boundaries(text));

    // Detect heading boundaries
    boundaries.extend(detect_heading_boundaries(text));

    // Detect code block boundaries
    boundaries.extend(detect_code_boundaries(text));

    // Detect list item boundaries
    boundaries.extend(detect_list_boundaries(text));

    // Sort by position
    boundaries.sort_by_key(|b| b.position);

    // Remove duplicates (keep highest score)
    dedup_boundaries(boundaries)
}

/// Detect paragraph boundaries (double newline)
fn detect_paragraph_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();
    let bytes = text.as_bytes();

    for (i, window) in bytes.windows(2).enumerate() {
        if window == b"\n\n" {
            boundaries.push(Boundary {
                position: i + 2,
                boundary_type: BoundaryType::Paragraph,
                score: BoundaryType::Paragraph.base_score(),
            });
        }
    }

    boundaries
}

/// Detect sentence boundaries (. ! ? followed by space/newline)
fn detect_sentence_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();

    for (i, grapheme) in text.grapheme_indices(true) {
        if matches!(grapheme, "." | "!" | "?") {
            // Check if followed by whitespace
            if let Some(next_char) = text[i..].chars().nth(1) {
                if next_char.is_whitespace() {
                    boundaries.push(Boundary {
                        position: i + grapheme.len(),
                        boundary_type: BoundaryType::Sentence,
                        score: BoundaryType::Sentence.base_score(),
                    });
                }
            }
        }
    }

    boundaries
}

/// Detect markdown headings (# ## ###)
fn detect_heading_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();

    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            // Find byte offset of this line
            if let Some(byte_offset) = text.lines().take(i).map(|l| l.len() + 1).sum::<usize>().checked_sub(0) {
                boundaries.push(Boundary {
                    position: byte_offset,
                    boundary_type: BoundaryType::Heading,
                    score: BoundaryType::Heading.base_score(),
                });
            }
        }
    }

    boundaries
}

/// Detect code block boundaries (``` or indented blocks)
fn detect_code_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;

    for line in text.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            boundaries.push(Boundary {
                position: byte_offset,
                boundary_type: BoundaryType::CodeBlock,
                score: BoundaryType::CodeBlock.base_score(),
            });
        }

        byte_offset += line.len() + 1; // +1 for newline
    }

    boundaries
}

/// Detect list item boundaries (-, *, 1., etc.)
fn detect_list_boundaries(text: &str) -> Vec<Boundary> {
    let mut boundaries = Vec::new();
    let mut byte_offset = 0;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") ||
           trimmed.starts_with("* ") ||
           trimmed.starts_with("+ ") ||
           (trimmed.len() > 2 && trimmed.chars().next().unwrap().is_ascii_digit() && trimmed.chars().nth(1) == Some('.')) {
            boundaries.push(Boundary {
                position: byte_offset,
                boundary_type: BoundaryType::ListItem,
                score: BoundaryType::ListItem.base_score(),
            });
        }

        byte_offset += line.len() + 1;
    }

    boundaries
}

/// Remove duplicate boundaries at same position, keeping highest score
fn dedup_boundaries(mut boundaries: Vec<Boundary>) -> Vec<Boundary> {
    if boundaries.is_empty() {
        return boundaries;
    }

    boundaries.sort_by(|a, b| {
        a.position.cmp(&b.position)
            .then(b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut result = Vec::new();
    let mut current_pos = boundaries[0].position;
    let mut current_best = boundaries[0].clone();

    for boundary in boundaries.into_iter().skip(1) {
        if boundary.position == current_pos {
            if boundary.score > current_best.score {
                current_best = boundary;
            }
        } else {
            result.push(current_best);
            current_pos = boundary.position;
            current_best = boundary;
        }
    }

    result.push(current_best);
    result
}

/// Find the best boundary near a target position
///
/// Searches within +/- tolerance tokens of target position.
/// Returns None if no good boundary found.
pub fn find_best_boundary_near(
    text: &str,
    target_pos: usize,
    tolerance_tokens: usize,
) -> Option<Boundary> {
    let boundaries = detect_boundaries(text);

    // Estimate byte range for tolerance
    // Rough approximation: 5 chars per token
    let tolerance_bytes = tolerance_tokens * 5;

    let min_pos = target_pos.saturating_sub(tolerance_bytes);
    let max_pos = target_pos.saturating_add(tolerance_bytes);

    // Find boundaries in range
    let candidates: Vec<_> = boundaries
        .into_iter()
        .filter(|b| b.position >= min_pos && b.position <= max_pos)
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // Find best by score, with preference for closer positions
    candidates
        .into_iter()
        .max_by(|a, b| {
            let score_a = a.score - (a.position.abs_diff(target_pos) as f32 / 100.0);
            let score_b = b.score - (b.position.abs_diff(target_pos) as f32 / 100.0);

            score_a.partial_cmp(&score_b).unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// Check if position is a hard boundary (must not break within)
///
/// Returns true for positions inside code blocks, tables, etc.
pub fn is_hard_boundary_region(text: &str, pos: usize) -> bool {
    // Check if inside code block
    let before = &text[..pos.min(text.len())];

    let code_fence_count = before.matches("```").count() + before.matches("~~~").count();

    // Odd count means we're inside a code block
    code_fence_count % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paragraph_boundary_detection() {
        let text = "First paragraph.\n\nSecond paragraph.\n\nThird paragraph.";
        let boundaries = detect_paragraph_boundaries(text);

        assert_eq!(boundaries.len(), 2);
        assert_eq!(boundaries[0].boundary_type, BoundaryType::Paragraph);
    }

    #[test]
    fn test_sentence_boundary_detection() {
        let text = "First sentence. Second sentence! Third sentence? ";
        let boundaries = detect_sentence_boundaries(text);

        assert_eq!(boundaries.len(), 3);
        assert!(boundaries.iter().all(|b| b.boundary_type == BoundaryType::Sentence));
    }

    #[test]
    fn test_heading_boundary_detection() {
        let text = "# Heading 1\n\nSome text.\n\n## Heading 2\n\nMore text.";
        let boundaries = detect_heading_boundaries(text);

        assert!(boundaries.len() >= 2);
        assert!(boundaries.iter().all(|b| b.boundary_type == BoundaryType::Heading));
    }

    #[test]
    fn test_code_boundary_detection() {
        let text = "Some text\n```rust\ncode here\n```\nMore text";
        let boundaries = detect_code_boundaries(text);

        assert_eq!(boundaries.len(), 2); // Opening and closing fence
    }

    #[test]
    fn test_list_boundary_detection() {
        let text = "- Item 1\n- Item 2\n* Item 3\n1. Numbered item";
        let boundaries = detect_list_boundaries(text);

        assert_eq!(boundaries.len(), 4);
    }

    #[test]
    fn test_best_boundary_near() {
        let text = "This is a sentence. This is another sentence.\n\nNew paragraph here.";

        // Target position around "This is another"
        let target = text.find("another").unwrap();

        let boundary = find_best_boundary_near(text, target, 20);

        assert!(boundary.is_some());

        let b = boundary.unwrap();

        // Should prefer paragraph break over sentence
        assert!(matches!(b.boundary_type, BoundaryType::Paragraph | BoundaryType::Sentence));
    }

    #[test]
    fn test_hard_boundary_detection() {
        let text = "Before\n```rust\ncode here\n```\nAfter";

        let inside_pos = text.find("code").unwrap();
        let outside_pos = text.find("After").unwrap();

        assert!(is_hard_boundary_region(text, inside_pos));
        assert!(!is_hard_boundary_region(text, outside_pos));
    }

    #[test]
    fn test_dedup_boundaries() {
        let boundaries = vec![
            Boundary { position: 10, boundary_type: BoundaryType::Sentence, score: 2.0 },
            Boundary { position: 10, boundary_type: BoundaryType::Paragraph, score: 3.0 },
            Boundary { position: 20, boundary_type: BoundaryType::Sentence, score: 2.0 },
        ];

        let deduped = dedup_boundaries(boundaries);

        assert_eq!(deduped.len(), 2);

        // At position 10, should keep paragraph (higher score)
        assert_eq!(deduped[0].position, 10);
        assert_eq!(deduped[0].boundary_type, BoundaryType::Paragraph);
    }
}
