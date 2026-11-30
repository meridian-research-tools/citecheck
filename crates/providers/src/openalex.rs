//! OpenAlex API adapter (CC0): secondary verification and fallback records.

use crate::http::HttpGet;
use citecheck_core::*;
use serde_json::Value;
use std::sync::Arc;

pub struct OpenAlex {
    http: Arc<dyn HttpGet>,
    api_key: Option<String>,
    mailto: Option<String>,
    base: String,
}

fn split_name(display: &str) -> Author {
    let d = display.trim();
    if let Some((fam, giv)) = d.split_once(',') {
        return Author { family: fam.trim().to_string(), given: Some(giv.trim().to_string()) };
    }
    let mut parts: Vec<&str> = d.split_whitespace().collect();
    match parts.pop() {
        Some(last) if !parts.is_empty() => Author { family: last.to_string(), given: Some(parts.join(" ")) },
        Some(last) => Author { family: last.to_string(), given: None },
        None => Author::default(),
    }
}

pub fn parse_work(w: &Value) -> WorkMetadata {
    let doi = w
        .get("doi")
        .and_then(|d| d.as_str())
        .map(|d| d.trim_start_matches("https://doi.org/").trim_start_matches("http://doi.org/").to_lowercase());
    let title = w.get("title").and_then(|t| t.as_str()).or_else(|| w.get("display_name").and_then(|t| t.as_str())).map(|s| s.to_string());
    let authors = w
        .get("authorships")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.pointer("/author/display_name").and_then(|n| n.as_str()))
                .map(split_name)
                .filter(|a| !a.family.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let fp = w.pointer("/biblio/first_page").and_then(|v| v.as_str());
    let lp = w.pointer("/biblio/last_page").and_then(|v| v.as_str());
    let pages = match (fp, lp) {
        (Some(a), Some(b)) if a != b => Some(format!("{a}-{b}")),
        (Some(a), _) => Some(a.to_string()),
        _ => None,
    };
    let retracted = w.get("is_retracted").and_then(|r| r.as_bool()).unwrap_or(false);
    WorkMetadata {
        source: "openalex".into(),
        doi,
        title,
        authors,
        year: w.get("publication_year").and_then(|y| y.as_i64()).map(|y| y.to_string()),
        year_print: None,
        year_online: None,
        container: w.pointer("/primary_location/source/display_name").and_then(|v| v.as_str()).map(String::from),
        volume: w.pointer("/biblio/volume").and_then(|v| v.as_str()).map(String::from),
        issue: w.pointer("/biblio/issue").and_then(|v| v.as_str()).map(String::from),
        pages,
        work_type: w.get("type").and_then(|v| v.as_str()).map(String::from),
        url: w.get("id").and_then(|v| v.as_str()).map(String::from),
        retraction: if retracted {
            Some(Retraction { kind: "retraction".into(), notice_doi: None, date: None, source: Some("openalex".into()) })
        } else {
            None
        },
        expression_of_concern: false,
    }
}

impl OpenAlex {
    pub fn new(http: Arc<dyn HttpGet>, api_key: Option<String>, mailto: Option<String>) -> Self {
        Self {
            http,
            api_key: api_key.filter(|k| !k.trim().is_empty()),
            mailto: mailto.filter(|m| !m.trim().is_empty()),
            base: "https://api.openalex.org".into(),
        }
    }
    pub fn with_base(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }
    fn auth_params(&self) -> String {
        let mut s = String::new();
        if let Some(k) = &self.api_key {
            s.push_str(&format!("&api_key={}", urlencoding::encode(k.trim())));
        }
        if let Some(m) = &self.mailto {
            s.push_str(&format!("&mailto={}", urlencoding::encode(m.trim())));
        }
        s
    }
}

impl MetadataProvider for OpenAlex {
    fn name(&self) -> &str {
        "openalex"
    }

    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        let url = format!("{}/works/doi:{}?select=id,doi,title,display_name,publication_year,authorships,primary_location,biblio,type,is_retracted{}", self.base, urlencoding::encode(doi).replace("%2F", "/"), self.auth_params());
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                Ok(Some(parse_work(&v)))
            }
            404 => Ok(None),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }

    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        let url = format!(
            "{}/works?search={}&per-page=5&select=id,doi,title,display_name,publication_year,authorships,primary_location,biblio,type,is_retracted{}",
            self.base,
            urlencoding::encode(&q.title),
            self.auth_params()
        );
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                Ok(v.get("results").and_then(|a| a.as_array()).map(|a| a.iter().map(parse_work).collect()).unwrap_or_default())
            }
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }
}
