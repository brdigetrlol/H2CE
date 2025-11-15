/// Similarity scoring functions for chunking and boundary detection
///
/// Provides TF-IDF cosine similarity, Jaccard similarity, and other metrics
/// used for determining semantic coherence and topic boundaries.

use std::collections::{HashMap, HashSet};
use super::corpus_stats::{CorpusStats, tokenize, term_frequency};

/// Compute TF-IDF cosine similarity between two text segments
///
/// This is the primary similarity metric used for boundary detection in L1 chunking.
/// Uses pre-computed IDF scores from corpus statistics.
///
/// Returns a value between 0.0 (completely dissimilar) and 1.0 (identical).
pub fn tfidf_similarity(text1: &str, text2: &str, corpus_stats: &CorpusStats) -> f32 {
    let tf1 = term_frequency(text1);
    let tf2 = term_frequency(text2);

    // Compute TF-IDF vectors
    let mut tfidf1 = HashMap::new();
    let mut tfidf2 = HashMap::new();

    for (term, &tf) in &tf1 {
        let idf = corpus_stats.get_idf(term);
        tfidf1.insert(term.clone(), tf * idf);
    }

    for (term, &tf) in &tf2 {
        let idf = corpus_stats.get_idf(term);
        tfidf2.insert(term.clone(), tf * idf);
    }

    // Compute cosine similarity
    cosine_similarity_from_vectors(&tfidf1, &tfidf2)
}

/// Compute cosine similarity from pre-computed TF-IDF vectors
fn cosine_similarity_from_vectors(vec1: &HashMap<String, f32>, vec2: &HashMap<String, f32>) -> f32 {
    let mut dot_product = 0.0;
    let mut norm1 = 0.0;
    let mut norm2 = 0.0;

    // Compute dot product and norm1
    for (term, &value1) in vec1 {
        norm1 += value1 * value1;

        if let Some(&value2) = vec2.get(term) {
            dot_product += value1 * value2;
        }
    }

    // Compute norm2
    for (_, &value2) in vec2 {
        norm2 += value2 * value2;
    }

    // Avoid division by zero
    if norm1 == 0.0 || norm2 == 0.0 {
        return 0.0;
    }

    dot_product / (norm1.sqrt() * norm2.sqrt())
}

/// Compute Jaccard similarity between two text segments
///
/// Used for TextRank sentence similarity in L2 summarization.
/// Jaccard similarity = |intersection| / |union| of word sets.
///
/// Returns a value between 0.0 (no overlap) and 1.0 (identical).
pub fn jaccard_similarity(text1: &str, text2: &str) -> f32 {
    let words1: HashSet<_> = tokenize(text1).into_iter().collect();
    let words2: HashSet<_> = tokenize(text2).into_iter().collect();

    let intersection = words1.intersection(&words2).count();
    let union = words1.union(&words2).count();

    if union == 0 {
        return 0.0;
    }

    intersection as f32 / union as f32
}

/// Compute semantic drop score between consecutive text segments
///
/// Used for boundary detection: high drop indicates topic shift.
/// Combines TF-IDF similarity with structural cues.
///
/// Returns a score where higher values indicate stronger boundaries.
pub fn boundary_strength(
    before: &str,
    after: &str,
    corpus_stats: &CorpusStats,
    has_paragraph_break: bool,
    has_heading: bool,
) -> f32 {
    let semantic_sim = tfidf_similarity(before, after, corpus_stats);

    // Higher boundary strength when similarity is low
    let mut strength = 1.0 - semantic_sim;

    // Boost for structural cues
    if has_paragraph_break {
        strength *= 1.5;
    }

    if has_heading {
        strength *= 2.0;
    }

    strength
}

/// Check if two text segments are semantically coherent
///
/// Used for deciding whether to merge or split chunks in L1.
/// Based on TF-IDF similarity threshold.
pub fn is_coherent(text1: &str, text2: &str, corpus_stats: &CorpusStats, threshold: f32) -> bool {
    tfidf_similarity(text1, text2, corpus_stats) > threshold
}

/// Compute average pairwise similarity within a text segment
///
/// Used to measure chunk coherence for quality evaluation.
/// Higher values indicate more topically unified chunks.
pub fn internal_coherence(text: &str, corpus_stats: &CorpusStats) -> f32 {
    // Split into sentences
    let sentences: Vec<_> = text
        .split(&['.', '!', '?'])
        .filter(|s| !s.trim().is_empty())
        .collect();

    if sentences.len() < 2 {
        return 1.0; // Single sentence is perfectly coherent
    }

    // Compute pairwise similarities
    let mut total_sim = 0.0;
    let mut count = 0;

    for i in 0..sentences.len() {
        for j in (i + 1)..sentences.len() {
            total_sim += tfidf_similarity(sentences[i], sentences[j], corpus_stats);
            count += 1;
        }
    }

    if count == 0 {
        return 1.0;
    }

    total_sim / count as f32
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
    fn test_tfidf_similarity() {
        let stats = setup_corpus_stats();

        // Similar texts about ML
        let text1 = "machine learning processes data";
        let text2 = "machine learning models use data";
        let sim = tfidf_similarity(text1, text2, &stats);

        assert!(sim > 0.5, "Similar texts should have high similarity: {}", sim);

        // Dissimilar texts
        let text3 = "the weather is nice";
        let sim2 = tfidf_similarity(text1, text3, &stats);

        assert!(sim2 < sim, "Dissimilar texts should have lower similarity");
    }

    #[test]
    fn test_jaccard_similarity() {
        let text1 = "the quick brown fox";
        let text2 = "the lazy brown dog";

        let sim = jaccard_similarity(text1, text2);

        // Common words: "the", "brown" = 2
        // Union: "the", "quick", "brown", "fox", "lazy", "dog" = 6
        // Jaccard = 2/6 = 0.33
        assert!((sim - 0.33).abs() < 0.1, "Jaccard similarity: {}", sim);
    }

    #[test]
    fn test_boundary_strength() {
        let stats = setup_corpus_stats();

        let text1 = "machine learning models process data";
        let text2 = "cats and dogs are pets";

        // Dissimilar text with paragraph break and heading
        let strength = boundary_strength(text1, text2, &stats, true, true);

        // Should have high boundary strength (low similarity + structural boost)
        assert!(strength > 1.0, "Strong boundary score: {}", strength);

        // Similar text without breaks
        let text3 = "machine learning algorithms";
        let strength2 = boundary_strength(text1, text3, &stats, false, false);

        assert!(strength2 < strength, "Weak boundary has lower score");
    }

    #[test]
    fn test_coherence_check() {
        let stats = setup_corpus_stats();

        let text1 = "machine learning models";
        let text2 = "neural networks learn";

        // Related ML texts should be coherent at threshold 0.3
        assert!(is_coherent(text1, text2, &stats, 0.3));

        let text3 = "cats and dogs";

        // Unrelated texts should not be coherent
        assert!(!is_coherent(text1, text3, &stats, 0.3));
    }

    #[test]
    fn test_internal_coherence() {
        let stats = setup_corpus_stats();

        // Coherent text about single topic
        let coherent = "Machine learning is powerful. ML models learn patterns. Neural networks use ML.";
        let coherence1 = internal_coherence(coherent, &stats);

        // Incoherent text mixing topics
        let incoherent = "Machine learning is powerful. Cats are cute. The weather is nice.";
        let coherence2 = internal_coherence(incoherent, &stats);

        assert!(coherence1 > coherence2, "Coherent text should score higher");
    }
}
