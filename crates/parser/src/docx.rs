//! .docx reading (ZIP + WordprocessingML). Read-only; never writes.

use crate::{ParseError, Para};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Cursor, Read};

fn read_entry(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn local(name: &[u8]) -> &[u8] {
    match name.iter().position(|b| *b == b':') {
        Some(i) => &name[i + 1..],
        None => name,
    }
}

/// Extract paragraphs from a WordprocessingML part.
pub fn paragraphs_from_xml(xml: &str) -> Vec<Para> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut numbered = false;
    let mut heading = false;
    let mut in_t = false;
    let mut in_p = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local(e.name().as_ref()) {
                b"p" => {
                    in_p = true;
                    cur.clear();
                    numbered = false;
                    heading = false;
                }
                b"t" => in_t = true,
                b"numPr" => numbered = true,
                b"pStyle" => {
                    if let Some(a) = e.attributes().flatten().find(|a| local(a.key.as_ref()) == b"val") {
                        let v = String::from_utf8_lossy(&a.value).to_lowercase();
                        if v.starts_with("heading") || v.starts_with("başlık") || v == "title" {
                            heading = true;
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(e)) => match local(e.name().as_ref()) {
                b"tab" => cur.push(' '),
                b"br" | b"cr" => cur.push(' '),
                b"numPr" => numbered = true,
                b"pStyle" => {
                    if let Some(a) = e.attributes().flatten().find(|a| local(a.key.as_ref()) == b"val") {
                        let v = String::from_utf8_lossy(&a.value).to_lowercase();
                        if v.starts_with("heading") || v.starts_with("başlık") || v == "title" {
                            heading = true;
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) => {
                if in_t && in_p {
                    if let Ok(s) = t.unescape() {
                        cur.push_str(&s);
                    }
                }
            }
            Ok(Event::End(e)) => match local(e.name().as_ref()) {
                b"t" => in_t = false,
                b"p" => {
                    in_p = false;
                    let text = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() {
                        out.push(Para { text, numbered, heading });
                    }
                    cur.clear();
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    out
}

/// Returns (body paragraphs, note paragraphs from footnotes/endnotes).
pub fn read_docx(bytes: &[u8]) -> Result<(Vec<Para>, Vec<Para>), ParseError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| ParseError::Docx(e.to_string()))?;
    let doc = read_entry(&mut zip, "word/document.xml")
        .ok_or_else(|| ParseError::Docx("word/document.xml not found".into()))?;
    let body = paragraphs_from_xml(&doc);
    let mut notes = Vec::new();
    for part in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(x) = read_entry(&mut zip, part) {
            notes.extend(paragraphs_from_xml(&x));
        }
    }
    Ok((body, notes))
}
