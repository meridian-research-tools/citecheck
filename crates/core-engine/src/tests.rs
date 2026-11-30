use crate::*;
use citecheck_parser::parse_markdown;
use std::collections::HashMap;

#[derive(Default)]
struct Mock {
    name: &'static str,
    by_doi: HashMap<String, WorkMetadata>,
    searchable: Vec<WorkMetadata>,
    fail: bool,
}

impl MetadataProvider for Mock {
    fn name(&self) -> &str {
        self.name
    }
    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError> {
        if self.fail {
            return Err(ProviderError::Network("timeout".into()));
        }
        Ok(self.by_doi.get(doi).cloned())
    }
    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError> {
        if self.fail {
            return Err(ProviderError::Network("timeout".into()));
        }
        let _ = q;
        Ok(self.searchable.clone())
    }
}

fn work(doi: &str, title: &str, fam: &[&str], year: &str) -> WorkMetadata {
    WorkMetadata {
        source: "mock".into(),
        doi: Some(doi.into()),
        title: Some(title.into()),
        authors: fam.iter().map(|f| Author { family: f.to_string(), given: Some("X".into()) }).collect(),
        year: Some(year.into()),
        container: Some("Journal of Food Science".into()),
        ..Default::default()
    }
}

const DOC: &str = "\
Claims (Smith & Jones, 2020), (Kaya, 2021), (Lee, 2019), (Park, 2018), (Wu, 2017), (Cruz, 2016), (Yılmaz, 2015), (Novak, 2014).\n\n\
## References\n\n\
Smith, J., & Jones, B. (2020). Deep learning for food safety. Journal of Food Science, 85(3), 123-134. https://doi.org/10.1111/good\n\
Kaya, A. (2021). Rapid detection of adulteration in honey. Journal of Food Science, 3, 1-2. https://doi.org/10.1111/fake\n\
Lee, C. (2019). Milk protein folding dynamics. Journal of Food Science, 2, 3-4. https://doi.org/10.1111/other\n\
Park, D. (2018). Cheese ripening in caves. Journal of Food Science, 4, 5-6. https://doi.org/10.1111/year\n\
Wu, E. (2017). Fermentation of yoghurt cultures. Journal of Food Science, 7, 8-9. https://doi.org/10.1111/author\n\
Cruz, F. (2016). A study that was later retracted. Journal of Food Science, 7, 8-9. https://doi.org/10.1111/retracted\n\
Yılmaz, Ş. (2015). Köy peynirlerinde olgunlaşma. Gıda ve Yem Bilimi Dergisi, 7, 8-9.\n\
Novak, P. (2014). Sensor networks for dairies. Journal of Food Science, 7, 8-9.\n";

fn setup() -> (citecheck_parser::ParsedDocument, Mock, Mock) {
    let doc = parse_markdown(DOC);
    assert_eq!(doc.references.len(), 8, "{:#?}", doc.references.iter().map(|r| &r.raw).collect::<Vec<_>>());
    let mut crossref = Mock { name: "crossref", ..Default::default() };
    crossref.by_doi.insert("10.1111/good".into(), work("10.1111/good", "Deep learning for food safety", &["Smith", "Jones"], "2020"));
    crossref.by_doi.insert("10.1111/other".into(), work("10.1111/other", "Quantum chromodynamics of neutron stars", &["Hawking"], "2019"));
    crossref.by_doi.insert("10.1111/year".into(), work("10.1111/year", "Cheese ripening in caves", &["Park"], "2019"));
    crossref.by_doi.insert("10.1111/author".into(), work("10.1111/author", "Fermentation of yoghurt cultures", &["Zhang"], "2017"));
    let mut retracted = work("10.1111/retracted", "A study that was later retracted", &["Cruz"], "2016");
    retracted.retraction = Some(Retraction { kind: "retraction".into(), notice_doi: Some("10.1111/notice".into()), date: Some("2020-01-01".into()), source: Some("retraction-watch".into()) });
    crossref.by_doi.insert("10.1111/retracted".into(), retracted);
    crossref.searchable = vec![work("10.1111/novak", "Sensor networks for dairies", &["Novak"], "2014")];
    let openalex = Mock { name: "openalex", ..Default::default() };
    (doc, crossref, openalex)
}

fn run(doc: &citecheck_parser::ParsedDocument, provs: &[&dyn MetadataProvider], opts: AnalysisOptions) -> AnalysisReport {
    analyze(doc, provs, &opts, &mut |_, _| true)
}

#[test]
fn full_scenarios() {
    let (doc, cr, oa) = setup();
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    let st: Vec<Status> = rep.results.iter().map(|r| r.status).collect();
    assert_eq!(
        st,
        vec![
            Status::Verified,         // good DOI
            Status::DoiNotFound,      // fake DOI
            Status::MetadataMismatch, // DOI -> other work
            Status::MetadataMismatch, // year 2018 vs 2019
            Status::MetadataMismatch, // wrong author
            Status::Retracted,
            Status::Unverified, // Turkish local journal
            Status::Verified,   // no DOI, high-confidence search hit
        ]
    );
    assert!(rep.results[2].signals.iter().any(|s| s.code == SignalCode::DoiOtherWork));
    assert!(rep.results[3].signals.iter().any(|s| s.code == SignalCode::YearMismatch));
    assert!(rep.results[3].diffs.iter().any(|d| d.field == "year" && !d.matches && d.document.as_deref() == Some("2018")));
    assert!(rep.results[4].signals.iter().any(|s| s.code == SignalCode::AuthorMismatch));
    assert!(rep.results[6].signals.iter().any(|s| s.code == SignalCode::NotInInternationalIndexes));
    assert_eq!(rep.results[7].suggested_doi.as_deref(), Some("10.1111/novak"));
    assert_eq!(rep.summary.retracted, 1);
    assert_eq!(rep.summary.doi_not_found, 1);
    assert_eq!(rep.summary.verified, 2);
}

#[test]
fn priority_order_puts_retracted_first() {
    let (doc, cr, oa) = setup();
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    let order = priority_order(&rep);
    assert_eq!(rep.results[order[0]].status, Status::Retracted);
    assert_eq!(rep.results[*order.last().unwrap()].status, Status::Verified);
}

#[test]
fn secondary_retraction_flag() {
    let (doc, mut cr, mut oa) = setup();
    // crossref says fine, openalex says retracted
    let good = cr.by_doi.get("10.1111/good").unwrap().clone();
    let mut flagged = good.clone();
    flagged.source = "openalex".into();
    flagged.retraction = Some(Retraction { kind: "retraction".into(), notice_doi: None, date: None, source: Some("openalex".into()) });
    oa.by_doi.insert("10.1111/good".into(), flagged);
    cr.name = "crossref";
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    assert_eq!(rep.results[0].status, Status::Retracted);
    assert!(rep.results[0].signals.iter().any(|s| s.code == SignalCode::RetractionSecondary));
    // disabled option => Verified
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions { offline: false, secondary_retraction_check: false });
    assert_eq!(rep.results[0].status, Status::Verified);
}

#[test]
fn network_failure_is_not_a_finding() {
    let (doc, mut cr, mut oa) = setup();
    cr.fail = true;
    oa.fail = true;
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    for r in &rep.results {
        assert_eq!(r.status, Status::Unverified);
        assert!(r.signals.iter().any(|s| s.code == SignalCode::NetworkError));
        assert!(!r.signals.iter().any(|s| s.code == SignalCode::DoiNotFound));
    }
}

#[test]
fn doi_known_to_openalex_only_is_not_flagged() {
    let (doc, cr, mut oa) = setup();
    oa.by_doi.insert("10.1111/fake".into(), work("10.1111/fake", "Rapid detection of adulteration in honey", &["Kaya"], "2021"));
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    assert_eq!(rep.results[1].status, Status::Verified);
}

#[test]
fn offline_mode_runs_only_local_checks() {
    let (doc, cr, oa) = setup();
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions { offline: true, ..Default::default() });
    assert!(rep.results.iter().all(|r| r.status == Status::Unchecked));
    assert!(rep.providers_used.is_empty());
    assert_eq!(rep.summary.unchecked, 8);
    assert!(rep.uncited.is_empty());
    assert!(rep.missing_in_references.is_empty());
}

#[test]
fn cancel_stops_online_checks() {
    let (doc, cr, oa) = setup();
    let mut n = 0;
    let rep = analyze(&doc, &[&cr, &oa], &AnalysisOptions::default(), &mut |_, _| {
        n += 1;
        n < 2
    });
    assert!(rep.cancelled);
    assert_eq!(rep.results[0].status, Status::Verified);
    assert_eq!(rep.results[5].status, Status::Unchecked);
}

#[test]
fn uncited_and_missing_surface_in_report() {
    let md = "Text (Smith, 2020) and (Ghost, 2001).\n\n## References\n\nSmith, J. (2020). A title about things. Some Journal, 1, 1-2.\nLonely, A. (2010). Never cited at all. Some Journal, 1, 1-2.\n";
    let doc = parse_markdown(md);
    let rep = run(&doc, &[], AnalysisOptions::default());
    assert_eq!(rep.summary.missing_in_references, 1);
    assert_eq!(rep.uncited, vec![1]);
    assert!(rep.results[1].signals.iter().any(|s| s.code == SignalCode::Uncited));
}

#[test]
fn exports_contain_disclaimer_and_data() {
    use crate::export::*;
    let (doc, cr, oa) = setup();
    let rep = run(&doc, &[&cr, &oa], AnalysisOptions::default());
    let md = to_markdown(&rep, Lang::En);
    assert!(md.contains("not a substitute for a definitive judgment"));
    assert!(md.contains("Retracted"));
    let md_tr = to_markdown(&rep, Lang::Tr);
    assert!(md_tr.contains("kesin hüküm yerine geçmez"));
    assert!(md_tr.contains("Uluslararası dizinlerde bulunamadı — manuel kontrol önerilir"));
    let html = to_html(&rep, Lang::En);
    assert!(html.contains("not a substitute") && html.contains("</html>"));
    let csv = to_csv(&rep, Lang::En);
    assert!(csv.starts_with('\u{feff}') && csv.lines().count() >= 9);
    let bib = bibtex_all(&rep);
    assert!(bib.contains("@article{smith2020deep") && bib.contains("doi = {10.1111/good}"), "{bib}");
    let ris = ris_all(&rep);
    assert!(ris.contains("TY  - JOUR") && ris.contains("DO  - 10.1111/good"));
}

#[test]
fn smart_early_view_year_diff_is_verified_not_mismatch() {
    let md = "Text (Smith, 2022).\n\n## References\n\nSmith, J. (2022). Deep learning for food safety. Journal of Food Science, 85(3), 123-134. https://doi.org/10.1111/early\n";
    let doc = parse_markdown(md);
    let mut cr = Mock { name: "crossref", ..Default::default() };
    let mut w = work("10.1111/early", "Deep learning for food safety", &["Smith"], "2023");
    w.year_online = Some("2022".into());
    w.year_print = Some("2023".into());
    cr.by_doi.insert("10.1111/early".into(), w);
    let rep = run(&doc, &[&cr], AnalysisOptions::default());
    assert_eq!(rep.results[0].status, Status::Verified);
    assert!(rep.results[0]
        .signals
        .iter()
        .any(|s| s.code == SignalCode::EarlyViewYearDiff));
    assert!(!rep.results[0]
        .signals
        .iter()
        .any(|s| s.code == SignalCode::YearMismatch));
}

#[test]
fn batch_folder_scan_aggregates_files() {
    let dir = std::env::temp_dir().join(format!("citecheck_batch_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(
        dir.join("a.md"),
        "Body (Smith, 2020).\n\n## References\n\nSmith, J. (2020). Deep learning for food safety. Journal of Food Science, 85(3), 123-134.\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("b.md"),
        "Body (Kaya, 2021).\n\n## References\n\nKaya, A. (2021). Rapid detection of adulteration in honey. Journal of Food Science, 3, 1-2.\n",
    )
    .unwrap();
    let batch = analyze_folder(
        &dir,
        &[],
        &AnalysisOptions {
            offline: true,
            secondary_retraction_check: false,
        },
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(batch.files.len(), 2);
    assert_eq!(batch.combined.summary.total, 2);
    let _ = std::fs::remove_dir_all(&dir);
}
