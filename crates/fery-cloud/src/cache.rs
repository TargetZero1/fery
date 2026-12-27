//! Async TTL/LRU metadata cache to prevent S3/WebDAV `stat` and `list` storms.

use fery_core::Entry;
use moka::future::Cache;
use std::time::Duration;

const DEFAULT_MAX_ENTRIES: u64 = 10_000;
const DEFAULT_TTL_SECS: u64 = 5;

/// Bounded async cache storing recent directory listings and `stat` results.
#[derive(Clone)]
pub struct MetadataCache {
    list_cache: Cache<String, Vec<Entry>>,
    stat_cache: Cache<String, Entry>,
}

impl Default for MetadataCache {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES, Duration::from_secs(DEFAULT_TTL_SECS))
    }
}

impl MetadataCache {
    pub fn new(max_entries: u64, ttl: Duration) -> Self {
        let list_cache = Cache::builder()
            .max_capacity(max_entries / 2 + 1)
            .time_to_live(ttl)
            .build();
        let stat_cache = Cache::builder()
            .max_capacity(max_entries)
            .time_to_live(ttl)
            .build();
        Self {
            list_cache,
            stat_cache,
        }
    }

    pub async fn get_list(&self, dir_key: &str) -> Option<Vec<Entry>> {
        self.list_cache.get(dir_key).await
    }

    pub async fn put_list(&self, dir_key: String, entries: Vec<Entry>) {
        self.list_cache.insert(dir_key, entries).await;
    }

    pub async fn get_stat(&self, key: &str) -> Option<Entry> {
        self.stat_cache.get(key).await
    }

    pub async fn put_stat(&self, key: String, entry: Entry) {
        self.stat_cache.insert(key, entry).await;
    }

    /// Invalidate a mutated path, its parent directory listing, and any child prefix listing.
    pub async fn invalidate_path(&self, key: &str) {
        self.stat_cache.invalidate(key).await;
        self.list_cache.invalidate(key).await;

        let trimmed = key.trim_end_matches('/');
        let parent = match trimmed.rsplit_once('/') {
            Some((p, _)) => p,
            None => "",
        };
        self.list_cache.invalidate(parent).await;
    }

    pub fn entry_counts(&self) -> (u64, u64) {
        (self.list_cache.entry_count(), self.stat_cache.entry_count())
    }
}
