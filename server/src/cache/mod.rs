use parking_lot::Mutex;
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

struct CacheEntry {
    value: Value,
    expires_at: Instant,
}

/// Bounded in-memory TTL metadata cache to minimize upstream API traffic and RAM footprint.
pub struct MetadataCache {
    entries: Mutex<HashMap<String, CacheEntry>>,
    ttl: Duration,
    max_entries: usize,
}

impl MetadataCache {
    pub fn new(ttl_secs: u64, max_entries: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::with_capacity(64)),
            ttl: Duration::from_secs(ttl_secs.max(10)),
            max_entries: max_entries.max(32),
        }
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        let mut guard = self.entries.lock();
        if let Some(entry) = guard.get(key) {
            if Instant::now() < entry.expires_at {
                return Some(entry.value.clone());
            }
            guard.remove(key);
        }
        None
    }

    pub fn insert(&self, key: String, value: Value) {
        let mut guard = self.entries.lock();
        let now = Instant::now();
        if guard.len() >= self.max_entries {
            guard.retain(|_, v| v.expires_at > now);
            if guard.len() >= self.max_entries {
                if let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, v)| v.expires_at)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest_key);
                }
            }
        }
        guard.insert(
            key,
            CacheEntry {
                value,
                expires_at: now + self.ttl,
            },
        );
    }

    pub fn len(&self) -> usize {
        self.entries.lock().len()
    }
}
