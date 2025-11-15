/// Corpus-wide statistics for TF-IDF computation and similarity scoring
///
/// This module maintains global statistics about the indexed corpus, including
/// inverse document frequency (IDF) scores for terms. These statistics are used
/// for semantic similarity computation in boundary detection and clustering.

use std::collections::HashMap;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// Global corpus statistics for IDF computation
#[derive(Clone, Debug)]
pub struct CorpusStats {
    /// Total number of documents in the corpus
    pub document_count: usize,

    /// Inverse Document Frequency (IDF) scores for terms
    /// IDF = log(N / df) where N = total docs, df = docs containing term
    pub idf: HashMap<String, f32>,

    /// Document frequency: number of documents containing each term
    pub document_frequency: HashMap<String, usize>,
}

impl CorpusStats {
    /// Create a new empty corpus statistics object
    pub fn new() -> Self {
        Self {
            document_count: 0,
            idf: HashMap::new(),
            document_frequency: HashMap::new(),
        }
    }

    /// Update statistics with a new document
    ///
    /// This should be called during indexing for each document to maintain
    /// accurate IDF scores. For performance, can be batched and recomputed.
    pub fn add_document(&mut self, text: &str) {
        self.document_count += 1;

        // Get unique terms in this document
        let terms: std::collections::HashSet<_> = tokenize(text)
            .into_iter()
            .collect();

        // Update document frequency for each unique term
        for term in terms {
            *self.document_frequency.entry(term).or_insert(0) += 1;
        }

        // Recompute IDF scores
        self.recompute_idf();
    }

    /// Recompute IDF scores from document frequencies
    fn recompute_idf(&mut self) {
        let n = self.document_count as f32;

        self.idf = self.document_frequency
            .iter()
            .map(|(term, &df)| {
                let idf = (n / df as f32).ln();
                (term.clone(), idf)
            })
            .collect();
    }

    /// Get IDF score for a term (returns 1.0 if term not seen)
    pub fn get_idf(&self, term: &str) -> f32 {
        self.idf.get(term).copied().unwrap_or(1.0)
    }

    /// Build corpus stats from a batch of documents (more efficient)
    pub fn from_documents(documents: &[&str]) -> Self {
        let mut stats = Self::new();

        for doc in documents {
            stats.add_document(doc);
        }

        stats
    }
}

impl Default for CorpusStats {
    fn default() -> Self {
        Self::new()
    }
}

/// Tokenize text into words, removing punctuation and converting to lowercase
///
/// Uses unicode-aware segmentation and applies stemming for better matching.
/// This is the canonical tokenization function used throughout the chunking system.
pub fn tokenize(text: &str) -> Vec<String> {
    text.unicode_words()
        .map(|word| word.to_lowercase())
        .filter(|word| word.len() > 2) // Remove very short words
        .map(|word| stem(&word))
        .collect()
}

/// Simple stemming using rust-stemmers
fn stem(word: &str) -> String {
    use rust_stemmers::{Algorithm, Stemmer};
    let stemmer = Stemmer::create(Algorithm::English);
    stemmer.stem(word).to_string()
}

/// Count token occurrences in text (term frequency)
pub fn term_frequency(text: &str) -> HashMap<String, f32> {
    let tokens = tokenize(text);
    let total = tokens.len() as f32;

    let mut tf = HashMap::new();
    for token in tokens {
        *tf.entry(token).or_insert(0.0) += 1.0 / total;
    }

    tf
}

/// Estimate token count without full tokenization (for performance)
///
/// Uses whitespace splitting as approximation. Accurate enough for
/// chunking decisions where we need fast estimates.
pub fn estimate_token_count(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenization() {
        let text = "The quick brown fox jumps over the lazy dog.";
        let tokens = tokenize(text);

        // Should lowercase and remove duplicates via stemming
        assert!(tokens.contains(&"quick".to_string()));
        assert!(tokens.len() > 0);
    }

    #[test]
    fn test_corpus_stats() {
        let docs = vec![
            "the cat sat on the mat",
            "the dog sat on the log",
            "cats and dogs are animals",
        ];

        let stats = CorpusStats::from_documents(&docs);

        assert_eq!(stats.document_count, 3);

        // "the" appears in 2 docs, so IDF should be ln(3/2)
        let the_idf = stats.get_idf("the");
        assert!((the_idf - (3.0_f32 / 2.0).ln()).abs() < 0.01);

        // "animal" appears in 1 doc only
        let animal_idf = stats.get_idf(&stem("animal"));
        assert!(animal_idf > the_idf); // Rarer terms have higher IDF
    }

    #[test]
    fn test_term_frequency() {
        let text = "the quick brown fox jumps over the lazy dog";
        let tf = term_frequency(text);

        // "the" appears twice, so TF = 2/9
        let the_tf = tf.get(&stem("the")).unwrap();
        assert!((*the_tf - 2.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn test_token_count_estimate() {
        let text = "This is a test with exactly seven tokens";
        assert_eq!(estimate_token_count(text), 7);
    }
}
