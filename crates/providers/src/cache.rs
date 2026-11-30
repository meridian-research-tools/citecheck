//! Local SQLite cache: repeated scans of the same document make no API calls.

use citecheck_core::*;
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Cache {
    conn: Mutex<Connection>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl Cache {
    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS cache (key TEXT PRIMARY KEY, value TEXT NOT NULL, fetched_at INTEGER NOT NULL);",
        )?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    pub fn get_with_age(&self, key: &str) -> Option<(String, i64)> {
        let c = self.conn.lock().ok()?;
        let (v, t): (String, i64) = c
            .query_row("SELECT value, fetched_at FROM cache WHERE key = ?1", params![key], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()?;
        Some((v, now() - t))
    }

    pub fn put(&self, key: &str, value: &str) {
        if let Ok(c) = self.conn.lock() {
            let _ = c.execute(
                "INSERT INTO cache(key, value, fetched_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value=excluded.value, fetched_at=excluded.fetched_at",
                params![key, value, now()],
            );
        }
    }

    pub fn clear(&self) -> usize {
        self.conn.lock().ok().and_then(|c| c.execute("DELETE FROM cache", []).ok()).unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.conn
            .lock()
            .ok()
            .and_then(|c| c.query_row("SELECT COUNT(*) FROM cache", [], |r| r.get::<_, i64>(0)).ok())
            .unwrap_or(0) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Positive hits live a week (retraction status can change); misses one day.
pub const TTL_FOUND: i64 = 7 * 24 * 3600;
pub const TTL_MISS: i64 = 24 * 3600;

pub struct CachedProvider {
    inner: Arc<dyn MetadataProvider>,
    cache: Arc<Cache>,
    pub hits: Arc<AtomicUsize>,
    pub misses: Arc<AtomicUsize>,
}

impl CachedProvider {
    pub fn new(inner: Arc<dyn MetadataProvider>, cache: Arc<Cache>, hits: Arc<AtomicUsize>, misses: Arc<AtomicUsize>) -> Self {
        Self { inner, cache, hits, misses }
    }
}

impl MetadataProvider for CachedProvider {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        let key = format!("{}|doi|{}", self.inner.name(), doi.to_lowercase());
        if let Some((v, age)) = self.cache.get_with_age(&key) {
            if let Ok(parsed) = serde_json::from_str::<Option<WorkMetadata>>(&v) {
                let ttl = if parsed.is_some() { TTL_FOUND } else { TTL_MISS };
                if age <= ttl {
                    self.hits.fetch_add(1, Ordering::Relaxed);
                    return Ok(parsed);
                }
            }
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        let r = self.inner.lookup_doi(doi)?; // errors are never cached
        if let Ok(s) = serde_json::to_string(&r) {
            self.cache.put(&key, &s);
        }
        Ok(r)
    }

    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        let key = format!(
            "{}|search|{}|{}|{}",
            self.inner.name(),
            citecheck_core::text::normalize(&q.title),
            q.first_author.as_deref().map(citecheck_core::text::normalize).unwrap_or_default(),
            q.year.clone().unwrap_or_default()
        );
        if let Some((v, age)) = self.cache.get_with_age(&key) {
            if let Ok(parsed) = serde_json::from_str::<Vec<WorkMetadata>>(&v) {
                let ttl = if parsed.is_empty() { TTL_MISS } else { TTL_FOUND };
                if age <= ttl {
                    self.hits.fetch_add(1, Ordering::Relaxed);
                    return Ok(parsed);
                }
            }
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        let r = self.inner.search(q)?;
        if let Ok(s) = serde_json::to_string(&r) {
            self.cache.put(&key, &s);
        }
        Ok(r)
    }
}
