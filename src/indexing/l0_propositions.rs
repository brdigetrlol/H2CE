/// L0: Atomic Fact Extraction
///
/// Extracts proposition-based atomic facts from sentences using rule-based methods.
/// Target: 64-128 tokens per proposition, each representing a single factual claim.
///
/// Algorithm:
/// 1. Sentence segmentation
/// 2. Clause splitting on conjunctions
/// 3. List expansion
/// 4. Simplified coreference resolution
/// 5. Proposition validation

use unicode_segmentation::UnicodeSegmentation;
use super::corpus_stats::estimate_token_count;

/// Coordinating conjunctions that indicate clause boundaries
const COORD_CONJ: &[&str] = &[", and ", ", but ", ", or ", ", so ", ", nor ", ", yet "];

/// Subordinating conjunctions
const SUBORD_CONJ: &[&str] = &["because ", "since ", "although ", "while ", "whereas ", "if ", "unless ", "when ", "where "];

/// Common verbs for proposition validation (subset)
const COMMON_VERBS: &[&str] = &[
    "is", "are", "was", "were", "be", "been", "being",
    "has", "have", "had", "do", "does", "did",
    "can", "could", "will", "would", "shall", "should", "may", "might", "must",
    "make", "get", "go", "come", "take", "see", "know", "think", "use",
    "find", "give", "tell", "work", "call", "try", "ask", "need", "feel", "become",
    "leave", "put", "mean", "keep", "let", "begin", "seem", "help", "talk", "turn",
    "start", "show", "hear", "play", "run", "move", "live", "believe", "bring",
    "happen", "write", "provide", "sit", "stand", "lose", "pay", "meet", "include",
    "continue", "set", "learn", "change", "lead", "understand", "watch", "follow",
    "stop", "create", "speak", "read", "allow", "add", "spend", "grow", "open",
    "walk", "win", "offer", "remember", "love", "consider", "appear", "buy", "serve",
    "die", "send", "expect", "build", "stay", "fall", "cut", "reach", "kill", "remain",
];

/// An atomic fact/proposition
#[derive(Debug, Clone)]
pub struct L0Proposition {
    /// The proposition text
    pub text: String,

    /// Parent L1 chunk ID (set during hierarchy building)
    pub parent_id: Option<String>,

    /// Source sentence for context
    pub source_sentence: String,

    /// Position in parent chunk
    pub position: usize,
}

/// Extract atomic propositions from a text chunk
pub fn extract_propositions(text: &str) -> Vec<L0Proposition> {
    let mut propositions = Vec::new();

    // Segment into sentences
    let sentences = segment_sentences(text);

    let mut byte_position = 0;

    for sentence in sentences {
        // Extract propositions from this sentence
        let props = extract_from_sentence(&sentence);

        for prop_text in props {
            propositions.push(L0Proposition {
                text: prop_text,
                parent_id: None,
                source_sentence: sentence.clone(),
                position: byte_position,
            });
        }

        byte_position += sentence.len();
    }

    propositions
}

/// Segment text into sentences
pub fn segment_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current_sentence = String::new();

    for grapheme in text.graphemes(true) {
        current_sentence.push_str(grapheme);

        // Check for sentence end
        if matches!(grapheme, "." | "!" | "?") {
            // Trim and add if non-empty
            let trimmed = current_sentence.trim().to_string();

            if !trimmed.is_empty() && !is_abbreviation(&trimmed) {
                sentences.push(trimmed);
                current_sentence.clear();
            }
        }
    }

    // Add final sentence if any
    let trimmed = current_sentence.trim().to_string();
    if !trimmed.is_empty() {
        sentences.push(trimmed);
    }

    sentences
}

/// Check if sentence ends with common abbreviation (to avoid false splits)
fn is_abbreviation(sentence: &str) -> bool {
    let common_abbrev = &["Dr.", "Mr.", "Mrs.", "Ms.", "Prof.", "Sr.", "Jr.", "etc.", "e.g.", "i.e.", "vs."];

    common_abbrev.iter().any(|abbrev| sentence.ends_with(abbrev))
}

/// Extract propositions from a single sentence
fn extract_from_sentence(sentence: &str) -> Vec<String> {
    let mut propositions = vec![sentence.to_string()];

    // Split on coordinating conjunctions
    propositions = propositions
        .into_iter()
        .flat_map(|s| split_on_patterns(&s, COORD_CONJ))
        .collect();

    // Split on subordinating conjunctions
    propositions = propositions
        .into_iter()
        .flat_map(|s| split_on_patterns(&s, SUBORD_CONJ))
        .collect();

    // Split on semicolons
    propositions = propositions
        .into_iter()
        .flat_map(|s| s.split(';').map(|p| p.trim().to_string()).collect::<Vec<_>>())
        .collect();

    // Expand lists
    propositions = propositions
        .into_iter()
        .flat_map(|s| expand_lists(&s))
        .collect();

    // Perform simple coreference resolution
    propositions = resolve_coreferences(&propositions, sentence);

    // Filter and validate
    propositions
        .into_iter()
        .filter(|p| is_valid_proposition(p))
        .collect()
}

/// Split text on given patterns
fn split_on_patterns(text: &str, patterns: &[&str]) -> Vec<String> {
    let mut result = vec![text.to_string()];

    for pattern in patterns {
        result = result
            .into_iter()
            .flat_map(|s| {
                s.split(pattern)
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect();
    }

    result
}

/// Expand lists into separate propositions
///
/// "X uses A, B, and C" → ["X uses A", "X uses B", "X uses C"]
fn expand_lists(text: &str) -> Vec<String> {
    // Detect list pattern: "Subject Verb Item1, Item2, and Item3"
    // Simplified heuristic: look for ", and " or ", or " with 2+ commas before it

    let comma_count = text.matches(',').count();

    if comma_count >= 2 && (text.contains(", and ") || text.contains(", or ")) {
        // Try to parse as list
        if let Some((prefix, list_part)) = text.rsplit_once(" and ") {
            // Split list items
            let items: Vec<_> = prefix.split(',').map(|s| s.trim()).collect();

            if items.len() >= 2 {
                let last_item = list_part.trim();

                // Find the verb phrase (everything before first comma)
                if let Some(first_comma) = prefix.find(',') {
                    let base = &prefix[..first_comma];

                    // Create propositions
                    let mut props = Vec::new();

                    // Add all items except last
                    for item in &items[1..] {
                        props.push(format!("{} {}", base, item.trim()));
                    }

                    // Add last item
                    props.push(format!("{} {}", base, last_item));

                    return props;
                }
            }
        }
    }

    // Not a list, return as-is
    vec![text.to_string()]
}

/// Resolve simple coreferences within sentence
fn resolve_coreferences(propositions: &[String], source: &str) -> Vec<String> {
    if propositions.len() < 2 {
        return propositions.to_vec();
    }

    // Extract subject from first proposition (very simple heuristic)
    let first = &propositions[0];
    let subject = extract_subject(first);

    let mut resolved = vec![first.clone()];

    for prop in &propositions[1..] {
        let resolved_prop = if starts_with_pronoun(prop) {
            // Replace pronoun with subject
            replace_pronoun(prop, &subject)
        } else {
            prop.clone()
        };

        resolved.push(resolved_prop);
    }

    resolved
}

/// Extract subject from proposition (first noun phrase before verb)
fn extract_subject(text: &str) -> String {
    // Very simple: take first 2-3 words before a verb
    let words: Vec<_> = text.split_whitespace().collect();

    for (i, word) in words.iter().enumerate() {
        if is_verb(word) && i > 0 {
            return words[..i].join(" ");
        }
    }

    // Fallback: first 2 words
    words.iter().take(2).copied().collect::<Vec<_>>().join(" ")
}

/// Check if text starts with pronoun
fn starts_with_pronoun(text: &str) -> bool {
    let pronouns = &["it", "they", "this", "that", "these", "those", "he", "she"];

    let first_word = text.split_whitespace().next().unwrap_or("");

    pronouns.contains(&first_word.to_lowercase().as_str())
}

/// Replace pronoun with subject
fn replace_pronoun(text: &str, subject: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();

    if words.is_empty() {
        return text.to_string();
    }

    // Replace first word (pronoun) with subject
    let mut result = vec![subject];
    result.extend(words.iter().skip(1).copied());

    result.join(" ")
}

/// Check if proposition is valid
fn is_valid_proposition(text: &str) -> bool {
    let tokens: Vec<_> = text.split_whitespace().collect();

    // Minimum length: 3 tokens (subject-verb-object)
    if tokens.len() < 3 {
        return false;
    }

    // Maximum length: 128 tokens
    if tokens.len() > 128 {
        return false;
    }

    // Must contain at least one verb
    if !contains_verb(text) {
        return false;
    }

    // Filter out common fragments
    let text_lower = text.to_lowercase();
    if text_lower.starts_with("and ") || text_lower.starts_with("but ") || text_lower.starts_with("or ") {
        return false;
    }

    true
}

/// Check if text contains a verb
fn contains_verb(text: &str) -> bool {
    let words: Vec<_> = text.split_whitespace().map(|w| w.to_lowercase()).collect();

    words.iter().any(|word| is_verb(word))
}

/// Check if word is a verb (heuristic using common verb list)
fn is_verb(word: &str) -> bool {
    let clean = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();

    COMMON_VERBS.contains(&clean.as_str()) ||
        clean.ends_with("ing") ||
        clean.ends_with("ed") ||
        clean.ends_with("es") ||
        clean.ends_with("s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sentence_segmentation() {
        let text = "First sentence. Second sentence! Third sentence?";
        let sentences = segment_sentences(text);

        assert_eq!(sentences.len(), 3);
        assert_eq!(sentences[0], "First sentence.");
    }

    #[test]
    fn test_abbreviation_handling() {
        let text = "Dr. Smith works here. He is a professor.";
        let sentences = segment_sentences(text);

        // Should not split on "Dr."
        assert_eq!(sentences.len(), 2);
    }

    #[test]
    fn test_conjunction_splitting() {
        let sentence = "Docker is fast, and it uses containers.";
        let props = extract_from_sentence(sentence);

        assert!(props.len() >= 2);
        assert!(props[0].contains("Docker is fast"));
    }

    #[test]
    fn test_list_expansion() {
        let text = "H2CE uses Tantivy, Tokio, and Petgraph";
        let expanded = expand_lists(text);

        assert!(expanded.len() >= 3);
        assert!(expanded.iter().all(|p| p.contains("H2CE uses")));
    }

    #[test]
    fn test_coreference_resolution() {
        let propositions = vec!["Rust is fast".to_string(), "it compiles to native code".to_string()];
        let source = "Rust is fast, it compiles to native code.";

        let resolved = resolve_coreferences(&propositions, source);

        assert!(resolved[1].contains("Rust"));
    }

    #[test]
    fn test_proposition_validation() {
        assert!(is_valid_proposition("Docker uses containers efficiently"));
        assert!(!is_valid_proposition("and also")); // Too short + starts with "and"
        assert!(!is_valid_proposition("some random stuff only")); // No clear verb
        assert!(is_valid_proposition("The system processes data")); // Has verb
    }

    #[test]
    fn test_verb_detection() {
        assert!(is_verb("uses"));
        assert!(is_verb("running"));
        assert!(is_verb("processed"));
        assert!(is_verb("is"));
        assert!(!is_verb("docker"));
    }

    #[test]
    fn test_extract_propositions() {
        let text = "Docker is a containerization platform. It enables fast deployment and scaling.";
        let props = extract_propositions(text);

        assert!(!props.is_empty());

        for prop in &props {
            assert!(is_valid_proposition(&prop.text));
            assert!(!prop.source_sentence.is_empty());
        }
    }
}
