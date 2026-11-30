//! CiteCheck core engine: deterministic, rule-based verification (no AI / LLM).

pub mod crosscheck;
pub mod csl;
pub mod export;
pub mod model;
pub mod text;
pub mod verify;

pub use csl::{format_all_csl, format_result_csl, format_work_csl, CslStyle};
pub use model::*;

use citecheck_parser::{parse_file, ParsedDocument};
use std::path::{Path, PathBuf};

/// Run the offline cross-check and (unless `opts.offline`) the online metadata matching.
/// `progress(done, total)` is called after each reference; return `false` to cancel.
pub fn analyze(
    doc: &ParsedDocument,
    providers: &[&dyn MetadataProvider],
    opts: &AnalysisOptions,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> AnalysisReport {
    let cc = crosscheck::cross_check(doc);
    let total = doc.references.len();
    let active: Vec<&dyn MetadataProvider> = if opts.offline { vec![] } else { providers.to_vec() };
    let mut results: Vec<ReferenceResult> = Vec::with_capacity(total);
    let mut cancelled = false;

    let mut dup_of: Vec<Option<usize>> = vec![None; total];
    for (gi, g) in cc.duplicates.iter().enumerate() {
        for &i in g {
            dup_of[i] = Some(gi);
        }
    }

    for (i, r) in doc.references.iter().enumerate() {
        let (status, mut signals, diffs, official, suggested) = if cancelled {
            (Status::Unchecked, vec![], vec![], None, None)
        } else {
            let o = verify::verify_reference(r, &active, opts);
            (o.status, o.signals, o.diffs, o.official, o.suggested_doi)
        };
        if cc.uncited.contains(&i) {
            signals.push(Signal { code: SignalCode::Uncited, detail: None });
        }
        for (ri, d) in &cc.year_conflicts {
            if *ri == i {
                signals.push(Signal { code: SignalCode::InTextYearMismatch, detail: Some(d.clone()) });
            }
        }
        if dup_of[i].is_some() {
            signals.push(Signal { code: SignalCode::Duplicate, detail: None });
        }
        let cited_contexts = cc.cited_by[i]
            .iter()
            .map(|&ci| doc.citations[ci].context.clone())
            .collect::<Vec<_>>();
        results.push(ReferenceResult {
            reference: r.clone(),
            status,
            signals,
            diffs,
            official,
            suggested_doi: suggested,
            cited_contexts,
            duplicate_group: dup_of[i],
        });
        if !cancelled && !progress(i + 1, total) {
            cancelled = true;
        }
    }

    let mut s = Summary { total, ..Default::default() };
    for r in &results {
        match r.status {
            Status::Verified => s.verified += 1,
            Status::MetadataMismatch => s.mismatch += 1,
            Status::DoiNotFound => s.doi_not_found += 1,
            Status::Retracted => s.retracted += 1,
            Status::Unverified => s.unverified += 1,
            Status::Unchecked => s.unchecked += 1,
        }
    }
    s.missing_in_references = cc.missing.len();
    s.uncited = cc.uncited.len();
    s.duplicate_groups = cc.duplicates.len();

    AnalysisReport {
        offline: opts.offline,
        cancelled,
        results,
        missing_in_references: cc.missing,
        uncited: cc.uncited,
        duplicates: cc.duplicates,
        summary: s,
        warnings: doc.warnings.clone(),
        providers_used: active.iter().map(|p| p.name().to_string()).collect(),
    }
}

/// Collect supported document files (`.docx`, `.md`, `.markdown`, `.bib`, `.ris`) inside a directory.
pub fn collect_supported_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return out };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_file() {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "docx" | "md" | "markdown" | "bib" | "ris") {
                out.push(p);
            }
        }
    }
    out
}

/// Scan all supported files in a folder sequentially, producing per-file summaries
/// and a single combined `AnalysisReport`. Read-only: never modifies any input file.
pub fn analyze_folder(
    folder: &Path,
    providers: &[&dyn MetadataProvider],
    opts: &AnalysisOptions,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<BatchReport, String> {
    let files = collect_supported_files(folder);
    if files.is_empty() {
        return Err("No supported (.docx, .md, .bib, .ris) files found in folder".into());
    }
    let docs: Vec<(PathBuf, ParsedDocument)> = files
        .into_iter()
        .filter_map(|p| parse_file(&p).ok().map(|d| (p, d)))
        .collect();
    let total_refs: usize = docs.iter().map(|(_, d)| d.references.len()).sum();
    let mut done_refs = 0usize;

    let mut file_summaries = Vec::with_capacity(docs.len());
    let mut combined_results = Vec::new();
    let mut combined_missing = Vec::new();
    let mut combined_uncited = Vec::new();
    let mut combined_duplicates = Vec::new();
    let mut combined_warnings = Vec::new();
    let mut combined_summary = Summary::default();
    let mut providers_used = Vec::new();
    let mut cancelled = false;

    for (path, doc) in docs {
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let rep = analyze(&doc, providers, opts, &mut |_, _| {
            done_refs += 1;
            progress(done_refs, total_refs.max(1))
        });
        if providers_used.is_empty() {
            providers_used = rep.providers_used.clone();
        }
        file_summaries.push(BatchFileSummary {
            file_name: fname.clone(),
            path: path.to_string_lossy().to_string(),
            summary: rep.summary.clone(),
        });

        let offset = combined_results.len();
        combined_summary.total += rep.summary.total;
        combined_summary.verified += rep.summary.verified;
        combined_summary.mismatch += rep.summary.mismatch;
        combined_summary.doi_not_found += rep.summary.doi_not_found;
        combined_summary.retracted += rep.summary.retracted;
        combined_summary.unverified += rep.summary.unverified;
        combined_summary.unchecked += rep.summary.unchecked;
        combined_summary.missing_in_references += rep.summary.missing_in_references;
        combined_summary.uncited += rep.summary.uncited;
        combined_summary.duplicate_groups += rep.summary.duplicate_groups;

        for mut r in rep.results {
            r.reference.id = combined_results.len();
            r.reference.raw = format!("[{}] {}", fname, r.reference.raw);
            combined_results.push(r);
        }
        for mut m in rep.missing_in_references {
            m.raw = format!("[{}] {}", fname, m.raw);
            m.related_reference = m.related_reference.map(|i| i + offset);
            combined_missing.push(m);
        }
        for u in rep.uncited {
            combined_uncited.push(u + offset);
        }
        for g in rep.duplicates {
            combined_duplicates.push(g.into_iter().map(|i| i + offset).collect());
        }
        for w in rep.warnings {
            if !combined_warnings.contains(&w) {
                combined_warnings.push(w);
            }
        }
        if rep.cancelled {
            cancelled = true;
            break;
        }
    }

    Ok(BatchReport {
        folder_path: folder.to_string_lossy().to_string(),
        files: file_summaries,
        combined: AnalysisReport {
            offline: opts.offline,
            cancelled,
            results: combined_results,
            missing_in_references: combined_missing,
            uncited: combined_uncited,
            duplicates: combined_duplicates,
            summary: combined_summary,
            warnings: combined_warnings,
            providers_used,
        },
    })
}

/// Indices of results ordered most-suspicious first (stable within a status).
pub fn priority_order(report: &AnalysisReport) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..report.results.len()).collect();
    idx.sort_by_key(|&i| {
        let r = &report.results[i];
        let extra = if r.signals.iter().any(|s| matches!(s.code, SignalCode::InTextYearMismatch)) { 0 } else { 1 };
        (r.status.priority(), extra, i)
    });
    idx
}

#[cfg(test)]
mod tests;
