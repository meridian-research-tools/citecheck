//! BibTeX and RIS readers.

use crate::refparse::{extract_doi, parse_authors};
use crate::model::Reference;

fn strip_braces(s: &str) -> String {
    let s: String = s.chars().filter(|c| *c != '{' && *c != '}').collect();
    s.replace("\\&", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Entry {
    key: String,
    fields: Vec<(String, String)>,
}

fn parse_bib_entries(src: &str) -> Vec<Entry> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        if chars[i] != '@' {
            i += 1;
            continue;
        }
        i += 1;
        let ts = i;
        while i < chars.len() && chars[i].is_alphanumeric() {
            i += 1;
        }
        let etype: String = chars[ts..i].iter().collect::<String>().to_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() || (chars[i] != '{' && chars[i] != '(') || matches!(etype.as_str(), "comment" | "string" | "preamble") {
            continue;
        }
        i += 1;
        let ks = i;
        while i < chars.len() && chars[i] != ',' && chars[i] != '}' {
            i += 1;
        }
        let key: String = chars[ks..i].iter().collect::<String>().trim().to_string();
        let mut fields = Vec::new();
        while i < chars.len() && chars[i] != '}' {
            if chars[i] == ',' || chars[i].is_whitespace() {
                i += 1;
                continue;
            }
            let ns = i;
            while i < chars.len() && chars[i] != '=' && chars[i] != '}' && chars[i] != ',' {
                i += 1;
            }
            if i >= chars.len() || chars[i] != '=' {
                continue;
            }
            let name: String = chars[ns..i].iter().collect::<String>().trim().to_lowercase();
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            let mut val = String::new();
            if i < chars.len() && chars[i] == '{' {
                let mut depth = 0;
                while i < chars.len() {
                    match chars[i] {
                        '{' => {
                            depth += 1;
                            if depth > 1 {
                                val.push('{');
                            }
                        }
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                i += 1;
                                break;
                            }
                            val.push('}');
                        }
                        c => val.push(c),
                    }
                    i += 1;
                }
            } else if i < chars.len() && chars[i] == '"' {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    val.push(chars[i]);
                    i += 1;
                }
                i += 1;
            } else {
                while i < chars.len() && chars[i] != ',' && chars[i] != '}' {
                    val.push(chars[i]);
                    i += 1;
                }
            }
            fields.push((name, val.trim().to_string()));
        }
        out.push(Entry { key, fields });
        i += 1;
    }
    out
}

fn bib_authors(a: &str) -> Vec<String> {
    a.split(" and ")
        .map(|p| strip_braces(p.trim()))
        .filter(|p| !p.is_empty() && p != "others")
        .map(|p| match p.split_once(',') {
            Some((last, _)) => last.trim().to_string(),
            None => p.split_whitespace().last().unwrap_or("").to_string(),
        })
        .collect()
}

pub fn parse_bib(src: &str) -> Vec<Reference> {
    parse_bib_entries(src)
        .into_iter()
        .enumerate()
        .map(|(id, e)| {
            let get = |n: &str| e.fields.iter().find(|(k, _)| k == n).map(|(_, v)| strip_braces(v)).filter(|v| !v.is_empty());
            let authors = e.fields.iter().find(|(k, _)| k == "author").map(|(_, v)| bib_authors(v)).unwrap_or_default();
            let year = get("year").or_else(|| get("date").map(|d| d.chars().take(4).collect()));
            let doi = get("doi").and_then(|d| extract_doi(&d)).or_else(|| get("url").and_then(|u| extract_doi(&u)));
            let title = get("title");
            let container = get("journal").or_else(|| get("booktitle")).or_else(|| get("publisher"));
            let pages = get("pages").map(|p| p.replace("--", "-"));
            let raw = format!(
                "{} ({}). {}. {}{}",
                authors.join(", "),
                year.clone().unwrap_or_else(|| "n.d.".into()),
                title.clone().unwrap_or_default(),
                container.clone().unwrap_or_default(),
                doi.as_ref().map(|d| format!(". https://doi.org/{d}")).unwrap_or_default()
            );
            Reference {
                id,
                raw,
                number: None,
                key: Some(e.key),
                doi,
                authors,
                year,
                title,
                container,
                volume: get("volume"),
                issue: get("number"),
                pages,
            }
        })
        .collect()
}

pub fn parse_ris(src: &str) -> Vec<Reference> {
    let mut out = Vec::new();
    let mut cur: Option<Vec<(String, String)>> = None;
    for line in src.lines() {
        let line = line.trim_start_matches('\u{feff}');
        let bytes = line.as_bytes();
        if bytes.len() < 5 || bytes[2] != b' ' || bytes[3] != b' ' || bytes[4] != b'-' {
            continue;
        }
        let Some(tag) = line.get(..2).map(|t| t.to_string()) else { continue };
        let val = line.get(6..).unwrap_or("").trim().to_string();
        if tag == "TY" {
            cur = Some(Vec::new());
        } else if tag == "ER" {
            if let Some(f) = cur.take() {
                out.push(f);
            }
        } else if let Some(f) = cur.as_mut() {
            f.push((tag, val));
        }
    }
    if let Some(f) = cur.take() {
        if !f.is_empty() {
            out.push(f);
        }
    }
    out.into_iter()
        .enumerate()
        .map(|(id, f)| {
            let first = |tags: &[&str]| tags.iter().find_map(|t| f.iter().find(|(k, _)| k == t).map(|(_, v)| v.clone())).filter(|v| !v.is_empty());
            let au: Vec<String> = f.iter().filter(|(k, _)| k == "AU" || k == "A1").map(|(_, v)| v.clone()).collect();
            let authors: Vec<String> = au.iter().flat_map(|a| parse_authors(&format!("{};", a.split(',').next().unwrap_or(a)))).collect();
            let year = first(&["PY", "Y1", "DA"]).map(|y| y.chars().take(4).collect::<String>());
            let doi = first(&["DO"]).and_then(|d| extract_doi(&d)).or_else(|| first(&["UR", "L3"]).and_then(|u| extract_doi(&u)));
            let title = first(&["TI", "T1"]);
            let container = first(&["JO", "JF", "T2", "JA"]);
            let pages = match (first(&["SP"]), first(&["EP"])) {
                (Some(a), Some(b)) => Some(format!("{a}-{b}")),
                (Some(a), None) => Some(a),
                _ => None,
            };
            let raw = format!(
                "{} ({}). {}. {}{}",
                authors.join(", "),
                year.clone().unwrap_or_else(|| "n.d.".into()),
                title.clone().unwrap_or_default(),
                container.clone().unwrap_or_default(),
                doi.as_ref().map(|d| format!(". https://doi.org/{d}")).unwrap_or_default()
            );
            Reference { id, raw, number: None, key: None, doi, authors, year, title, container, volume: first(&["VL"]), issue: first(&["IS"]), pages }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bib_basic() {
        let src = r#"
@article{smith2020,
  author = {Smith, John and Doe, Jane and Çelik, Ö.},
  title = {Deep {Learning} for Food Safety},
  journal = {Journal of Food Science},
  year = 2020, volume = {85}, number = {3}, pages = {123--134},
  doi = {10.1111/1750-3841.15000}
}
@comment{ignored}
"#;
        let r = parse_bib(src);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].authors, vec!["Smith", "Doe", "Çelik"]);
        assert_eq!(r[0].title.as_deref(), Some("Deep Learning for Food Safety"));
        assert_eq!(r[0].pages.as_deref(), Some("123-134"));
        assert_eq!(r[0].key.as_deref(), Some("smith2020"));
    }

    #[test]
    fn ris_basic() {
        let src = "TY  - JOUR\nAU  - Smith, John\nAU  - Doe, Jane\nTI  - A title\nJO  - J Test\nPY  - 2019/05/01\nVL  - 4\nSP  - 10\nEP  - 20\nDO  - 10.1234/abc\nER  - \n";
        let r = parse_ris(src);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].authors, vec!["Smith", "Doe"]);
        assert_eq!(r[0].year.as_deref(), Some("2019"));
        assert_eq!(r[0].pages.as_deref(), Some("10-20"));
        assert_eq!(r[0].doi.as_deref(), Some("10.1234/abc"));
    }
}
