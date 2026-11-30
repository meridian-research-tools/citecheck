//! Integration test verifying that the real sample files in `samples/` parse and cross-check cleanly.

use citecheck_core::{analyze, AnalysisOptions, Status};
use citecheck_parser::parse_file;
use std::path::PathBuf;

fn samples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples")
}

#[test]
fn sample_files_parse_and_crosscheck_offline() {
    let dir = samples_dir();
    for (file, expected_refs, expected_missing, expected_uncited) in [
        ("ornek_makale.md", 6usize, 2usize, 2usize),
        ("ornek_makale.docx", 3usize, 1usize, 1usize),
        ("ornek_kaynakca.bib", 2usize, 0usize, 0usize),
        ("ornek_kaynakca.ris", 2usize, 0usize, 0usize),
    ] {
        let path = dir.join(file);
        assert!(path.exists(), "missing sample file: {}", path.display());
        let before = std::fs::read(&path).unwrap();
        let doc = parse_file(&path).unwrap();
        assert_eq!(doc.references.len(), expected_refs, "file={file}");
        let rep = analyze(
            &doc,
            &[],
            &AnalysisOptions {
                offline: true,
                secondary_retraction_check: false,
            },
            &mut |_, _| true,
        );
        assert_eq!(rep.summary.total, expected_refs, "file={file}");
        assert_eq!(rep.summary.missing_in_references, expected_missing, "file={file}");
        assert_eq!(rep.summary.uncited, expected_uncited, "file={file}");
        assert!(rep.results.iter().all(|r| r.status == Status::Unchecked));
        // Read-only invariant: original sample file bytes untouched
        assert_eq!(before, std::fs::read(&path).unwrap(), "file modified: {file}");
    }
}
