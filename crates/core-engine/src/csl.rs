//! Deterministic CSL-compatible reference formatter.
//! Supports: APA 7 (`apa7`), IEEE (`ieee`), Vancouver (`vancouver`), Elsevier (`elsevier`), Springer (`springer`).

use crate::model::{ AnalysisReport, Author, ReferenceResult, WorkMetadata };
use citecheck_parser::Reference;
use serde::{ Deserialize, Serialize };

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CslStyle {
    Apa7,
    Ieee,
    Vancouver,
    Elsevier,
    Springer,
}

impl CslStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "apa" | "apa7" | "apa-7" => Some(Self::Apa7),
            "ieee" => Some(Self::Ieee),
            "vancouver" => Some(Self::Vancouver),
            "elsevier" => Some(Self::Elsevier),
            "springer" => Some(Self::Springer),
            _ => None,
        }
    }
}

/// Format given name into initials:
/// `with_periods=true, space=" "` -> `"J. A."`
/// `with_periods=false, space=""` -> `"JA"`
fn given_initials(given: Option<&str>, with_periods: bool, sep: &str) -> String {
    let Some(g) = given else { return String::new() };
    let parts: Vec<String> = g
        .split(|c: char| c.is_whitespace() || c == '.' || c == '-')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.chars().next())
        .map(|c| {
            let up: String = c.to_uppercase().collect();
            if with_periods { format!("{up}.") } else { up }
        })
        .collect();
    parts.join(sep)
}

fn authors_apa7(authors: &[Author]) -> String {
    let formatted: Vec<String> = authors
        .iter()
        .take(20)
        .map(|a| {
            let init = given_initials(a.given.as_deref(), true, " ");
            if init.is_empty() {
                a.family.clone()
            } else {
                format!("{}, {}", a.family, init)
            }
        })
        .collect();
    match formatted.len() {
        0 => String::new(),
        1 => formatted[0].clone(),
        2 => format!("{}, & {}", formatted[0], formatted[1]),
        _ => {
            let last = formatted.last().unwrap();
            let head = &formatted[..formatted.len() - 1];
            format!("{}, & {}", head.join(", "), last)
        }
    }
}

fn authors_ieee(authors: &[Author]) -> String {
    let formatted: Vec<String> = authors
        .iter()
        .take(6)
        .map(|a| {
            let init = given_initials(a.given.as_deref(), true, " ");
            if init.is_empty() {
                a.family.clone()
            } else {
                format!("{} {}", init, a.family)
            }
        })
        .collect();
    match formatted.len() {
        0 => String::new(),
        1 => formatted[0].clone(),
        2 => format!("{} and {}", formatted[0], formatted[1]),
        _ => {
            let last = formatted.last().unwrap();
            let head = &formatted[..formatted.len() - 1];
            format!("{}, and {}", head.join(", "), last)
        }
    }
}

fn authors_compact(authors: &[Author], with_periods: bool, sep_init: &str) -> String {
    authors
        .iter()
        .take(6)
        .map(|a| {
            let init = given_initials(a.given.as_deref(), with_periods, sep_init);
            if init.is_empty() {
                a.family.clone()
            } else if with_periods {
                format!("{}, {}", a.family, init)
            } else {
                format!("{} {}", a.family, init)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Format an official `WorkMetadata` record in the requested CSL style.
/// `index` is 1-based and used by numbered styles (IEEE, Vancouver).
pub fn format_work_csl(m: &WorkMetadata, style: CslStyle, index: Option<usize>) -> String {
    let title = m.title.as_deref().unwrap_or("").trim().trim_end_matches('.');
    let container = m.container.as_deref().unwrap_or("").trim().trim_end_matches('.');
    let year = m
        .year
        .as_deref()
        .or(m.year_print.as_deref())
        .or(m.year_online.as_deref())
        .unwrap_or("n.d.");
    let vol = m.volume.as_deref().unwrap_or("").trim();
    let issue = m.issue.as_deref().unwrap_or("").trim();
    let pages = m.pages.as_deref().unwrap_or("").trim();
    let doi = m.doi.as_deref().unwrap_or("").trim();

    match style {
        CslStyle::Apa7 => {
            // Author, A. A., & Author, B. B. (2020). Title of article. Journal Name, 85(3), 123-134. https://doi.org/10.xxxx
            let auth = authors_apa7(&m.authors);
            let mut s = String::new();
            if !auth.is_empty() {
                s.push_str(&auth);
                if !s.ends_with('.') {
                    s.push('.');
                }
                s.push(' ');
            }
            s.push_str(&format!("({year}). "));
            if !title.is_empty() {
                s.push_str(title);
                s.push_str(". ");
            }
            if !container.is_empty() {
                s.push_str(container);
                if !vol.is_empty() {
                    s.push_str(&format!(", {vol}"));
                    if !issue.is_empty() {
                        s.push_str(&format!("({issue})"));
                    }
                }
                if !pages.is_empty() {
                    s.push_str(&format!(", {pages}"));
                }
                s.push('.');
            }
            if !doi.is_empty() {
                s.push_str(&format!(" https://doi.org/{doi}"));
            }
            s.trim().to_string()
        }
        CslStyle::Ieee => {
            // [1] J. A. Smith and B. Jones, "Title of article," Journal Name, vol. 85, no. 3, pp. 123-134, 2020, doi: 10.xxxx.
            let prefix = index.map(|i| format!("[{i}] ")).unwrap_or_default();
            let auth = authors_ieee(&m.authors);
            let mut parts: Vec<String> = Vec::new();
            if !container.is_empty() {
                parts.push(container.to_string());
            }
            if !vol.is_empty() {
                parts.push(format!("vol. {vol}"));
            }
            if !issue.is_empty() {
                parts.push(format!("no. {issue}"));
            }
            if !pages.is_empty() {
                parts.push(format!("pp. {pages}"));
            }
            parts.push(year.to_string());
            if !doi.is_empty() {
                parts.push(format!("doi: {doi}"));
            }
            let head = if auth.is_empty() {
                format!("{prefix}\"{title},\"")
            } else {
                format!("{prefix}{auth}, \"{title},\"")
            };
            format!("{head} {}.", parts.join(", ")).trim().to_string()
        }
        CslStyle::Vancouver => {
            // 1. Smith JA, Jones B. Title of article. Journal Name. 2020;85(3):123-134. doi:10.xxxx
            let prefix = index.map(|i| format!("{i}. ")).unwrap_or_default();
            let auth = authors_compact(&m.authors, false, "");
            let mut s = prefix;
            if !auth.is_empty() {
                s.push_str(&auth);
                s.push_str(". ");
            }
            if !title.is_empty() {
                s.push_str(title);
                s.push_str(". ");
            }
            if !container.is_empty() {
                s.push_str(container);
                s.push_str(". ");
            }
            s.push_str(year);
            if !vol.is_empty() {
                s.push_str(&format!(";{vol}"));
                if !issue.is_empty() {
                    s.push_str(&format!("({issue})"));
                }
            }
            if !pages.is_empty() {
                s.push_str(&format!(":{pages}"));
            }
            s.push('.');
            if !doi.is_empty() {
                s.push_str(&format!(" doi:{doi}"));
            }
            s.trim().to_string()
        }
        CslStyle::Elsevier => {
            // Smith, J.A., Jones, B., 2020. Title of article. Journal Name 85 (3), 123-134. https://doi.org/10.xxxx
            let auth = authors_compact(&m.authors, true, "");
            let mut s = String::new();
            if !auth.is_empty() {
                s.push_str(&auth);
                s.push_str(", ");
            }
            s.push_str(&format!("{year}. "));
            if !title.is_empty() {
                s.push_str(title);
                s.push_str(". ");
            }
            if !container.is_empty() {
                s.push_str(container);
                if !vol.is_empty() {
                    s.push_str(&format!(" {vol}"));
                    if !issue.is_empty() {
                        s.push_str(&format!(" ({issue})"));
                    }
                }
                if !pages.is_empty() {
                    s.push_str(&format!(", {pages}"));
                }
                s.push('.');
            }
            if !doi.is_empty() {
                s.push_str(&format!(" https://doi.org/{doi}"));
            }
            s.trim().to_string()
        }
        CslStyle::Springer => {
            // Smith JA, Jones B (2020) Title of article. Journal Name 85(3):123-134. https://doi.org/10.xxxx
            let auth = authors_compact(&m.authors, false, "");
            let mut s = String::new();
            if !auth.is_empty() {
                s.push_str(&auth);
                s.push(' ');
            }
            s.push_str(&format!("({year}) "));
            if !title.is_empty() {
                s.push_str(title);
                s.push_str(". ");
            }
            if !container.is_empty() {
                s.push_str(container);
                if !vol.is_empty() {
                    s.push_str(&format!(" {vol}"));
                    if !issue.is_empty() {
                        s.push_str(&format!("({issue})"));
                    }
                }
                if !pages.is_empty() {
                    s.push_str(&format!(":{pages}"));
                }
                s.push('.');
            }
            if !doi.is_empty() {
                s.push_str(&format!(" https://doi.org/{doi}"));
            }
            s.trim().to_string()
        }
    }
}

pub fn reference_to_metadata(r: &Reference) -> WorkMetadata {
    WorkMetadata {
        source: "document".into(),
        doi: r.doi.clone(),
        title: r.title.clone(),
        authors: r
            .authors
            .iter()
            .map(|a| Author {
                family: a.clone(),
                given: None,
            })
            .collect(),
        year: r.year.clone(),
        year_print: None,
        year_online: None,
        container: r.container.clone(),
        volume: r.volume.clone(),
        issue: r.issue.clone(),
        pages: r.pages.clone(),
        work_type: Some("journal-article".into()),
        url: None,
        retraction: None,
        expression_of_concern: false,
    }
}

pub fn format_result_csl(r: &ReferenceResult, style: CslStyle, index: Option<usize>) -> String {
    match &r.official {
        Some(m) => format_work_csl(m, style, index),
        None => format_work_csl(&reference_to_metadata(&r.reference), style, index),
    }
}

/// Formats all references that have an official record (or all references if none are verified)
/// in the selected CSL style, one entry per line.
pub fn format_all_csl(rep: &AnalysisReport, style: CslStyle) -> String {
    let verified: Vec<&WorkMetadata> = rep
        .results
        .iter()
        .filter_map(|r| r.official.as_ref())
        .filter(|m| m.title.is_some())
        .collect();
    if !verified.is_empty() {
        return verified
            .iter()
            .enumerate()
            .map(|(i, m)| format_work_csl(m, style, Some(i + 1)))
            .collect::<Vec<_>>()
            .join("\n");
    }
    rep.results
        .iter()
        .enumerate()
        .map(|(i, r)| format_result_csl(r, style, Some(i + 1)))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_work() -> WorkMetadata {
        WorkMetadata {
            source: "crossref".into(),
            doi: Some("10.1111/1750-3841.15000".into()),
            title: Some("Deep learning for food safety".into()),
            authors: vec![
                Author {
                    family: "Smith".into(),
                    given: Some("John A.".into()),
                },
                Author {
                    family: "Jones".into(),
                    given: Some("Beth".into()),
                },
            ],
            year: Some("2020".into()),
            year_print: Some("2020".into()),
            year_online: None,
            container: Some("Journal of Food Science".into()),
            volume: Some("85".into()),
            issue: Some("3".into()),
            pages: Some("123-134".into()),
            work_type: Some("journal-article".into()),
            url: None,
            retraction: None,
            expression_of_concern: false,
        }
    }

    #[test]
    fn formats_all_five_csl_styles_deterministically() {
        let m = sample_work();
        assert_eq!(
            format_work_csl(&m, CslStyle::Apa7, Some(1)),
            "Smith, J. A., & Jones, B. (2020). Deep learning for food safety. Journal of Food Science, 85(3), 123-134. https://doi.org/10.1111/1750-3841.15000"
        );
        assert_eq!(
            format_work_csl(&m, CslStyle::Ieee, Some(1)),
            "[1] J. A. Smith and B. Jones, \"Deep learning for food safety,\" Journal of Food Science, vol. 85, no. 3, pp. 123-134, 2020, doi: 10.1111/1750-3841.15000."
        );
        assert_eq!(
            format_work_csl(&m, CslStyle::Vancouver, Some(1)),
            "1. Smith JA, Jones B. Deep learning for food safety. Journal of Food Science. 2020;85(3):123-134. doi:10.1111/1750-3841.15000"
        );
        assert_eq!(
            format_work_csl(&m, CslStyle::Elsevier, Some(1)),
            "Smith, J.A., Jones, B., 2020. Deep learning for food safety. Journal of Food Science 85 (3), 123-134. https://doi.org/10.1111/1750-3841.15000"
        );
        assert_eq!(
            format_work_csl(&m, CslStyle::Springer, Some(1)),
            "Smith JA, Jones B (2020) Deep learning for food safety. Journal of Food Science 85(3):123-134. https://doi.org/10.1111/1750-3841.15000"
        );
    }
}
