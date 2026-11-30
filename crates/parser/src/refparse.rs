//! Parsing of a single bibliography entry into structured fields.

use crate::model::Reference;
use regex::Regex;
use std::sync::LazyLock;

static DOI_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\b(10\.\d{4,9}/[^\s"<>]+)"#).unwrap());
static URL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\bhttps?://[^\s"<>]+"#).unwrap());
static LABEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:\[(\d{1,3})\]|\((\d{1,3})\)|(\d{1,3})[.)])\s+").unwrap());
static BULLET_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[-*•]\s+").unwrap());
static PAREN_YEAR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\(\s*((?:19|20)\d{2}[a-z]?|n\.d\.|t\.y\.)\s*(?:,[^)]{0,20})?\)").unwrap()
});
static ANY_YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b((?:19|20)\d{2}[a-z]?)\b").unwrap());
static QUOTED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[“"]([^”"]{4,})[”"]"#).unwrap());
static VOL_ISSUE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)\s*\(\s*([\w\-–]+)\s*\)").unwrap());
static VANC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r";\s*(\d+)\s*(?:\(\s*([\w\-–]+)\s*\))?\s*:\s*([\w\-–]+)").unwrap());
static PAGES_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:pp?\.?\s*|,\s*|:\s*)(\d+\s*[-–—]\s*\d+|[A-Za-z]?\d+)\s*\.?\s*$").unwrap()
});
static PAGES_RANGE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d+)\s*[-–—]\s*(\d+)\b").unwrap());
static IEEE_VOL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bvol\.?\s*(\d+)").unwrap());
static IEEE_NO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bno\.?\s*(\d+)").unwrap());
static IEEE_PP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bpp?\.?\s*(\d+(?:\s*[-–—]\s*\d+)?)").unwrap());
static AUTHOR_JOIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*(?:,\s*)?(?:&|\band\b|\bve\b|\bile\b)\s*").unwrap());
static MD_LINK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\(([^)]*)\)").unwrap());
static ITALIC_UNDERSCORE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[\s(\[])_([^_]+)_([\s.,;:)\]]|$)").unwrap());
static VANC_AUTH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^((?:[\p{L}'’\-]+(?: [\p{L}'’\-]+)?\s\p{Lu}{1,3}\s*,\s*)*[\p{L}'’\-]+(?: [\p{L}'’\-]+)?\s\p{Lu}{1,3})\.\s+").unwrap()
});
static LEADING_INITIALS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\p{Lu}\.?\s*-?\s*)+\s+").unwrap());
static INITIALS_ONLY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\p{Lu}\.?\s*-?\s*)+$").unwrap());
static TRAILING_INITIALS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.*\S)\s+\p{Lu}{1,3}\.?$").unwrap());

/// Remove markdown emphasis / links so raw text is plain.
pub fn strip_markup(s: &str) -> String {
    let s = MD_LINK_RE.replace_all(s, "$1 $2");
    let s = s.replace("**", "").replace('*', "");
    let mut out = s.to_string();
    // repeat for adjacent italics
    for _ in 0..3 {
        let next = ITALIC_UNDERSCORE_RE.replace_all(&out, "$1$2$3").to_string();
        if next == out {
            break;
        }
        out = next;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn extract_doi(s: &str) -> Option<String> {
    let m = DOI_RE.captures(s)?;
    let mut d = m.get(1)?.as_str().to_string();
    loop {
        let last = d.chars().last()?;
        let trim = match last {
            '.' | ',' | ';' | ':' | ']' | '}' | '>' | '\'' | '"' => true,
            ')' => d.matches(')').count() > d.matches('(').count(),
            _ => false,
        };
        if trim {
            d.pop();
        } else {
            break;
        }
    }
    Some(d.to_lowercase())
}

/// Returns (number label, text without label/bullet).
pub fn strip_label(s: &str) -> (Option<u32>, String) {
    if let Some(c) = LABEL_RE.captures(s) {
        let n = (1..=3)
            .find_map(|i| c.get(i))
            .and_then(|m| m.as_str().parse::<u32>().ok());
        let rest = s[c.get(0).unwrap().end()..].to_string();
        return (n, rest);
    }
    if let Some(m) = BULLET_RE.find(s) {
        return (None, s[m.end()..].to_string());
    }
    (None, s.to_string())
}

fn is_abbrev(word: &str) -> bool {
    let w = word.trim_end_matches('.').to_lowercase();
    matches!(
        w.as_str(),
        "vol" | "no" | "pp" | "p" | "ed" | "eds" | "al" | "dr" | "prof" | "st" | "cf" | "vs" | "ver" | "sci" | "j" | "int" | "proc" | "rev" | "univ" | "inc" | "çev" | "yay" | "der" | "ss" | "s" | "cilt" | "sayı"
    )
}

/// Split into sentences at ". ", "? ", "! " while not splitting after initials/abbreviations.
fn split_sentences(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if (c == '.' || c == '?' || c == '!') && (i + 1 == chars.len() || chars[i + 1].is_whitespace()) {
            // preceding word
            let mut j = i;
            while j > start && !chars[j - 1].is_whitespace() {
                j -= 1;
            }
            let word: String = chars[j..i].iter().collect();
            let wchars: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
            let is_initial = c == '.'
                && ((wchars.len() == 1 && wchars[0].is_uppercase())
                    || (wchars.len() <= 3 && !word.is_empty() && word.chars().all(|c| c.is_uppercase() || c == '.' || c == '-') && word.contains('.')));
            let is_ab = c == '.' && is_abbrev(&word);
            if !is_initial && !is_ab {
                let seg: String = chars[start..=i].iter().collect();
                let seg = seg.trim().to_string();
                if !seg.is_empty() {
                    out.push(seg);
                }
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < chars.len() {
        let seg: String = chars[start..].iter().collect();
        let seg = seg.trim().to_string();
        if !seg.is_empty() {
            out.push(seg);
        }
    }
    out
}

fn clean_field(s: &str) -> String {
    s.trim()
        .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '"' | '“' | '”' | '\'' | ' '))
        .trim()
        .to_string()
}

/// Parse author string into surnames.
pub fn parse_authors(s: &str) -> Vec<String> {
    let mut s = s.trim().trim_end_matches(['.', ',', ' ']).to_string();
    for suffix in [" et al", " vd", " ve diğerleri", " ve ark"] {
        if let Some(pos) = s.to_lowercase().rfind(suffix) {
            if pos + suffix.len() >= s.trim_end_matches('.').len() {
                s.truncate(pos);
            }
        }
    }
    let s = s.trim().trim_end_matches([',', '.', ' ']).to_string();
    if s.is_empty() {
        return vec![];
    }
    let mut out: Vec<String> = Vec::new();
    if s.contains(';') {
        for seg in s.split(';') {
            let seg = AUTHOR_JOIN_RE.replace_all(seg, "").trim().to_string();
            if seg.is_empty() {
                continue;
            }
            let sn = seg.split(',').next().unwrap_or("").trim().to_string();
            if !sn.is_empty() {
                out.push(sn);
            }
        }
    } else {
        let joined = AUTHOR_JOIN_RE.replace_all(&s, ", ").to_string();
        for seg in joined.split(',') {
            let seg = seg.trim();
            if seg.is_empty() || INITIALS_ONLY_RE.is_match(seg) {
                continue;
            }
            let mut name = seg.to_string();
            if let Some(m) = LEADING_INITIALS_RE.find(&name) {
                name = name[m.end()..].to_string();
            } else if let Some(c) = TRAILING_INITIALS_RE.captures(&name) {
                name = c.get(1).unwrap().as_str().to_string();
            }
            let name = name.trim().to_string();
            if !name.is_empty() && name.chars().any(|c| c.is_alphabetic()) {
                out.push(name);
            }
        }
    }
    out.truncate(40);
    out
}

fn year_of(s: &str) -> Option<String> {
    ANY_YEAR_RE.captures(s).map(|c| c[1].to_string())
}

fn set_vol_pages(r: &mut Reference, tail: &str) {
    let mut t = tail.to_string();
    if let Some(c) = VOL_ISSUE_RE.captures(&t) {
        r.volume = Some(c[1].to_string());
        r.issue = Some(c[2].to_string());
        let range = c.get(0).unwrap().range();
        t.replace_range(range, " ");
    } else if let Some(c) = VANC_RE.captures(&t) {
        r.volume = Some(c[1].to_string());
        r.issue = c.get(2).map(|m| m.as_str().to_string());
        r.pages = Some(c[3].to_string());
        return;
    } else if let Some(c) = IEEE_VOL_RE.captures(&t) {
        r.volume = Some(c[1].to_string());
    }
    if r.issue.is_none() {
        if let Some(c) = IEEE_NO_RE.captures(&t) {
            r.issue = Some(c[1].to_string());
        }
    }
    if let Some(c) = IEEE_PP_RE.captures(&t) {
        r.pages = Some(c[1].replace(' ', ""));
    } else if let Some(c) = PAGES_RANGE_RE.captures(&t) {
        r.pages = Some(format!("{}-{}", &c[1], &c[2]));
    } else if let Some(c) = PAGES_RE.captures(&t) {
        r.pages = Some(c[1].replace(' ', ""));
    }
    if r.volume.is_none() {
        // "Journal, 12, 45-67"
        let parts: Vec<&str> = t.split(',').map(|p| p.trim()).collect();
        for p in &parts {
            if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() && p.len() <= 4 && Some(p.to_string()) != r.year {
                r.volume = Some(p.to_string());
                break;
            }
        }
    }
}

/// Parse one raw bibliography line (label/bullet may still be present).
pub fn parse_reference(id: usize, raw_in: &str) -> Reference {
    let (number, body) = strip_label(raw_in);
    let raw = strip_markup(&body);
    let mut r = Reference { id, raw: raw.clone(), number, ..Default::default() };
    r.doi = extract_doi(&raw);
    // text without DOI/URL
    let mut clean = URL_RE.replace_all(&raw, " ").to_string();
    clean = DOI_RE.replace_all(&clean, " ").to_string();
    for p in ["doi:", "DOI:", "DOI", "Available at:", "Available:", "Erişim:", "Retrieved from", "doi.org/"] {
        clean = clean.replace(p, " ");
    }
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim().trim_end_matches([',', ';', ' ']).to_string();

    if let Some(m) = PAREN_YEAR_RE.captures(&clean) {
        // APA / Harvard
        let whole = m.get(0).unwrap();
        let y = m.get(1).unwrap().as_str();
        if y.to_lowercase().starts_with(['n', 't']) {
            r.year = None;
        } else {
            r.year = Some(y.to_string());
        }
        r.authors = parse_authors(&clean[..whole.start()]);
        let rest = clean[whole.end()..].trim_start_matches(['.', ',', ':', ';', ' ']).to_string();
        let sents = split_sentences(&rest);
        if let Some(t) = sents.first() {
            r.title = Some(clean_field(t));
        }
        if sents.len() >= 2 {
            let tail = sents[1..].join(" ");
            let container = tail.split(',').next().unwrap_or("");
            let container = clean_field(container);
            // For books the second sentence is a publisher; keep as container anyway.
            if !container.is_empty() && !container.chars().all(|c| c.is_ascii_digit()) {
                r.container = Some(container);
            }
            set_vol_pages(&mut r, &tail);
        }
    } else if let Some(q) = QUOTED_RE.captures(&clean) {
        // IEEE
        let whole = q.get(0).unwrap();
        r.authors = parse_authors(&clean[..whole.start()]);
        r.title = Some(clean_field(&q[1]));
        let tail = clean[whole.end()..].trim_start_matches([',', '.', ' ']).to_string();
        let container = clean_field(tail.split(',').next().unwrap_or(""));
        if !container.is_empty() {
            r.container = Some(container);
        }
        r.year = year_of(&tail).or_else(|| year_of(&clean));
        set_vol_pages(&mut r, &tail);
    } else {
        // Vancouver-ish / generic: Authors. Title. Container. Year;Vol(Issue):Pages
        let mut sents = split_sentences(&clean);
        if let Some(c) = VANC_AUTH_RE.captures(&clean) {
            let rest = &clean[c.get(0).unwrap().end()..];
            let mut v = vec![c[1].to_string()];
            v.extend(split_sentences(rest));
            sents = v;
        }
        if sents.len() >= 2 {
            r.authors = parse_authors(&sents[0]);
            r.title = Some(clean_field(&sents[1]));
            if sents.len() >= 3 {
                let c = clean_field(&ANY_YEAR_RE.replace_all(&sents[2], ""));
                let c = c.split(';').next().unwrap_or("").to_string();
                let c = clean_field(&c);
                if !c.is_empty() {
                    r.container = Some(c);
                }
                set_vol_pages(&mut r, &sents[2..].join(" "));
            }
        } else {
            // single sentence: authors up to first comma
            r.authors = parse_authors(clean.split(',').next().unwrap_or(""));
        }
        r.year = year_of(&clean);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apa_with_doi() {
        let r = parse_reference(
            0,
            "Smith, J. A., & Jones, B. (2020). Deep learning for food safety. Journal of Food Science, 85(3), 123-134. https://doi.org/10.1111/1750-3841.15000",
        );
        assert_eq!(r.doi.as_deref(), Some("10.1111/1750-3841.15000"));
        assert_eq!(r.authors, vec!["Smith", "Jones"]);
        assert_eq!(r.year.as_deref(), Some("2020"));
        assert_eq!(r.title.as_deref(), Some("Deep learning for food safety"));
        assert_eq!(r.container.as_deref(), Some("Journal of Food Science"));
        assert_eq!(r.volume.as_deref(), Some("85"));
        assert_eq!(r.issue.as_deref(), Some("3"));
        assert_eq!(r.pages.as_deref(), Some("123-134"));
    }

    #[test]
    fn turkish_apa() {
        let r = parse_reference(
            1,
            "Yılmaz, Ş., & Çelik, Ö. (2019). Süt ürünlerinde aflatoksin düzeyinin belirlenmesi. Gıda Dergisi, 44(2), 201-210.",
        );
        assert_eq!(r.authors, vec!["Yılmaz", "Çelik"]);
        assert_eq!(r.year.as_deref(), Some("2019"));
        assert_eq!(r.title.as_deref(), Some("Süt ürünlerinde aflatoksin düzeyinin belirlenmesi"));
        assert_eq!(r.container.as_deref(), Some("Gıda Dergisi"));
        assert!(r.doi.is_none());
    }

    #[test]
    fn ieee() {
        let r = parse_reference(
            2,
            "[3] A. B. Kaya and C. Demir, \"Rapid detection of adulteration,\" IEEE Sensors J., vol. 12, no. 4, pp. 55-60, 2021, doi: 10.1109/JSEN.2021.12345.",
        );
        assert_eq!(r.number, Some(3));
        assert_eq!(r.authors, vec!["Kaya", "Demir"]);
        assert_eq!(r.title.as_deref(), Some("Rapid detection of adulteration"));
        assert_eq!(r.year.as_deref(), Some("2021"));
        assert_eq!(r.volume.as_deref(), Some("12"));
        assert_eq!(r.issue.as_deref(), Some("4"));
        assert_eq!(r.pages.as_deref(), Some("55-60"));
        assert_eq!(r.doi.as_deref(), Some("10.1109/jsen.2021.12345"));
    }

    #[test]
    fn vancouver() {
        let r = parse_reference(3, "Smith J, Doe A. Effects of heat on milk. Dairy Sci. 2018;12(3):45-67.");
        assert_eq!(r.authors, vec!["Smith", "Doe"]);
        assert_eq!(r.year.as_deref(), Some("2018"));
        assert_eq!(r.title.as_deref(), Some("Effects of heat on milk"));
        assert_eq!(r.volume.as_deref(), Some("12"));
        assert_eq!(r.pages.as_deref(), Some("45-67"));
    }

    #[test]
    fn doi_trailing_paren() {
        assert_eq!(extract_doi("see 10.1016/S0140-6736(20)30183-5)."), Some("10.1016/s0140-6736(20)30183-5".into()));
    }
}
