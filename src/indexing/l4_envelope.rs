/// L4: Document Envelope
///
/// Extracts document-level metadata, outline, and high-level summary.
/// Provides quick document overview for retrieval and navigation.

use super::corpus_stats::estimate_token_count;
use std::collections::HashMap;

/// Document envelope (L4)
#[derive(Debug, Clone)]
pub struct L4Envelope {
    /// Document title
    pub title: String,

    /// Document metadata
    pub metadata: DocumentMetadata,

    /// Document outline (heading hierarchy)
    pub outline: Vec<OutlineNode>,

    /// High-level summary
    pub summary: String,

    /// Child L2 section IDs
    pub child_ids: Vec<String>,
}

/// Document metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DocumentMetadata {
    /// Author (if extractable)
    pub author: Option<String>,

    /// Date (if extractable)
    pub date: Option<String>,

    /// Document type
    pub doc_type: DocumentType,

    /// Primary topics/keywords
    pub topics: Vec<String>,

    /// Total token count
    pub token_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DocumentType {
    Prose,
    Code,
    Mixed,
    Documentation,
}

/// Outline node (heading)
#[derive(Debug, Clone)]
pub struct OutlineNode {
    /// Heading level (1-6)
    pub level: usize,

    /// Heading text
    pub text: String,

    /// Byte position in document
    pub position: usize,

    /// Child headings
    pub children: Vec<OutlineNode>,
}

/// Extract document envelope
pub fn extract_envelope(text: &str, file_path: Option<&str>) -> L4Envelope {
    // Extract title
    let title = extract_title(text, file_path);

    // Extract metadata
    let metadata = extract_metadata(text);

    // Generate outline
    let outline = extract_outline(text);

    // Create summary
    let summary = create_summary(text);

    L4Envelope {
        title,
        metadata,
        outline,
        summary,
        child_ids: Vec::new(),
    }
}

/// Extract document title
fn extract_title(text: &str, file_path: Option<&str>) -> String {
    // Try to find first heading
    for line in text.lines().take(20) {
        let trimmed = line.trim();

        if trimmed.starts_with('#') {
            return trimmed.trim_start_matches('#').trim().to_string();
        }
    }

    // Try first line if it looks like a title
    if let Some(first_line) = text.lines().next() {
        if first_line.len() < 100 && !first_line.contains('.') {
            return first_line.trim().to_string();
        }
    }

    // Fallback to filename
    if let Some(path) = file_path {
        if let Some(name) = path.rsplit('/').next() {
            return name.trim_end_matches(".md")
                .trim_end_matches(".txt")
                .to_string();
        }
    }

    "Untitled Document".to_string()
}

/// Extract document metadata
fn extract_metadata(text: &str) -> DocumentMetadata {
    // Detect document type
    let doc_type = detect_document_type(text);

    // Extract author from front matter or common patterns
    let author = extract_author(text);

    // Extract date
    let date = extract_date(text);

    // Extract topics (simple keyword extraction)
    let topics = extract_topics(text);

    // Count tokens
    let token_count = estimate_token_count(text);

    DocumentMetadata {
        author,
        date,
        doc_type,
        topics,
        token_count,
    }
}

/// Detect document type
fn detect_document_type(text: &str) -> DocumentType {
    let has_code = text.contains("```") || text.contains("fn ") || text.contains("def ") || text.contains("class ");
    let has_headings = text.lines().any(|l| l.trim_start().starts_with('#'));

    let code_density = text.matches(&['{', '}', '(', ')', ';'][..]).count() as f32 / text.len() as f32;

    if has_headings && code_density < 0.05 {
        DocumentType::Documentation
    } else if code_density > 0.1 {
        if has_headings {
            DocumentType::Mixed
        } else {
            DocumentType::Code
        }
    } else {
        DocumentType::Prose
    }
}

/// Extract author from document
fn extract_author(text: &str) -> Option<String> {
    // Look for "Author: " or "By: " in first few lines
    for line in text.lines().take(10) {
        let lower = line.to_lowercase();

        if lower.starts_with("author:") || lower.starts_with("by:") {
            return Some(line.split(':').nth(1)?.trim().to_string());
        }
    }

    None
}

/// Extract date from document
fn extract_date(text: &str) -> Option<String> {
    // Look for "Date: " or "Published: " in first few lines
    for line in text.lines().take(10) {
        let lower = line.to_lowercase();

        if lower.starts_with("date:") || lower.starts_with("published:") {
            return Some(line.split(':').nth(1)?.trim().to_string());
        }
    }

    None
}

/// Extract primary topics/keywords
fn extract_topics(text: &str) -> Vec<String> {
    // Very simple: extract words from headings
    let mut topics = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim_start();

        if trimmed.starts_with('#') {
            let heading = trimmed.trim_start_matches('#').trim();

            // Split into words and add
            for word in heading.split_whitespace() {
                if word.len() > 3 {
                    topics.push(word.to_lowercase());
                }
            }
        }
    }

    // Limit to top 10
    topics.truncate(10);
    topics
}

/// Extract outline from document
fn extract_outline(text: &str) -> Vec<OutlineNode> {
    let mut outline = Vec::new();
    let mut byte_offset = 0;

    for line in text.lines() {
        let trimmed = line.trim_start();

        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|&c| c == '#').count();
            let heading_text = trimmed.trim_start_matches('#').trim().to_string();

            outline.push(OutlineNode {
                level,
                text: heading_text,
                position: byte_offset,
                children: Vec::new(),
            });
        }

        byte_offset += line.len() + 1;
    }

    // Build hierarchy (simplified: just track top 3 levels)
    build_outline_hierarchy(outline)
}

/// Build hierarchical outline structure
fn build_outline_hierarchy(nodes: Vec<OutlineNode>) -> Vec<OutlineNode> {
    if nodes.is_empty() {
        return Vec::new();
    }

    let mut root = Vec::new();
    let mut stack: Vec<OutlineNode> = Vec::new();

    for node in nodes {
        // Pop stack until we find appropriate parent
        while let Some(top) = stack.last() {
            if top.level < node.level {
                break;
            }
            let popped = stack.pop().unwrap();

            if let Some(parent) = stack.last_mut() {
                parent.children.push(popped);
            } else {
                root.push(popped);
            }
        }

        stack.push(node);
    }

    // Flush remaining stack
    while let Some(node) = stack.pop() {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else {
            root.push(node);
        }
    }

    root
}

/// Create high-level document summary
fn create_summary(text: &str) -> String {
    let lines: Vec<_> = text.lines().collect();

    if lines.is_empty() {
        return String::new();
    }

    // Try to extract first paragraph
    let mut first_para = String::new();

    for line in &lines {
        if line.trim().is_empty() {
            if !first_para.is_empty() {
                break;
            }
            continue;
        }

        // Skip headings
        if line.trim_start().starts_with('#') {
            continue;
        }

        first_para.push_str(line);
        first_para.push(' ');

        // Stop if we have enough
        if estimate_token_count(&first_para) >= 200 {
            break;
        }
    }

    // Try to get last paragraph for conclusion
    let mut last_para = String::new();

    for line in lines.iter().rev().take(20) {
        if line.trim().is_empty() {
            if !last_para.is_empty() {
                break;
            }
            continue;
        }

        if line.trim_start().starts_with('#') {
            continue;
        }

        last_para.insert_str(0, line);
        last_para.insert(0, ' ');

        if estimate_token_count(&last_para) >= 100 {
            break;
        }
    }

    // Combine
    if !first_para.is_empty() && !last_para.is_empty() && first_para != last_para {
        format!("{} ... {}", first_para.trim(), last_para.trim())
    } else if !first_para.is_empty() {
        first_para.trim().to_string()
    } else {
        // Fallback: first 200 tokens
        let tokens: Vec<_> = text.split_whitespace().take(200).collect();
        tokens.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_title_extraction() {
        let text = "# My Document\n\nSome content here.";
        let title = extract_title(text, None);

        assert_eq!(title, "My Document");
    }

    #[test]
    fn test_title_from_filename() {
        let text = "Some content without heading.";
        let title = extract_title(text, Some("/path/to/document.md"));

        assert_eq!(title, "document");
    }

    #[test]
    fn test_document_type_detection() {
        let doc_text = "# Documentation\n\nThis explains how to use the API.";
        assert_eq!(detect_document_type(doc_text), DocumentType::Documentation);

        let code_text = "fn main() {\n    println!(\"Hello\");\n}";
        assert_eq!(detect_document_type(code_text), DocumentType::Code);

        let mixed_text = "# Code Example\n\n```rust\nfn test() {}\n```\n\nExplanation here.";
        assert_eq!(detect_document_type(mixed_text), DocumentType::Mixed);
    }

    #[test]
    fn test_author_extraction() {
        let text = "Author: John Doe\n\nDocument content.";
        let metadata = extract_metadata(text);

        assert_eq!(metadata.author, Some("John Doe".to_string()));
    }

    #[test]
    fn test_outline_extraction() {
        let text = "# Chapter 1\n\n## Section 1.1\n\n## Section 1.2\n\n# Chapter 2\n\n## Section 2.1";

        let outline = extract_outline(text);

        assert_eq!(outline.len(), 2); // Two top-level chapters
        assert_eq!(outline[0].text, "Chapter 1");
        assert_eq!(outline[0].children.len(), 2); // Two subsections
    }

    #[test]
    fn test_summary_creation() {
        let text = "This is the introduction paragraph with important information.\n\n\
                   Middle content here.\n\n\
                   This is the conclusion paragraph with final thoughts.";

        let summary = create_summary(text);

        assert!(!summary.is_empty());
        assert!(summary.contains("introduction") || summary.contains("conclusion"));
    }

    #[test]
    fn test_topic_extraction() {
        let text = "# Machine Learning\n\n## Neural Networks\n\n## Deep Learning";
        let topics = extract_topics(text);

        assert!(topics.contains(&"machine".to_string()));
        assert!(topics.contains(&"learning".to_string()));
    }

    #[test]
    fn test_full_envelope_extraction() {
        let text = "# Test Document\n\nAuthor: Alice\n\nThis is a test document about machine learning.\n\n## Introduction\n\nML is powerful.";

        let envelope = extract_envelope(text, Some("test.md"));

        assert_eq!(envelope.title, "Test Document");
        assert_eq!(envelope.metadata.author, Some("Alice".to_string()));
        assert!(!envelope.outline.is_empty());
        assert!(!envelope.summary.is_empty());
    }
}
