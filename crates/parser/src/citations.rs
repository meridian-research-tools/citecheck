//! In-text citation extraction (numeric and author-year).

use crate::model::{Citation, CitationKind};
use regex::Regex;
use std::sync::LazyLock;

const SUR: &str = r"\p{Lu}[\p{L}'’\-]+";
const YEAR: &str = r"(?:19|20)\d{2}[a-z]?\b";

static NUMERIC_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\s*(\d+(?:\s*[,;–—-]\s*\d+)*)\s*\]").unwrap()
});
static PAREN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^()]{3,400})\)").unwrap());
static PART_RE: LazyLock<Regex> = LazyLock::new(|| {
    let join = r"(?:\s*,\s*|\s+(?:and|&|ve|ile)\s+|\s*&\s*|\s+)";
    Regex::new(&format!(
        r"^\s*(?:(?:see also|see|e\.g\.|eg|cf\.|bkz\.?|örn\.?|i\.e\.|also)\s*,?\s+)*(?P<a>{SUR}(?:{join}{SUR})*(?:\s+et\s+al\.?)?)\s*,?\s*(?P<y>{YEAR})"
    ))
    .unwrap()
});
static EXTRA_YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^\s*,\s*({YEAR})")).unwrap());
static NARR_RE: LazyLock<Regex> = LazyLock::new(|| {
    let join2 = r"(?:\s*,\s*|\s+(?:and|&|ve|ile)\s+|\s*&\s*)";
    Regex::new(&format!(
        r"(?P<a>{SUR}(?:{join2}{SUR})*(?:\s+et\s+al\.?)?)(?:['’]\p{{L}}+)?\s*\(\s*(?P<y>{YEAR}(?:\s*[,;]\s*{YEAR})*)"
    ))
    .unwrap()
});
static SUR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(SUR).unwrap());
static YEAR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(YEAR).unwrap());

const STOP: &[&str] = &[
    "In", "On", "The", "At", "For", "From", "Since", "By", "After", "Between", "During", "Until",
    "Before", "Figure", "Table", "Fig", "Eq", "Et", "Al", "And", "Ve", "Ile", "See", "Also", "Such",
    "As", "Of", "Mart", "Nisan",
];

/// Turkish possessive/case suffix: "Çelik'in" -> "Çelik" (but keep "O'Brien").
fn strip_suffix_apostrophe(w: &str) -> String {
    let chars: Vec<char> = w.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if (*c == '\'' || *c == '’') && i > 0 {
            if let Some(n) = chars.get(i + 1) {
                if n.is_lowercase() {
                    return chars[..i].iter().collect();
                }
            }
        }
    }
    w.to_string()
}

fn authors_from(a: &str) -> Vec<String> {
    SUR_RE
        .find_iter(a)
        .map(|m| strip_suffix_apostrophe(m.as_str()))
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

fn context(text: &str, start: usize, end: usize) -> String {
    let mut s = start.saturating_sub(70);
    while s > 0 && !text.is_char_boundary(s) {
        s -= 1;
    }
    let mut e = (end + 70).min(text.len());
    while e < text.len() && !text.is_char_boundary(e) {
        e += 1;
    }
    let mut c = text[s..e].split_whitespace().collect::<Vec<_>>().join(" ");
    if s > 0 {
        c = format!("…{c}");
    }
    if e < text.len() {
        c.push('…');
    }
    c
}

pub fn expand_numbers(inner: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for piece in inner.split([',', ';']) {
        let piece = piece.trim();
        let dash: Vec<&str> = piece.split(['-', '–', '—']).map(|p| p.trim()).collect();
        if dash.len() == 2 {
            if let (Ok(a), Ok(b)) = (dash[0].parse::<u32>(), dash[1].parse::<u32>()) {
                if a <= b && b - a <= 300 {
                    out.extend(a..=b);
                    continue;
                }
            }
        }
        if let Ok(n) = piece.parse::<u32>() {
            out.push(n);
        }
    }
    out
}

pub fn extract_citations(text: &str) -> Vec<Citation> {
    let mut out = Vec::new();

    for m in NUMERIC_RE.captures_iter(text) {
        let whole = m.get(0).unwrap();
        let nums = expand_numbers(&m[1]);
        if nums.is_empty() || nums.iter().any(|n| *n == 0 || *n >= 1000) {
            continue;
        }
        out.push(Citation {
            raw: whole.as_str().to_string(),
            kind: CitationKind::Numeric,
            numbers: nums,
            authors: vec![],
            year: None,
            context: context(text, whole.start(), whole.end()),
        });
    }

    // Parenthetical author-year: (Smith, 2020; Jones & Lee, 2019)
    for p in PAREN_RE.captures_iter(text) {
        let inner = p.get(1).unwrap();
        for part in inner.as_str().split(';') {
            let Some(c) = PART_RE.captures(part) else { continue };
            let authors = authors_from(&c["a"]);
            if authors.is_empty() {
                continue;
            }
            let ym = c.name("y").unwrap();
            let mut years = vec![ym.as_str().to_string()];
            let mut rest = &part[ym.end()..];
            while let Some(e) = EXTRA_YEAR_RE.captures(rest) {
                years.push(e[1].to_string());
                rest = &rest[e.get(0).unwrap().end()..];
            }
            for y in years {
                out.push(Citation {
                    raw: format!("({})", part.trim()),
                    kind: CitationKind::AuthorYear,
                    numbers: vec![],
                    authors: authors.clone(),
                    year: Some(y),
                    context: context(text, p.get(0).unwrap().start(), p.get(0).unwrap().end()),
                });
            }
        }
    }

    // Narrative: Smith (2020), Smith and Jones (2019, 2020)
    for n in NARR_RE.captures_iter(text) {
        let authors = authors_from(&n["a"]);
        if authors.is_empty() {
            continue;
        }
        let whole = n.get(0).unwrap();
        for ym in YEAR_RE.find_iter(&n["y"]) {
            out.push(Citation {
                raw: format!("{} ({})", n["a"].trim(), ym.as_str()),
                kind: CitationKind::AuthorYear,
                numbers: vec![],
                authors: authors.clone(),
                year: Some(ym.as_str().to_string()),
                context: context(text, whole.start(), whole.end()),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_forms() {
        let c = extract_citations("As shown [1], and later [2, 4] and [6-8].");
        let nums: Vec<Vec<u32>> = c.iter().map(|x| x.numbers.clone()).collect();
        assert_eq!(nums, vec![vec![1], vec![2, 4], vec![6, 7, 8]]);
    }

    #[test]
    fn apa_parenthetical() {
        let c = extract_citations("Prior work (Smith & Jones, 2020; Yılmaz et al., 2019a) agrees (see Lee, 2018, p. 4).");
        let v: Vec<(String, String)> = c.iter().map(|x| (x.authors[0].clone(), x.year.clone().unwrap())).collect();
        assert_eq!(
            v,
            vec![("Smith".into(), "2020".into()), ("Yılmaz".into(), "2019a".into()), ("Lee".into(), "2018".into())]
        );
    }

    #[test]
    fn narrative_and_turkish() {
        let c = extract_citations("Kaya ve Demir (2021) bunu göstermiştir; ayrıca Çelik'in (2017) bulguları.");
        let v: Vec<(Vec<String>, String)> = c.iter().map(|x| (x.authors.clone(), x.year.clone().unwrap())).collect();
        assert!(v.contains(&(vec!["Kaya".into(), "Demir".into()], "2021".into())));
        assert!(v.contains(&(vec!["Çelik".into()], "2017".into())));
    }

    #[test]
    fn no_false_positive_in_sentence() {
        let c = extract_citations("The sample was heated (In 2020 we changed protocol) and (n = 25).");
        assert!(c.is_empty(), "{c:?}");
    }
}
