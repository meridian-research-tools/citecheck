//! Crossref REST API adapter (CC0 metadata) incl. Retraction Watch based flags.

use crate::http::HttpGet;
use citecheck_core::*;
use serde_json::Value;
use std::sync::Arc;

pub struct Crossref {
    http: Arc<dyn HttpGet>,
    mailto: Option<String>,
    base: String,
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn first_str(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::Array(a) => a.first().and_then(|x| x.as_str()).map(strip_tags),
        Value::String(s) => Some(strip_tags(s)),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}

fn date_year(v: &Value) -> Option<String> {
    v.get("date-parts")?.get(0)?.get(0)?.as_i64().map(|y| y.to_string())
}

fn date_full(v: &Value) -> Option<String> {
    let p = v.get("date-parts")?.get(0)?.as_array()?;
    let parts: Vec<String> = p.iter().filter_map(|x| x.as_i64()).map(|n| format!("{n:02}")).collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("-"))
    }
}

pub fn parse_work(w: &Value) -> WorkMetadata {
    let authors = w
        .get("author")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .map(|x| Author {
                    family: x.get("family").and_then(|f| f.as_str()).or_else(|| x.get("name").and_then(|f| f.as_str())).unwrap_or("").to_string(),
                    given: x.get("given").and_then(|f| f.as_str()).map(String::from),
                })
                .filter(|a| !a.family.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let year_print = w.get("published-print").and_then(date_year);
    let year_online = w.get("published-online").and_then(date_year);
    let year = ["issued", "published-print", "published-online", "published", "created"]
        .iter()
        .find_map(|k| w.get(*k).and_then(date_year));
    let title = first_str(w, "title");
    let mut retraction = None;
    let mut eoc = false;
    if let Some(ub) = w.get("updated-by").and_then(|u| u.as_array()) {
        for u in ub {
            let ty = u.get("type").and_then(|t| t.as_str()).unwrap_or("").to_lowercase();
            match ty.as_str() {
                "retraction" | "withdrawal" | "removal" => {
                    if retraction.is_none() {
                        retraction = Some(Retraction {
                            kind: ty.clone(),
                            notice_doi: u.get("DOI").and_then(|d| d.as_str()).map(|d| d.to_lowercase()),
                            date: u.get("updated").and_then(date_full),
                            source: u.get("source").and_then(|s| s.as_str()).map(String::from),
                        });
                    }
                }
                "expression_of_concern" | "expression-of-concern" => eoc = true,
                _ => {}
            }
        }
    }
    if retraction.is_none() {
        if let Some(t) = &title {
            let l = t.to_lowercase();
            if l.starts_with("retracted:") || l.starts_with("retracted article:") || l.starts_with("withdrawn:") {
                retraction = Some(Retraction { kind: "title-prefix".into(), notice_doi: None, date: None, source: Some("publisher".into()) });
            }
        }
    }
    WorkMetadata {
        source: "crossref".into(),
        doi: w.get("DOI").and_then(|d| d.as_str()).map(|d| d.to_lowercase()),
        title,
        authors,
        year,
        year_print,
        year_online,
        container: first_str(w, "container-title"),
        volume: w.get("volume").and_then(|v| v.as_str()).map(String::from),
        issue: w.get("issue").and_then(|v| v.as_str()).map(String::from),
        pages: w.get("page").and_then(|v| v.as_str()).map(|p| p.replace("--", "-")),
        work_type: w.get("type").and_then(|v| v.as_str()).map(String::from),
        url: w.get("URL").and_then(|v| v.as_str()).map(String::from),
        retraction,
        expression_of_concern: eoc,
    }
}

impl Crossref {
    pub fn new(http: Arc<dyn HttpGet>, mailto: Option<String>) -> Self {
        Self { http, mailto: mailto.filter(|m| !m.trim().is_empty()), base: "https://api.crossref.org".into() }
    }
    pub fn with_base(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }
    fn mailto_param(&self, first: bool) -> String {
        match &self.mailto {
            Some(m) => format!("{}mailto={}", if first { "?" } else { "&" }, urlencoding::encode(m)),
            None => String::new(),
        }
    }
}

impl MetadataProvider for Crossref {
    fn name(&self) -> &str {
        "crossref"
    }

    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        let enc = urlencoding::encode(doi).replace("%2F", "/");
        let url = format!("{}/works/{}{}", self.base, enc, self.mailto_param(true));
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let m = v.get("message").ok_or_else(|| ProviderError::Parse("no message".into()))?;
                Ok(Some(parse_work(m)))
            }
            404 => Ok(None),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }

    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        let mut url = format!("{}/works?query.bibliographic={}&rows=5", self.base, urlencoding::encode(&q.title));
        if let Some(a) = &q.first_author {
            url.push_str(&format!("&query.author={}", urlencoding::encode(a)));
        }
        url.push_str(&self.mailto_param(false));
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let items = v.pointer("/message/items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
                Ok(items.iter().map(parse_work).collect())
            }
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }
}
