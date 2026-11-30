//! Report and bibliography export (Markdown / CSV / HTML / BibTeX / RIS).

use crate::model::*;
use crate::priority_order;
use citecheck_parser::Reference;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Tr,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        if s.eq_ignore_ascii_case("tr") {
            Lang::Tr
        } else {
            Lang::En
        }
    }
}

fn t(l: Lang, en: &'static str, tr: &'static str) -> &'static str {
    match l {
        Lang::En => en,
        Lang::Tr => tr,
    }
}

pub const APP_NAME: &str = "CiteCheck";
pub const APP_VERSION: &str = "1.0.2";

pub fn disclaimer(l: Lang) -> &'static str {
    t(
        l,
        "This report is an automated preliminary review signal based on public bibliographic indexes (Crossref, OpenAlex); it is not a substitute for a definitive judgment.",
        "Bu rapor kamuya açık bibliyografik dizinlere (Crossref, OpenAlex) dayalı otomatik bir ön inceleme sinyalidir; kesin hüküm yerine geçmez.",
    )
}

pub fn status_label(l: Lang, s: Status) -> &'static str {
    match s {
        Status::Verified => t(l, "Verified", "Doğrulandı"),
        Status::DoiNotFound => t(l, "DOI Not Found", "DOI Bulunamadı"),
        Status::MetadataMismatch => t(l, "Metadata Mismatch", "Metadata Uyuşmazlığı"),
        Status::Retracted => t(l, "Retracted", "Geri Çekilmiş"),
        Status::Unverified => t(l, "Unverified", "Doğrulanamadı"),
        Status::Unchecked => t(l, "Not checked (offline)", "Kontrol edilmedi (çevrimdışı)"),
    }
}

pub fn signal_text(l: Lang, s: &Signal) -> String {
    let d = s.detail.clone().unwrap_or_default();
    match s.code {
        SignalCode::DoiResolves => t(l, "DOI resolves to a matching record", "DOI eşleşen bir kayda çözülüyor").to_string(),
        SignalCode::DoiNotFound => format!("{} {}", t(l, "DOI not found in Crossref/OpenAlex:", "DOI Crossref/OpenAlex'te bulunamadı:"), d),
        SignalCode::DoiOtherWork => format!("{} ({})", t(l, "DOI points to a different work", "DOI başka bir esere gidiyor"), d),
        SignalCode::YearMismatch => format!("{}: {}", t(l, "Year differs", "Yıl farklı"), d),
        SignalCode::EarlyViewYearDiff => format!(
            "{}: {}",
            t(l, "Early View Year Difference", "Erken Görünüm Yıl Farkı"),
            d
        ),
        SignalCode::AuthorMismatch => format!("{}: {}", t(l, "Author surname not in official record", "Yazar soyadı resmi kayıtta yok"), d),
        SignalCode::TitleMismatch => format!("{} ({})", t(l, "Title differs", "Başlık farklı"), d),
        SignalCode::DoiSuggested => format!("{} {}", t(l, "Suggested DOI:", "Önerilen DOI:"), d),
        SignalCode::Retracted => t(l, "Record is marked as retracted", "Kayıt geri çekilmiş olarak işaretli").to_string(),
        SignalCode::RetractionSecondary => format!("{} ({})", t(l, "Retraction flag reported by secondary source", "Geri çekilme bilgisi ikincil kaynaktan"), d),
        SignalCode::ExpressionOfConcern => t(l, "Expression of concern issued", "Endişe bildirimi (expression of concern) mevcut").to_string(),
        SignalCode::NotInInternationalIndexes => t(
            l,
            "Not found in international indexes — manual check recommended",
            "Uluslararası dizinlerde bulunamadı — manuel kontrol önerilir",
        )
        .to_string(),
        SignalCode::NetworkError => format!("{}: {}", t(l, "Could not reach the index (not a finding about the reference)", "Dizine ulaşılamadı (kaynakça hakkında bir bulgu değildir)"), d),
        SignalCode::InsufficientFields => t(l, "Too few parsed fields to compare", "Karşılaştırma için yeterli alan ayrıştırılamadı").to_string(),
        SignalCode::Uncited => t(l, "Never cited in the text", "Metin içinde hiç atıf yapılmamış").to_string(),
        SignalCode::InTextYearMismatch => format!("{}: {}", t(l, "In-text year differs from reference list", "Metin içi yıl kaynakçadan farklı"), d),
        SignalCode::Duplicate => t(l, "Possible duplicate entry", "Olası yinelenen kayıt").to_string(),
    }
}

pub fn missing_hint_text(l: Lang, hint: &Option<String>) -> String {
    let Some(h) = hint else { return String::new() };
    let p: Vec<&str> = h.split(':').collect();
    match p.as_slice() {
        ["no_entry_number", n, m] => match l {
            Lang::En => format!("No entry numbered {n} (list has {m} entries)"),
            Lang::Tr => format!("{n} numaralı kayıt yok (listede {m} kayıt var)"),
        },
        ["year_differs", a, b] => match l {
            Lang::En => format!("Same author in reference list, but year {b} (text says {a})"),
            Lang::Tr => format!("Kaynakçada aynı yazar var, ancak yıl {b} (metinde {a})"),
        },
        _ => String::new(),
    }
}

fn signals_line(l: Lang, r: &ReferenceResult) -> String {
    r.signals.iter().map(|s| signal_text(l, s)).collect::<Vec<_>>().join(" | ")
}

fn md_escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn to_markdown(rep: &AnalysisReport, l: Lang) -> String {
    let s = &rep.summary;
    let mut o = String::new();
    o.push_str(&format!("# {} — {}\n\n", APP_NAME, t(l, "Reference & Citation Audit Report", "Kaynakça ve Atıf Denetim Raporu")));
    o.push_str(&format!("> {}\n\n", disclaimer(l)));
    if rep.offline {
        o.push_str(&format!("*{}*\n\n", t(l, "Offline mode: only local cross-checks were run.", "Çevrimdışı mod: yalnızca yerel çapraz kontroller çalıştırıldı.")));
    }
    o.push_str(&format!("## {}\n\n", t(l, "Summary", "Özet")));
    o.push_str(&format!("| {} | {} |\n|---|---|\n", t(l, "Item", "Öğe"), t(l, "Count", "Adet")));
    for (k, v) in [
        (t(l, "Total references", "Toplam referans"), s.total),
        (t(l, "Verified", "Doğrulandı"), s.verified),
        (t(l, "Mismatch / DOI error", "Uyuşmazlık / DOI hatası"), s.mismatch + s.doi_not_found),
        (t(l, "Retracted", "Geri çekilmiş"), s.retracted),
        (t(l, "Unverified", "Doğrulanamadı"), s.unverified),
        (t(l, "Not checked", "Kontrol edilmedi"), s.unchecked),
        (t(l, "In-text / reference gaps", "Metin-kaynakça eksikleri"), s.missing_in_references + s.uncited),
        (t(l, "Duplicate groups", "Yinelenen gruplar"), s.duplicate_groups),
    ] {
        o.push_str(&format!("| {k} | {v} |\n"));
    }
    o.push_str(&format!("\n## {}\n\n", t(l, "References (most suspicious first)", "Kaynaklar (en şüpheliler önce)")));
    for i in priority_order(rep) {
        let r = &rep.results[i];
        o.push_str(&format!("### {}. {}\n\n", r.reference.id + 1, status_label(l, r.status)));
        o.push_str(&format!("- **{}:** {}\n", t(l, "Reference", "Kaynak"), md_escape(&r.reference.raw)));
        if let Some(d) = &r.reference.doi {
            o.push_str(&format!("- **DOI:** {d}\n"));
        }
        let sl = signals_line(l, r);
        if !sl.is_empty() {
            o.push_str(&format!("- **{}:** {}\n", t(l, "Signals", "Sinyaller"), md_escape(&sl)));
        }
        if let Some(d) = &r.suggested_doi {
            o.push_str(&format!("- **{}:** https://doi.org/{d}\n", t(l, "Suggested DOI", "Önerilen DOI")));
        }
        let bad: Vec<&FieldDiff> = r.diffs.iter().filter(|d| !d.matches).collect();
        if !bad.is_empty() {
            o.push_str(&format!("\n| {} | {} | {} |\n|---|---|---|\n", t(l, "Field", "Alan"), t(l, "Document", "Belge"), t(l, "Official record", "Resmi kayıt")));
            for d in bad {
                o.push_str(&format!("| {} | {} | {} |\n", d.field, md_escape(d.document.as_deref().unwrap_or("—")), md_escape(d.official.as_deref().unwrap_or("—"))));
            }
        }
        o.push('\n');
    }
    if !rep.missing_in_references.is_empty() {
        o.push_str(&format!("## {}\n\n", t(l, "Cited in text but missing from the reference list", "Metinde geçen ancak kaynakçada bulunmayan atıflar")));
        for m in &rep.missing_in_references {
            let h = missing_hint_text(l, &m.hint);
            o.push_str(&format!("- `{}` — {}{}\n", m.raw, md_escape(&m.context), if h.is_empty() { String::new() } else { format!(" ({h})") }));
        }
        o.push('\n');
    }
    if !rep.uncited.is_empty() {
        o.push_str(&format!("## {}\n\n", t(l, "In the reference list but never cited", "Kaynakçada olup metinde hiç atıf yapılmayanlar")));
        for &i in &rep.uncited {
            o.push_str(&format!("- {}. {}\n", i + 1, md_escape(&rep.results[i].reference.raw)));
        }
        o.push('\n');
    }
    if !rep.duplicates.is_empty() {
        o.push_str(&format!("## {}\n\n", t(l, "Possible duplicates", "Olası yinelenen kayıtlar")));
        for g in &rep.duplicates {
            o.push_str(&format!("- {}\n", g.iter().map(|i| format!("#{}", i + 1)).collect::<Vec<_>>().join(", ")));
        }
        o.push('\n');
    }
    o.push_str(&format!("---\n\n*{}*\n", disclaimer(l)));
    o
}

fn csv_cell(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\"").replace('\n', " "))
}

pub fn to_csv(rep: &AnalysisReport, l: Lang) -> String {
    let mut o = String::from("\u{feff}");
    let head = [
        "#", t(l, "Status", "Durum"), t(l, "Reference", "Kaynak"), "DOI", t(l, "Suggested DOI", "Önerilen DOI"),
        t(l, "Signals", "Sinyaller"), t(l, "Times cited", "Atıf sayısı"),
    ];
    o.push_str(&head.iter().map(|h| csv_cell(h)).collect::<Vec<_>>().join(","));
    o.push_str("\r\n");
    for i in priority_order(rep) {
        let r = &rep.results[i];
        let row = [
            (r.reference.id + 1).to_string(),
            status_label(l, r.status).to_string(),
            r.reference.raw.clone(),
            r.reference.doi.clone().unwrap_or_default(),
            r.suggested_doi.clone().unwrap_or_default(),
            signals_line(l, r),
            r.cited_contexts.len().to_string(),
        ];
        o.push_str(&row.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
        o.push_str("\r\n");
    }
    o
}

fn h(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn to_html(rep: &AnalysisReport, l: Lang) -> String {
    let s = &rep.summary;
    let mut o = String::new();
    o.push_str(&format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><title>{} report</title><style>\
body{{font-family:Segoe UI,Arial,sans-serif;max-width:960px;margin:2rem auto;padding:0 1rem;color:#1f2933}}\
.sum{{display:flex;gap:.5rem;flex-wrap:wrap}}.card{{padding:.6rem 1rem;border-radius:8px;background:#eef1f5}}\
.card b{{display:block;font-size:1.4rem}}.ref{{border:1px solid #d5dbe3;border-left-width:6px;border-radius:6px;padding:.6rem 1rem;margin:.6rem 0}}\
.verified{{border-left-color:#2e9e5b}}.metadata_mismatch,.doi_not_found{{border-left-color:#e67e22}}.retracted{{border-left-color:#c0392b;background:#fdf1f0}}\
.unverified,.unchecked{{border-left-color:#8895a3}}.tag{{font-weight:600}}table{{border-collapse:collapse}}td,th{{border:1px solid #d5dbe3;padding:2px 8px}}\
.diff{{background:#fff3c4}}.note{{color:#52606d;font-size:.9rem;margin-top:2rem;border-top:1px solid #ccc;padding-top:1rem}}</style></head><body>",
        if l == Lang::Tr { "tr" } else { "en" },
        APP_NAME
    ));
    o.push_str(&format!("<h1>{} — {}</h1>", APP_NAME, t(l, "Reference &amp; Citation Audit Report", "Kaynakça ve Atıf Denetim Raporu")));
    o.push_str("<div class=\"sum\">");
    for (k, v) in [
        (t(l, "Total", "Toplam"), s.total),
        (t(l, "Verified", "Doğrulandı"), s.verified),
        (t(l, "Mismatch / DOI error", "Uyuşmazlık / DOI hatası"), s.mismatch + s.doi_not_found),
        (t(l, "Retracted", "Geri çekilmiş"), s.retracted),
        (t(l, "Unverified", "Doğrulanamadı"), s.unverified),
        (t(l, "Text gaps", "Metin-kaynakça eksikleri"), s.missing_in_references + s.uncited),
    ] {
        o.push_str(&format!("<div class=\"card\"><b>{v}</b>{}</div>", h(k)));
    }
    o.push_str("</div>");
    for i in priority_order(rep) {
        let r = &rep.results[i];
        let cls = serde_json::to_value(r.status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        o.push_str(&format!("<div class=\"ref {cls}\"><div class=\"tag\">#{} — {}</div><p>{}</p>", r.reference.id + 1, h(status_label(l, r.status)), h(&r.reference.raw)));
        let sl = signals_line(l, r);
        if !sl.is_empty() {
            o.push_str(&format!("<p><i>{}</i></p>", h(&sl)));
        }
        if let Some(d) = &r.suggested_doi {
            o.push_str(&format!("<p>{} <a href=\"https://doi.org/{}\">{}</a></p>", t(l, "Suggested DOI:", "Önerilen DOI:"), h(d), h(d)));
        }
        let bad: Vec<&FieldDiff> = r.diffs.iter().filter(|d| !d.matches).collect();
        if !bad.is_empty() {
            o.push_str(&format!("<table><tr><th>{}</th><th>{}</th><th>{}</th></tr>", t(l, "Field", "Alan"), t(l, "Document", "Belge"), t(l, "Official record", "Resmi kayıt")));
            for d in bad {
                o.push_str(&format!("<tr><td>{}</td><td class=\"diff\">{}</td><td class=\"diff\">{}</td></tr>", h(&d.field), h(d.document.as_deref().unwrap_or("—")), h(d.official.as_deref().unwrap_or("—"))));
            }
            o.push_str("</table>");
        }
        o.push_str("</div>");
    }
    if !rep.missing_in_references.is_empty() {
        o.push_str(&format!("<h2>{}</h2><ul>", t(l, "Cited in text but missing from the reference list", "Metinde geçen ancak kaynakçada bulunmayanlar")));
        for m in &rep.missing_in_references {
            o.push_str(&format!("<li><code>{}</code> — {} <i>{}</i></li>", h(&m.raw), h(&m.context), h(&missing_hint_text(l, &m.hint))));
        }
        o.push_str("</ul>");
    }
    if !rep.uncited.is_empty() {
        o.push_str(&format!("<h2>{}</h2><ul>", t(l, "In the reference list but never cited", "Kaynakçada olup hiç atıf yapılmayanlar")));
        for &i in &rep.uncited {
            o.push_str(&format!("<li>{}. {}</li>", i + 1, h(&rep.results[i].reference.raw)));
        }
        o.push_str("</ul>");
    }
    o.push_str(&format!("<p class=\"note\">{}</p></body></html>", h(disclaimer(l))));
    o
}

// ---------- BibTeX / RIS ----------

fn bib_escape(s: &str) -> String {
    s.replace('&', "\\&").replace('{', "").replace('}', "")
}

fn ascii_key(s: &str) -> String {
    crate::text::normalize(s).replace(' ', "")
}

fn bibtex_entry(key: String, kind: &str, authors: Vec<String>, title: Option<&String>, container: Option<&String>, year: Option<&String>, vol: Option<&String>, issue: Option<&String>, pages: Option<&String>, doi: Option<&String>) -> String {
    let mut o = format!("@{kind}{{{key},\n");
    if !authors.is_empty() {
        o.push_str(&format!("  author = {{{}}},\n", bib_escape(&authors.join(" and "))));
    }
    let mut add = |k: &str, v: Option<&String>| {
        if let Some(v) = v {
            o.push_str(&format!("  {k} = {{{}}},\n", bib_escape(v)));
        }
    };
    add("title", title);
    add(if kind == "article" { "journal" } else { "booktitle" }, container);
    add("year", year);
    add("volume", vol);
    add("number", issue);
    add("pages", pages.map(|p| p.replace('-', "--")).as_ref());
    add("doi", doi);
    if o.ends_with(",\n") {
        o.truncate(o.len() - 2);
        o.push('\n');
    }
    o.push_str("}\n");
    o
}

pub fn bibtex_official(m: &WorkMetadata) -> String {
    let authors: Vec<String> = m.authors.iter().map(|a| match &a.given { Some(g) if !g.is_empty() => format!("{}, {}", a.family, g), _ => a.family.clone() }).collect();
    let key = format!(
        "{}{}{}",
        m.authors.first().map(|a| ascii_key(&a.family)).unwrap_or_else(|| "anon".into()),
        m.year.clone().unwrap_or_default(),
        m.title.as_deref().and_then(|t| crate::text::tokens(t).into_iter().find(|w| w.len() > 3)).unwrap_or_default()
    );
    let kind = if m.work_type.as_deref().map(|t| t.contains("journal") || t == "article").unwrap_or(true) { "article" } else { "inproceedings" };
    bibtex_entry(key, kind, authors, m.title.as_ref(), m.container.as_ref(), m.year.as_ref(), m.volume.as_ref(), m.issue.as_ref(), m.pages.as_ref(), m.doi.as_ref())
}

pub fn bibtex_reference(r: &Reference) -> String {
    let key = r.key.clone().unwrap_or_else(|| {
        format!("{}{}", r.authors.first().map(|a| ascii_key(a)).unwrap_or_else(|| "anon".into()), r.year.clone().unwrap_or_default())
    });
    bibtex_entry(key, "article", r.authors.clone(), r.title.as_ref(), r.container.as_ref(), r.year.as_ref(), r.volume.as_ref(), r.issue.as_ref(), r.pages.as_ref(), r.doi.as_ref())
}

pub fn ris_official(m: &WorkMetadata) -> String {
    let mut o = String::from("TY  - JOUR\r\n");
    for a in &m.authors {
        match &a.given {
            Some(g) if !g.is_empty() => o.push_str(&format!("AU  - {}, {}\r\n", a.family, g)),
            _ => o.push_str(&format!("AU  - {}\r\n", a.family)),
        }
    }
    let mut add = |tag: &str, v: &Option<String>| {
        if let Some(v) = v {
            o.push_str(&format!("{tag}  - {v}\r\n"));
        }
    };
    add("TI", &m.title);
    add("JO", &m.container);
    add("PY", &m.year);
    add("VL", &m.volume);
    add("IS", &m.issue);
    if let Some(p) = &m.pages {
        let mut it = p.split(['-', '–']);
        let sp = it.next().map(|s| s.trim().to_string());
        let ep = it.next().map(|s| s.trim().to_string());
        add("SP", &sp);
        add("EP", &ep);
    }
    add("DO", &m.doi);
    o.push_str("ER  - \r\n");
    o
}

pub fn ris_reference(r: &Reference) -> String {
    let m = WorkMetadata {
        authors: r.authors.iter().map(|a| Author { family: a.clone(), given: None }).collect(),
        title: r.title.clone(),
        container: r.container.clone(),
        year: r.year.clone(),
        volume: r.volume.clone(),
        issue: r.issue.clone(),
        pages: r.pages.clone(),
        doi: r.doi.clone(),
        ..Default::default()
    };
    ris_official(&m)
}

/// Clean BibTeX for every reference with an official record (verified or not).
pub fn bibtex_all(rep: &AnalysisReport) -> String {
    rep.results.iter().filter_map(|r| r.official.as_ref()).filter(|m| m.title.is_some()).map(bibtex_official).collect::<Vec<_>>().join("\n")
}

pub fn ris_all(rep: &AnalysisReport) -> String {
    rep.results.iter().filter_map(|r| r.official.as_ref()).filter(|m| m.title.is_some()).map(ris_official).collect::<Vec<_>>().join("\r\n")
}
