//! HTTP abstraction with a polite rate limiter and exponential back-off.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    /// Seconds from a Retry-After header, if present.
    pub retry_after: Option<u64>,
}

pub trait HttpGet: Send + Sync {
    fn get(&self, url: &str) -> Result<HttpResponse, String>;
}

/// Real client: talks directly from the user's machine to the public API.
pub struct ReqwestHttp {
    client: reqwest::blocking::Client,
}

impl ReqwestHttp {
    pub fn new(user_agent: &str) -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(user_agent)
            .timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { client })
    }
}

impl HttpGet for ReqwestHttp {
    fn get(&self, url: &str) -> Result<HttpResponse, String> {
        let resp = self.client.get(url).header("Accept", "application/json").send().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let retry_after = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        let body = resp.text().map_err(|e| e.to_string())?;
        Ok(HttpResponse { status, body, retry_after })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Throttle {
    pub min_interval: Duration,
    pub max_retries: u32,
    pub base_backoff: Duration,
    pub max_backoff: Duration,
}

impl Throttle {
    pub fn crossref(polite: bool) -> Self {
        Self {
            // public pool ~5 req/s, polite pool ~10 req/s; stay below both
            min_interval: Duration::from_millis(if polite { 120 } else { 260 }),
            max_retries: 4,
            base_backoff: Duration::from_millis(1000),
            max_backoff: Duration::from_secs(30),
        }
    }
    pub fn openalex() -> Self {
        Self { min_interval: Duration::from_millis(150), max_retries: 4, base_backoff: Duration::from_millis(1000), max_backoff: Duration::from_secs(30) }
    }
    pub fn pubmed() -> Self {
        // NCBI E-utilities without API key allows 3 requests/sec
        Self { min_interval: Duration::from_millis(360), max_retries: 3, base_backoff: Duration::from_millis(1000), max_backoff: Duration::from_secs(20) }
    }
    pub fn datacite() -> Self {
        Self { min_interval: Duration::from_millis(200), max_retries: 3, base_backoff: Duration::from_millis(1000), max_backoff: Duration::from_secs(20) }
    }
    pub fn instant() -> Self {
        Self { min_interval: Duration::ZERO, max_retries: 3, base_backoff: Duration::from_millis(1), max_backoff: Duration::from_millis(5) }
    }
}

/// Serialises requests (one at a time per provider), spaces them, retries 429/5xx/network errors.
pub struct ThrottledHttp {
    inner: Arc<dyn HttpGet>,
    cfg: Throttle,
    last: Mutex<Option<Instant>>,
}

impl ThrottledHttp {
    pub fn new(inner: Arc<dyn HttpGet>, cfg: Throttle) -> Self {
        Self { inner, cfg, last: Mutex::new(None) }
    }

    fn backoff(&self, attempt: u32, retry_after: Option<u64>) -> Duration {
        let exp = self.cfg.base_backoff.saturating_mul(1u32 << attempt.min(10));
        let d = retry_after.map(Duration::from_secs).unwrap_or(exp);
        d.min(self.cfg.max_backoff)
    }
}

impl HttpGet for ThrottledHttp {
    fn get(&self, url: &str) -> Result<HttpResponse, String> {
        let mut attempt = 0u32;
        loop {
            {
                // hold the lock while sleeping so concurrent callers queue up
                let mut last = self.last.lock().unwrap();
                if let Some(t) = *last {
                    let el = t.elapsed();
                    if el < self.cfg.min_interval {
                        std::thread::sleep(self.cfg.min_interval - el);
                    }
                }
                *last = Some(Instant::now());
            }
            match self.inner.get(url) {
                Ok(r) if r.status == 429 || r.status >= 500 => {
                    if attempt >= self.cfg.max_retries {
                        return Ok(r);
                    }
                    std::thread::sleep(self.backoff(attempt, r.retry_after));
                }
                Ok(r) => return Ok(r),
                Err(e) => {
                    if attempt >= self.cfg.max_retries {
                        return Err(e);
                    }
                    std::thread::sleep(self.backoff(attempt, None));
                }
            }
            attempt += 1;
        }
    }
}
