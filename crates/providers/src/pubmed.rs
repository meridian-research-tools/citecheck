//! PubMed (NCBI E-utilities) adapter.
//! Uses `esearch.fcgi` + `esummary.fcgi` with `retmode=json`.
//! Strictly fetches bibliographic summary metadata only (never fetches abstracts or full text).

use crate::http::HttpGet;
use citecheck_core::*;
use serde_json::Value;
use std::sync::Arc;

pub struct PubMed {
    http: Arc<dyn HttpGet>,
    base: String,
}

fn parse_pubmed_author(raw: &str) -> Option<Author> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((fam, giv)) = s.split_once(',') {
        return Some(Author {
            family: fam.trim().to_string(),
            given: Some(giv.trim().to_string()),
        });
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() >= 2 {
        let last = parts.last().unwrap();
        // PubMed ESummary format is usually "Smith JA" (Family Initials)
        if last.chars().all(|c| c.is_ascii_uppercase()) && last.len() <= 4 {
            let family = parts[..parts.len() - 1].join(" ");
            return Some(Author {
                family,
                given: Some((*last).to_string()),
            });
        }
        return Some(Author {
            family: (*last).to_string(),
            given: Some(parts[..parts.len() - 1].join(" ")),
        });
    }
    Some(Author {
        family: s.to_string(),
        given: None,
    })
}

fn extract_year(s: &str) -> Option<String> {
    let digits: String = s
        .split(|c: char| !c.is_ascii_digit())
        .find(|p| p.len() == 4)
        .unwrap_or("")
        .to_string();
    if digits.len() == 4 {
        Some(digits)
    } else {
        None
    }
}

pub fn parse_esummary_item(item: &Value) -> Option<WorkMetadata> {
    let title = item
        .get("title")
        .and_then(|t| t.as_str())
        .map(|s| s.trim().trim_end_matches('.').to_string())
        .filter(|s| !s.is_empty())?;

    let mut doi: Option<String> = None;
    if let Some(ids) = item.get("articleids").and_then(|a| a.as_array()) {
        for id_obj in ids {
            if id_obj.get("idtype").and_then(|t| t.as_str()) == Some("doi") {
                if let Some(v) = id_obj.get("value").and_then(|v| v.as_str()) {
                    if !v.trim().is_empty() {
                        doi = Some(v.trim().to_lowercase());
                    }
                }
            }
        }
    }

    let authors: Vec<Author> = item
        .get("authors")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .filter_map(parse_pubmed_author)
                .collect()
        })
        .unwrap_or_default();

    let year_print = item
        .get("pubdate")
        .and_then(|d| d.as_str())
        .and_then(extract_year);
    let year_online = item
        .get("epubdate")
        .and_then(|d| d.as_str())
        .and_then(extract_year);
    let year = year_print.clone().or_else(|| year_online.clone());

    let container = item
        .get("fulljournalname")
        .and_then(|s| s.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| item.get("source").and_then(|s| s.as_str()))
        .map(|s| s.trim().to_string());

    let mut retraction = None;
    if let Some(ptypes) = item.get("pubtype").and_then(|p| p.as_array()) {
        for pt in ptypes {
            let s = pt.as_str().unwrap_or("").to_ascii_lowercase();
            if s.contains("retracted publication") || s == "retraction of publication" {
                retraction = Some(Retraction {
                    kind: "retraction".into(),
                    notice_doi: None,
                    date: None,
                    source: Some("pubmed".into()),
                });
                break;
            }
        }
    }

    let uid = item.get("uid").and_then(|u| u.as_str()).unwrap_or("");
    let url = if !uid.is_empty() {
        Some(format!("https://pubmed.ncbi.nlm.nih.gov/{uid}/"))
    } else {
        None
    };

    Some(WorkMetadata {
        source: "pubmed".into(),
        doi,
        title: Some(title),
        authors,
        year,
        year_print,
        year_online,
        container,
        volume: item.get("volume").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(String::from),
        issue: item.get("issue").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(String::from),
        pages: item.get("pages").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(String::from),
        work_type: Some("journal-article".into()),
        url,
        retraction,
        expression_of_concern: false,
    })
}

impl PubMed {
    pub fn new(http: Arc<dyn HttpGet>) -> Self {
        Self {
            http,
            base: "https://eutils.ncbi.nlm.nih.gov/entrez/eutils".into(),
        }
    }

    pub fn with_base(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }

    fn esearch(&self, term: &str, retmax: usize) -> Result<Vec<String>, ProviderError> {
        let url = format!(
            "{}/esearch.fcgi?db=pubmed&retmode=json&retmax={}&term={}",
            self.base,
            retmax,
            urlencoding::encode(term)
        );
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let list = v
                    .pointer("/esearchresult/idlist")
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(list)
            }
            404 => Ok(vec![]),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }

    fn esummary(&self, ids: &[String]) -> Result<Vec<WorkMetadata>, ProviderError> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let joined = ids.join(",");
        let url = format!(
            "{}/esummary.fcgi?db=pubmed&retmode=json&id={}",
            self.base,
            urlencoding::encode(&joined)
        );
        let r = self.http.get(&url).map_err(ProviderError::Network)?;
        match r.status {
            200 => {
                let v: Value = serde_json::from_str(&r.body).map_err(|e| ProviderError::Parse(e.to_string()))?;
                let mut out = Vec::new();
                if let Some(res) = v.get("result") {
                    for id in ids {
                        if let Some(item) = res.get(id) {
                            if let Some(m) = parse_esummary_item(item) {
                                out.push(m);
                            }
                        }
                    }
                }
                Ok(out)
            }
            404 => Ok(vec![]),
            429 => Err(ProviderError::RateLimited),
            s => Err(ProviderError::Http(s)),
        }
    }
}

impl MetadataProvider for PubMed {
    fn name(&self) -> &str {
        "pubmed"
    }

    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        let term = format!("{doi}[LID]");
        let ids = self.esearch(&term, 1)?;
        let mut items = self.esummary(&ids)?;
        Ok(items.pop())
    }

    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        let mut term = q.title.clone();
        if let Some(a) = &q.first_author {
            term.push_str(&format!(" {a}[Author]"));
        }
        if let Some(y) = &q.year {
            term.push_str(&format!(" {y}[DP]"));
        }
        let ids = self.esearch(&term, 5)?;
        self.esummary(&ids)
    }
}
