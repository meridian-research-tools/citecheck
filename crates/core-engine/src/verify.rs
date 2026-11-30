//! Online metadata matching for one reference. Deterministic, rule based.
//! Includes smart online/print date reconciliation (`published-online` vs `published-print`).

use crate::model::*;
use crate::text::*;
use citecheck_parser::Reference;

pub const TITLE_OK: f64 = 0.85;
pub const TITLE_OTHER_WORK: f64 = 0.5;
pub const SEARCH_TITLE_MIN: f64 = 0.92;

pub struct Outcome {
    pub status: Status,
    pub signals: Vec<Signal>,
    pub diffs: Vec<FieldDiff>,
    pub official: Option<WorkMetadata>,
    pub suggested_doi: Option<String>,
}

fn sig(code: SignalCode, detail: Option<String>) -> Signal {
    Signal { code, detail }
}

fn official_author_keys(m: &WorkMetadata) -> Vec<String> {
    m.authors.iter().flat_map(|a| tokens(&a.family)).collect()
}

fn surname_matches(doc_surname: &str, official_keys: &[String]) -> bool {
    let k = surname_key(doc_surname);
    if k.is_empty() {
        return true;
    }
    official_keys.iter().any(|o| {
        o == &k || (k.chars().count() >= 7 && o.chars().count() >= 7 && levenshtein(o, &k) <= 1)
    })
}

fn author_list_string(names: &[String]) -> Option<String> {
    if names.is_empty() {
        None
    } else {
        Some(names.join("; "))
    }
}

#[derive(Debug, PartialEq, Eq)]
enum YearMatchKind {
    Exact,
    /// Matches one of `year_online` / `year_print` when both exist and differ,
    /// or differs by 1 year when an online/print dual date is recorded.
    EarlyView(String),
    Mismatch(String),
}

fn evaluate_year(doc_year: &str, m: &WorkMetadata) -> Option<YearMatchKind> {
    let dy = year_digits(doc_year)?;
    let oy = m.year.as_deref().and_then(year_digits);
    let yp = m.year_print.as_deref().and_then(year_digits);
    let yo = m.year_online.as_deref().and_then(year_digits);

    if oy.is_none() && yp.is_none() && yo.is_none() {
        return None;
    }

    let primary = oy.or(yp).or(yo)?;

    // Case 1: Both online and print years exist and differ (e.g. online 2022, print 2023)
    if let (Some(o), Some(p)) = (yo, yp) {
        if o != p {
            if dy == o || dy == p {
                if dy == primary {
                    return Some(YearMatchKind::Exact);
                }
                return Some(YearMatchKind::EarlyView(format!(
                    "online {o} / print {p}"
                )));
            }
            if dy.abs_diff(o) <= 1 || dy.abs_diff(p) <= 1 {
                return Some(YearMatchKind::EarlyView(format!(
                    "{dy} (online {o} / print {p})"
                )));
            }
            return Some(YearMatchKind::Mismatch(format!(
                "{dy} ≠ {p} (online {o})"
            )));
        }
    }

    // Case 2: Exact match with primary year
    if dy == primary {
        return Some(YearMatchKind::Exact);
    }

    // Case 3: Matches secondary print or online year
    if yp == Some(dy) || yo == Some(dy) {
        let label = format!(
            "online {} / print {}",
            yo.unwrap_or(primary),
            yp.unwrap_or(primary)
        );
        return Some(YearMatchKind::EarlyView(label));
    }

    // Case 4: Only online or print date is explicitly populated and differs by ±1 year
    if (yo.is_some() || yp.is_some()) && dy.abs_diff(primary) == 1 && (yo != yp) {
        return Some(YearMatchKind::EarlyView(format!("{dy} vs {primary}")));
    }

    Some(YearMatchKind::Mismatch(format!("{dy} ≠ {primary}")))
}

/// Compare the document's fields to an official record.
pub fn compare(r: &Reference, m: &WorkMetadata, doi_lookup: bool) -> (Vec<FieldDiff>, Vec<Signal>, usize) {
    let mut diffs = Vec::new();
    let mut signals = Vec::new();
    let mut comparable = 0usize;

    // Title
    let mut title_ok = true;
    if let (Some(dt), Some(ot)) = (&r.title, &m.title) {
        comparable += 1;
        let sim = title_similarity(dt, ot);
        title_ok = sim >= TITLE_OK;
        if !title_ok {
            if doi_lookup && sim < TITLE_OTHER_WORK {
                signals.push(sig(SignalCode::DoiOtherWork, Some(format!("{:.0}%", sim * 100.0))));
            } else {
                signals.push(sig(SignalCode::TitleMismatch, Some(format!("{:.0}%", sim * 100.0))));
            }
        }
    }
    diffs.push(FieldDiff {
        field: "title".into(),
        document: r.title.clone(),
        official: m.title.clone(),
        matches: title_ok,
        decisive: !title_ok,
    });

    // Authors
    let okeys = official_author_keys(m);
    let mut authors_ok = true;
    if !r.authors.is_empty() && !okeys.is_empty() {
        comparable += 1;
        let first_ok = surname_matches(&r.authors[0], &okeys);
        let bad: Vec<&String> = r.authors.iter().filter(|a| !surname_matches(a, &okeys)).collect();
        authors_ok = first_ok && bad.is_empty();
        if !authors_ok {
            let d = bad.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
            signals.push(sig(SignalCode::AuthorMismatch, Some(d)));
        }
    }
    let off_authors: Vec<String> = m
        .authors
        .iter()
        .map(|a| match &a.given {
            Some(g) if !g.is_empty() => format!("{}, {}", a.family, g),
            _ => a.family.clone(),
        })
        .collect();
    diffs.push(FieldDiff {
        field: "authors".into(),
        document: author_list_string(&r.authors),
        official: author_list_string(&off_authors),
        matches: authors_ok,
        decisive: !authors_ok,
    });

    // Year (with smart published-online / published-print awareness)
    let mut year_ok = true;
    let mut year_decisive = false;
    if let Some(dy) = &r.year {
        if let Some(ykind) = evaluate_year(dy, m) {
            comparable += 1;
            match ykind {
                YearMatchKind::Exact => {
                    year_ok = true;
                }
                YearMatchKind::EarlyView(detail) => {
                    year_ok = true;
                    year_decisive = false;
                    signals.push(sig(SignalCode::EarlyViewYearDiff, Some(detail)));
                }
                YearMatchKind::Mismatch(detail) => {
                    year_ok = false;
                    year_decisive = true;
                    signals.push(sig(SignalCode::YearMismatch, Some(detail)));
                }
            }
        }
    }
    let official_year_display = match (&m.year_online, &m.year_print) {
        (Some(o), Some(p)) if o != p => Some(format!("{p} (online {o})")),
        _ => m.year.clone().or_else(|| m.year_print.clone()).or_else(|| m.year_online.clone()),
    };
    diffs.push(FieldDiff {
        field: "year".into(),
        document: r.year.clone(),
        official: official_year_display,
        matches: year_ok,
        decisive: year_decisive,
    });

    // Informational fields
    let info = |field: &str, d: &Option<String>, o: &Option<String>, f: fn(&str, &str) -> bool| FieldDiff {
        field: field.into(),
        document: d.clone(),
        official: o.clone(),
        matches: match (d, o) {
            (Some(a), Some(b)) => f(a, b),
            _ => true,
        },
        decisive: false,
    };
    diffs.push(info("container", &r.container, &m.container, |a, b| {
        let (na, nb) = (normalize(a), normalize(b));
        na == nb || nb.contains(&na) || na.contains(&nb) || token_dice(&na, &nb) >= 0.5
    }));
    diffs.push(info("volume", &r.volume, &m.volume, |a, b| a.trim() == b.trim()));
    diffs.push(info("issue", &r.issue, &m.issue, |a, b| a.trim() == b.trim()));
    diffs.push(info("pages", &r.pages, &m.pages, |a, b| {
        let first = |s: &str| s.split(['-', '–', '—']).next().unwrap_or("").trim().to_string();
        first(a) == first(b)
    }));
    (diffs, signals, comparable)
}

fn author_match_for_search(r: &Reference, m: &WorkMetadata) -> bool {
    match r.authors.first() {
        None => true,
        Some(a) => surname_matches(a, &official_author_keys(m)),
    }
}

fn best_candidate<'a>(r: &Reference, cands: &'a [WorkMetadata]) -> Option<&'a WorkMetadata> {
    let title = r.title.as_deref()?;
    let mut best: Option<(&WorkMetadata, f64)> = None;
    for c in cands {
        let Some(ct) = c.title.as_deref() else { continue };
        let ts = title_similarity(title, ct);
        let min = if r.authors.is_empty() { 0.97 } else { SEARCH_TITLE_MIN };
        if ts < min || !author_match_for_search(r, c) {
            continue;
        }
        let ybonus = match (&r.year, &c.year) {
            (Some(a), Some(b)) if year_digits(a) == year_digits(b) => 0.05,
            _ => 0.0,
        };
        let score = ts + ybonus;
        if best.map(|(_, s)| score > s).unwrap_or(true) {
            best = Some((c, score));
        }
    }
    best.map(|(c, _)| c)
}

fn short_err(e: &ProviderError) -> String {
    e.to_string()
}

pub fn verify_reference(r: &Reference, provs: &[&dyn MetadataProvider], opts: &AnalysisOptions) -> Outcome {
    let mut out = Outcome { status: Status::Unverified, signals: vec![], diffs: vec![], official: None, suggested_doi: None };
    if provs.is_empty() {
        out.status = Status::Unchecked;
        return out;
    }
    let mut net_err: Option<String> = None;
    let mut found_by: Option<usize> = None;
    let mut doi_lookup = false;

    if let Some(doi) = &r.doi {
        doi_lookup = true;
        for (i, p) in provs.iter().enumerate() {
            match p.lookup_doi(doi) {
                Ok(Some(m)) => {
                    out.official = Some(m);
                    found_by = Some(i);
                    break;
                }
                Ok(None) => {}
                Err(e) => net_err = Some(short_err(&e)),
            }
        }
        if out.official.is_none() {
            if let Some(e) = net_err {
                out.signals.push(sig(SignalCode::NetworkError, Some(e)));
                out.status = Status::Unverified;
                return out;
            }
            out.signals.push(sig(SignalCode::DoiNotFound, Some(doi.clone())));
            out.status = Status::DoiNotFound;
            if let Some(t) = &r.title {
                let q = SearchQuery { title: t.clone(), first_author: r.authors.first().cloned(), year: r.year.clone() };
                for p in provs {
                    if let Ok(c) = p.search(&q) {
                        if let Some(b) = best_candidate(r, &c) {
                            if let Some(d) = &b.doi {
                                if d != doi {
                                    out.suggested_doi = Some(d.clone());
                                    out.signals.push(sig(SignalCode::DoiSuggested, Some(d.clone())));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            return out;
        }
    } else {
        if r.title.is_none() {
            out.signals.push(sig(SignalCode::InsufficientFields, None));
            out.status = Status::Unverified;
            return out;
        }
        let q = SearchQuery {
            title: r.title.clone().unwrap(),
            first_author: r.authors.first().cloned(),
            year: r.year.clone(),
        };
        for (i, p) in provs.iter().enumerate() {
            match p.search(&q) {
                Ok(c) => {
                    if let Some(b) = best_candidate(r, &c) {
                        out.official = Some(b.clone());
                        found_by = Some(i);
                        break;
                    }
                }
                Err(e) => net_err = Some(short_err(&e)),
            }
        }
        if out.official.is_none() {
            if let Some(e) = net_err {
                out.signals.push(sig(SignalCode::NetworkError, Some(e)));
            } else {
                out.signals.push(sig(SignalCode::NotInInternationalIndexes, None));
            }
            out.status = Status::Unverified;
            return out;
        }
        out.suggested_doi = out.official.as_ref().and_then(|m| m.doi.clone());
        if let Some(d) = &out.suggested_doi {
            out.signals.push(sig(SignalCode::DoiSuggested, Some(d.clone())));
        }
    }

    let mut official = out.official.take().unwrap();

    // Secondary retraction check
    if official.retraction.is_none() && opts.secondary_retraction_check {
        if let Some(d) = official.doi.clone() {
            for (i, p) in provs.iter().enumerate() {
                if Some(i) == found_by {
                    continue;
                }
                if let Ok(Some(m2)) = p.lookup_doi(&d) {
                    if m2.retraction.is_some() {
                        official.retraction = m2.retraction;
                        out.signals.push(sig(SignalCode::RetractionSecondary, Some(p.name().to_string())));
                    }
                    if m2.expression_of_concern {
                        official.expression_of_concern = true;
                    }
                }
            }
        }
    }

    let (diffs, mut sigs, comparable) = compare(r, &official, doi_lookup);
    out.diffs = diffs;
    let mismatch = sigs.iter().any(|s| {
        matches!(s.code, SignalCode::DoiOtherWork | SignalCode::TitleMismatch | SignalCode::AuthorMismatch | SignalCode::YearMismatch)
    });
    out.signals.append(&mut sigs);
    if doi_lookup && !mismatch {
        out.signals.push(sig(SignalCode::DoiResolves, official.doi.clone()));
    }
    if official.expression_of_concern {
        out.signals.push(sig(SignalCode::ExpressionOfConcern, None));
    }
    out.status = if official.retraction.is_some() {
        out.signals.push(sig(
            SignalCode::Retracted,
            official.retraction.as_ref().and_then(|x| x.notice_doi.clone()),
        ));
        Status::Retracted
    } else if mismatch {
        Status::MetadataMismatch
    } else if comparable == 0 {
        out.signals.push(sig(SignalCode::InsufficientFields, None));
        Status::Unverified
    } else {
        Status::Verified
    };
    out.official = Some(official);
    out
}
