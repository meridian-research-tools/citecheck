//! CiteCheck parser layer: fully local reading of .docx / .md / .bib / .ris / pasted text.
//! Never modifies input files.

pub mod bibfile;
pub mod citations;
pub mod docx;
pub mod model;
pub mod refparse;
pub mod testutil;

pub use model::*;

use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("could not read .docx: {0}")]
    Docx(String),
    #[error("I/O error: {0}")]
    Io(String),
    #[error("unsupported file type: {0}")]
    Unsupported(String),
}

/// A paragraph-level unit of text.
#[derive(Debug, Clone)]
pub struct Para {
    pub text: String,
    /// Paragraph is an auto-numbered list item (Word numPr).
    pub numbered: bool,
    pub heading: bool,
}

static HEADING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\d+[.)]?\s*)?(references?|reference list|references cited|bibliography|works cited|literature cited|sources|kaynakça|kaynakca|kaynaklar|kaynakça listesi|referanslar|literatür)\s*:?$",
    )
    .unwrap()
});
static END_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\d+[.)]?\s*)?(appendix|appendices|supplementary.*|ekler?|ek[\s-]*\d*|acknowledg(?:e)?ments?|teşekkür|özgeçmiş|author contributions)\s*:?$").unwrap()
});
static MD_LINK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\(([^)]*)\)").unwrap());

fn heading_key(t: &str) -> String {
    t.trim()
        .trim_start_matches('#')
        .trim()
        .trim_matches('*')
        .trim_matches('_')
        .trim()
        .to_string()
}

fn is_ref_heading(t: &str) -> bool {
    HEADING_RE.is_match(&heading_key(t))
}

fn lowercase_start(s: &str) -> bool {
    s.chars().next().map(|c| c.is_lowercase()).unwrap_or(false)
}

fn body_markdown_links(s: &str) -> String {
    MD_LINK_RE
        .replace_all(s, |c: &regex::Captures| {
            let inner = &c[1];
            if !inner.is_empty() && inner.chars().all(|ch| ch.is_ascii_digit() || " ,-–;".contains(ch)) {
                format!("[{inner}]")
            } else {
                inner.to_string()
            }
        })
        .to_string()
}

/// Core assembly: split paragraphs into body and reference section, then parse both.
pub fn assemble(paras: Vec<Para>, notes: Vec<Para>, kind: SourceKind, all_refs_if_no_heading: bool) -> ParsedDocument {
    let mut warnings = Vec::new();
    let heading_idx = paras
        .iter()
        .enumerate()
        .rev()
        .find(|(i, p)| is_ref_heading(&p.text) && *i + 1 < paras.len())
        .map(|(i, _)| i);

    let (body, ref_paras): (Vec<Para>, Vec<Para>) = match heading_idx {
        Some(i) => {
            let mut refs = Vec::new();
            for p in &paras[i + 1..] {
                if END_RE.is_match(&heading_key(&p.text)) {
                    break;
                }
                refs.push(p.clone());
            }
            (paras[..i].to_vec(), refs)
        }
        None => {
            if all_refs_if_no_heading {
                (vec![], paras.clone())
            } else {
                warnings.push("no_reference_section".to_string());
                (paras.clone(), vec![])
            }
        }
    };

    // Build reference entries (join wrapped lines that start in lowercase).
    let mut entries: Vec<(String, bool)> = Vec::new();
    for p in &ref_paras {
        let t = p.text.trim();
        if t.is_empty() {
            continue;
        }
        if kind == SourceKind::Markdown || kind == SourceKind::Text {
            let (lab, rest) = refparse::strip_label(t);
            if lab.is_none() && lowercase_start(&rest) {
                if let Some(last) = entries.last_mut() {
                    last.0.push(' ');
                    last.0.push_str(t);
                    continue;
                }
            }
        }
        entries.push((t.to_string(), p.numbered));
    }
    let mut counter = 0u32;
    let mut references = Vec::new();
    for (id, (text, numbered)) in entries.iter().enumerate() {
        let mut r = refparse::parse_reference(id, text);
        if *numbered {
            counter += 1;
            if r.number.is_none() {
                r.number = Some(counter);
            }
        }
        references.push(r);
    }
    references.retain(|r| !r.raw.trim().is_empty() && r.raw.chars().filter(|c| c.is_alphabetic()).count() >= 6);
    for (i, r) in references.iter_mut().enumerate() {
        r.id = i;
    }

    // Citations from body (+ footnotes/endnotes).
    let mut cites = Vec::new();
    for p in body.iter().chain(notes.iter()) {
        if p.heading && p.text.chars().count() < 80 && is_ref_heading(&p.text) {
            continue;
        }
        let text = if kind == SourceKind::Markdown { body_markdown_links(&p.text) } else { p.text.clone() };
        cites.extend(citations::extract_citations(&text));
    }
    if references.is_empty() && !all_refs_if_no_heading {
        warnings.push("no_references_found".to_string());
    }
    ParsedDocument { source_kind: kind, citations: cites, references, warnings }
}

pub fn parse_markdown(src: &str) -> ParsedDocument {
    let mut paras = Vec::new();
    let mut in_code = false;
    let mut in_front = false;
    for (i, line) in src.lines().enumerate() {
        let t = line.trim_end();
        if i == 0 && t.trim() == "---" {
            in_front = true;
            continue;
        }
        if in_front {
            if t.trim() == "---" || t.trim() == "..." {
                in_front = false;
            }
            continue;
        }
        if t.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || t.trim().is_empty() {
            continue;
        }
        let heading = t.trim_start().starts_with('#');
        paras.push(Para { text: t.trim().to_string(), numbered: false, heading });
    }
    assemble(paras, vec![], SourceKind::Markdown, false)
}

/// Pasted bibliography text. If a "References" heading exists it is honoured,
/// otherwise every non-empty line is a reference entry.
pub fn parse_text(src: &str) -> ParsedDocument {
    let paras: Vec<Para> = src
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| Para { text: l.to_string(), numbered: false, heading: false })
        .collect();
    assemble(paras, vec![], SourceKind::Text, true)
}

pub fn parse_docx_bytes(bytes: &[u8]) -> Result<ParsedDocument, ParseError> {
    let (body, notes) = docx::read_docx(bytes)?;
    Ok(assemble(body, notes, SourceKind::Docx, false))
}

pub fn parse_bytes(file_name: &str, bytes: &[u8]) -> Result<ParsedDocument, ParseError> {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let text = || {
        let s = String::from_utf8_lossy(bytes);
        s.trim_start_matches('\u{feff}').to_string()
    };
    match ext.as_str() {
        "docx" => parse_docx_bytes(bytes),
        "md" | "markdown" => Ok(parse_markdown(&text())),
        "txt" => Ok(parse_text(&text())),
        "bib" => Ok(ParsedDocument {
            source_kind: SourceKind::Bib,
            citations: vec![],
            references: bibfile::parse_bib(&text()),
            warnings: vec![],
        }),
        "ris" => Ok(ParsedDocument {
            source_kind: SourceKind::Ris,
            citations: vec![],
            references: bibfile::parse_ris(&text()),
            warnings: vec![],
        }),
        other => Err(ParseError::Unsupported(other.to_string())),
    }
}

/// Read-only: opens the file for reading only.
pub fn parse_file(path: &Path) -> Result<ParsedDocument, ParseError> {
    let bytes = std::fs::read(path).map_err(|e| ParseError::Io(e.to_string()))?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    parse_bytes(name, &bytes)
}

#[cfg(test)]
mod tests;
