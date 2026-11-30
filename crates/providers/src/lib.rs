//! CiteCheck provider layer: Crossref → OpenAlex → PubMed → DataCite adapters,
//! rate limiting, and local SQLite cache.
//! All requests go straight from the user's machine to the public APIs.
//! Only a parsed DOI, or title / first-author / year, ever leaves the machine.
//! Never fetches abstracts or full-text PDFs.

pub mod cache;
pub mod crossref;
pub mod datacite;
pub mod http;
pub mod openalex;
pub mod pubmed;

use citecheck_core::MetadataProvider;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub use cache::{Cache, CachedProvider};
pub use crossref::Crossref;
pub use datacite::DataCite;
pub use http::{HttpGet, HttpResponse, ReqwestHttp, Throttle, ThrottledHttp};
pub use openalex::OpenAlex;
pub use pubmed::PubMed;

/// User supplied, optional (bring your own key). Never required.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ProviderSettings {
    /// Crossref polite-pool e-mail.
    pub mailto: Option<String>,
    pub openalex_api_key: Option<String>,
    #[serde(default = "yes")]
    pub use_openalex: bool,
    #[serde(default = "yes")]
    pub use_pubmed: bool,
    #[serde(default = "yes")]
    pub use_datacite: bool,
}

fn yes() -> bool {
    true
}

pub struct ProviderSet {
    pub providers: Vec<Arc<dyn MetadataProvider>>,
    hits: Arc<AtomicUsize>,
    misses: Arc<AtomicUsize>,
}

impl ProviderSet {
    pub fn as_refs(&self) -> Vec<&dyn MetadataProvider> {
        self.providers.iter().map(|p| p.as_ref()).collect()
    }
    pub fn cache_hits(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }
    pub fn network_requests(&self) -> usize {
        self.misses.load(Ordering::Relaxed)
    }
}

fn user_agent(mailto: &Option<String>) -> String {
    match mailto.as_deref().filter(|m| !m.trim().is_empty()) {
        Some(m) => format!("CiteCheck/1.0.2 (local desktop app; mailto:{})", m.trim()),
        None => "CiteCheck/1.0.2 (local desktop app)".to_string(),
    }
}

/// Build the 2-provider chain with explicit HTTP backends (used by existing tests).
pub fn build_with_http(
    settings: &ProviderSettings,
    crossref_http: Arc<dyn HttpGet>,
    openalex_http: Arc<dyn HttpGet>,
    cache: Option<Arc<Cache>>,
) -> ProviderSet {
    build_all_with_http(settings, crossref_http, openalex_http, None, None, cache)
}

/// Build the full 4-provider chain (Crossref → OpenAlex → PubMed → DataCite) with explicit HTTP backends.
pub fn build_all_with_http(
    settings: &ProviderSettings,
    crossref_http: Arc<dyn HttpGet>,
    openalex_http: Arc<dyn HttpGet>,
    pubmed_http: Option<Arc<dyn HttpGet>>,
    datacite_http: Option<Arc<dyn HttpGet>>,
    cache: Option<Arc<Cache>>,
) -> ProviderSet {
    let hits = Arc::new(AtomicUsize::new(0));
    let misses = Arc::new(AtomicUsize::new(0));
    let mut raw: Vec<Arc<dyn MetadataProvider>> = vec![Arc::new(Crossref::new(
        crossref_http,
        settings.mailto.clone(),
    ))];
    if settings.use_openalex {
        raw.push(Arc::new(OpenAlex::new(
            openalex_http,
            settings.openalex_api_key.clone(),
            settings.mailto.clone(),
        )));
    }
    if settings.use_pubmed {
        if let Some(pm) = pubmed_http {
            raw.push(Arc::new(PubMed::new(pm)));
        }
    }
    if settings.use_datacite {
        if let Some(dc) = datacite_http {
            raw.push(Arc::new(DataCite::new(dc)));
        }
    }
    let providers = raw
        .into_iter()
        .map(|p| -> Arc<dyn MetadataProvider> {
            match &cache {
                Some(c) => Arc::new(CachedProvider::new(p, c.clone(), hits.clone(), misses.clone())),
                None => p,
            }
        })
        .collect();
    ProviderSet { providers, hits, misses }
}

/// Production chain: real HTTP, throttled, cached (Crossref → OpenAlex → PubMed → DataCite).
pub fn build(settings: &ProviderSettings, cache: Option<Arc<Cache>>) -> Result<ProviderSet, String> {
    let real: Arc<dyn HttpGet> = Arc::new(ReqwestHttp::new(&user_agent(&settings.mailto))?);
    let polite = settings.mailto.as_deref().map(|m| !m.trim().is_empty()).unwrap_or(false);
    let cr: Arc<dyn HttpGet> = Arc::new(ThrottledHttp::new(real.clone(), Throttle::crossref(polite)));
    let oa: Arc<dyn HttpGet> = Arc::new(ThrottledHttp::new(real.clone(), Throttle::openalex()));
    let pm: Arc<dyn HttpGet> = Arc::new(ThrottledHttp::new(real.clone(), Throttle::pubmed()));
    let dc: Arc<dyn HttpGet> = Arc::new(ThrottledHttp::new(real, Throttle::datacite()));
    Ok(build_all_with_http(settings, cr, oa, Some(pm), Some(dc), cache))
}

#[cfg(test)]
mod tests;
