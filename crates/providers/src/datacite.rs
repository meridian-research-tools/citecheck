//! DataCite REST API adapter (datasets, theses, software, DataCite-registered DOIs).
//! Strictly ignores `descriptions` / abstracts; uses only bibliographic metadata.

use crate::http::HttpGet;
use citecheck_core::*;
use serde_json::Value;
use std::sync::Arc;

pub struct DataCite {
    http: Arc<dyn HttpGet>,
    base: String,
}

fn split_creator_name(name: &str) -> Author {
    let s = name.trim();
    if let Some((fam, giv)) = s.split_once(',') {
        return Author {
            family: fam.trim().to_string(),
            given: Some(giv.trim().to_string()),
        };
    }
    let mut parts: Vec<&str> = s.split_whitespace().collect();
    match parts.pop() {
        Some(last) if !parts.is_empty() => Author {
            family: last.to_string(),
            given: Some(parts.join(" ")),
        },
        Some(last) => Author {
            family: last.to_string(),
            given: None,
        },
        None => Author::default(),
    }
}

pub fn parse_datacite_item(item: &Value) -> Option<WorkMetadata> {
    let attr = item.get("attributes").unwrap_or(item);
    let doi = attr
        .get("doi")
        .and_then(|d| d.as_str())
        .or_else(|| item.get("id").and_then(|d| d.as_str()))
        .map(|d| d.to_lowercase());

    let title = attr
        .get("titles")
        .and_then(|t| t.as_array())
        .and_then(|arr| arr.first())
        .and_then(|t| t.get("title"))
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;

    let authors: Vec<Author> = attr
        .get("creators")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let fam = c.get("familyName").and_then(|f| f.as_str()).unwrap_or("").trim();
                    let giv = c.get("givenName").and_then(|g| g.as_str()).map(|g| g.trim().to_string());
                    if !fam.is_empty() {
                        Author {
                            family: fam.to_string(),
                            given: giv,
                        }
                    } else {
                        c.get("name")
                            .and_then(|n| n.as_str())
                            .map(split_creator_name)
                            .unwrap_or_default()
                    }
                })
                .filter(|a| !a.family.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let year = attr
        .get("publicationYear")
        .and_then(|y| y.as_i64().map(|n| n.to_string()).or_else(|| y.as_str().map(String::from)));

    let container = attr
        .pointer("/container/title")
        .and_then(|v| v.as_str())
        .or_else(|| attr.get("publisher").and_then(|v| v.as_str()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let work_type = attr
        .pointer("/types/resourceTypeGeneral")
        .and_then(|v| v.as_str())
        .map(|s| s.to_lowercase());

    let url = attr
        .get("url")
        .and_then(|v| v.as_str())
        .map(String::from);

    Some(WorkMetadata {
        source: "datacite".into(),
        doi,
        title: Some(title),
        authors,
        year,
        year_print: None,
        year_online: None,
        container,
        volume: attr.pointer("/container/volume").and_then(|v| v.as_str()).map(String::from),
        issue: attr.pointer("/container/issue").and_then(|v| v.as_str()).map(String::from),
        pages: None,
        work_type,
        url,
        retraction: None,
        expression_of_concern: false,
    })
}

impl DataCite {
    pub fn new(http: Arc<dyn HttpGet>) -> Self {
        Self {
            http,
            base: "https://api.datacite.org".into(),
        }
    }

    pub fn with_base(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }
}

impl MetadataProvider for DataCite {
    fn name(&self) -> &str {
        "datacite"
    }

    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        let enc = urlencoding::encode(doi).replace("%2F", "/");
        let url = format!("{}/dois/{}", self.base, enc);
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let data = v.get("data").unwrap_or(&v);
                Ok(parse_datacite_item(data))
            }
            404 => Ok(None),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }

    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        let url = format!(
            "{}/dois?query={}&page[size]=5",
            self.base,
            urlencoding::encode(&q.title)
        );
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let arr = v
                    .get("data")
                    .and_then(|a| a.as_array())
                    .cloned()
                    .unwrap_or_default();
                Ok(arr.iter().filter_map(parse_datacite_item).collect())
            }
            404 => Ok(vec![]),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }
}
