/// Query result caching for H²CE retrieval engine
///
/// Wraps BM25Engine with DashMap-based caching for fast repeated queries.
/// Implements LRU eviction to prevent unbounded memory growth.

use super::{BM25Engine, ScoredChunk};
use anyhow::Result;
use dashmap::DashMap;
use std::collections::{hash_map::DefaultHasher, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Maximum number of cached queries before LRU eviction
const DEFAULT_MAX_CACHE_SIZE: usize = 1000;

/// Cached BM25 search engine with LRU eviction
pub struct CachedBM25Engine {
    engine: BM25Engine,
    cache: Arc<DashMap<u64, Vec<ScoredChunk>>>,
    recency: Arc<parking_lot::Mutex<VecDeque<u64>>>,
    max_cache_size: usize,
}

impl CachedBM25Engine {
    /// Create new cached engine wrapping an existing BM25Engine
    pub fn new(engine: BM25Engine) -> Self {
        Self::with_capacity(engine, DEFAULT_MAX_CACHE_SIZE)
    }

    /// Create cached engine with specific cache capacity
    pub fn with_capacity(engine: BM25Engine, max_cache_size: usize) -> Self {
        Self {
            engine,
            cache: Arc::new(DashMap::new()),
            recency: Arc::new(parking_lot::Mutex::new(VecDeque::new())),
            max_cache_size,
        }
    }

    /// Search with caching - checks cache before querying engine
    pub async fn search(&self, query_str: &str, top_k: usize) -> Result<Vec<ScoredChunk>> {
        // Compute query hash
        let query_hash = Self::hash_query(query_str, top_k);

        // Check cache first
        if let Some(cached_results) = self.cache.get(&query_hash) {
            tracing::debug!("Cache hit for query: {}", query_str);

            // Update recency (move to front)
            self.update_recency(query_hash);

            return Ok(cached_results.clone());
        }

        // Cache miss - execute search
        tracing::debug!("Cache miss for query: {}", query_str);
        let results = self.engine.search(query_str, top_k).await?;

        // Store in cache with LRU eviction
        self.cache_results(query_hash, results.clone());

        Ok(results)
    }

    /// Clear all cached results
    pub fn clear_cache(&self) {
        self.cache.clear();
        self.recency.lock().clear();
        tracing::info!("Cache cleared");
    }

    /// Get current cache size
    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }

    /// Get cache hit statistics
    pub fn cache_stats(&self) -> CacheStats {
        CacheStats {
            size: self.cache.len(),
            capacity: self.max_cache_size,
        }
    }

    /// Hash query string and top_k parameter for cache key
    fn hash_query(query_str: &str, top_k: usize) -> u64 {
        let mut hasher = DefaultHasher::new();
        query_str.hash(&mut hasher);
        top_k.hash(&mut hasher);
        hasher.finish()
    }

    /// Update recency tracking (move query to front of LRU queue)
    fn update_recency(&self, query_hash: u64) {
        let mut recency = self.recency.lock();

        // Remove existing entry if present
        if let Some(pos) = recency.iter().position(|&h| h == query_hash) {
            recency.remove(pos);
        }

        // Add to front
        recency.push_front(query_hash);
    }

    /// Cache results with LRU eviction if needed
    fn cache_results(&self, query_hash: u64, results: Vec<ScoredChunk>) {
        // Insert new entry
        self.cache.insert(query_hash, results);

        let mut recency = self.recency.lock();
        recency.push_front(query_hash);

        // Evict if over capacity
        if recency.len() > self.max_cache_size {
            if let Some(evict_hash) = recency.pop_back() {
                self.cache.remove(&evict_hash);
                tracing::debug!("Evicted query from cache (LRU)");
            }
        }
    }

    /// Get reference to underlying engine for direct access
    pub fn engine(&self) -> &BM25Engine {
        &self.engine
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub size: usize,
    pub capacity: usize,
}

impl Clone for CachedBM25Engine {
    fn clone(&self) -> Self {
        Self {
            engine: self.engine.clone(),
            cache: self.cache.clone(),
            recency: self.recency.clone(),
            max_cache_size: self.max_cache_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_cache_hit() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let cached = CachedBM25Engine::new(engine);

        // First query - cache miss
        let _ = cached.search("test query", 10).await;
        assert_eq!(cached.cache_size(), 1);

        // Second query - cache hit
        let _ = cached.search("test query", 10).await;
        assert_eq!(cached.cache_size(), 1);
    }

    #[tokio::test]
    async fn test_lru_eviction() {
        let temp_dir = TempDir::new().unwrap();
        let engine = BM25Engine::new(temp_dir.path()).unwrap();
        let cached = CachedBM25Engine::with_capacity(engine, 2);

        // Fill cache
        let _ = cached.search("query1", 10).await;
        let _ = cached.search("query2", 10).await;
        assert_eq!(cached.cache_size(), 2);

        // This should evict query1 (LRU)
        let _ = cached.search("query3", 10).await;
        assert_eq!(cached.cache_size(), 2);
    }

    #[test]
    fn test_query_hashing() {
        let hash1 = CachedBM25Engine::hash_query("test", 10);
        let hash2 = CachedBM25Engine::hash_query("test", 10);
        let hash3 = CachedBM25Engine::hash_query("test", 20);

        assert_eq!(hash1, hash2); // Same query + top_k = same hash
        assert_ne!(hash1, hash3); // Different top_k = different hash
    }
}
