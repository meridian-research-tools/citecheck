use crate::*;
use citecheck_core::*;
use std::collections::HashMap;
use std::sync::Mutex;

/// Fake HTTP: first matching substring wins. Records all requested URLs.
#[derive(Default)]
struct Fake {
    routes: Vec<(String, Vec<HttpResponse>)>,
    seen: Mutex<Vec<String>>,
    counters: Mutex<HashMap<String, usize>>,
}

fn resp(status: u16, body: &str) -> HttpResponse {
    HttpResponse { status, body: body.into(), retry_after: None }
}

impl Fake {
    fn route(mut self, needle: &str, responses: Vec<HttpResponse>) -> Self {
        self.routes.push((needle.into(), responses));
        self
    }
}

impl HttpGet for Fake {
    fn get(&self, url: &str) -> Result<HttpResponse, String> {
        self.seen.lock().unwrap().push(url.to_string());
        for (needle, rs) in &self.routes {
            if url.contains(needle.as_str()) {
                let mut c = self.counters.lock().unwrap();
                let n = c.entry(needle.clone()).or_insert(0);
                let r = rs[(*n).min(rs.len() - 1)].clone();
                *n += 1;
                return Ok(r);
            }
        }
        Ok(resp(404, "{}"))
    }
}

const CROSSREF_OK: &str = r#"{"status":"ok","message":{"DOI":"10.1111/ABC.1","title":["Deep <i>learning</i> for food safety"],
"author":[{"family":"Smith","given":"John"},{"family":"Jones","given":"Beth"}],
"issued":{"date-parts":[[2020,5,1]]},"container-title":["Journal of Food Science"],"volume":"85","issue":"3","page":"123-134","type":"journal-article","URL":"http://dx.doi.org/10.1111/abc.1"}}"#;

const CROSSREF_RETRACTED: &str = r#"{"status":"ok","message":{"DOI":"10.2222/r","title":["Bad study"],"author":[{"family":"Cruz","given":"F"}],
"issued":{"date-parts":[[2016]]},"updated-by":[{"type":"retraction","DOI":"10.2222/notice","label":"Retraction","source":"retraction-watch","updated":{"date-parts":[[2018,3,4]]}},
{"type":"expression_of_concern","DOI":"10.2222/eoc","source":"publisher"}]}}"#;

const OA_RETRACTED: &str = r#"{"id":"https://openalex.org/W1","doi":"https://doi.org/10.1111/abc.1","title":"Deep learning for food safety","publication_year":2020,
"authorships":[{"author":{"display_name":"John Smith"}},{"author":{"display_name":"Beth Jones"}}],
"primary_location":{"source":{"display_name":"Journal of Food Science"}},"biblio":{"volume":"85","issue":"3","first_page":"123","last_page":"134"},"type":"article","is_retracted":true}"#;

fn set(cr: Fake, oa: Fake, cache: Option<Arc<Cache>>) -> ProviderSet {
    build_with_http(
        &ProviderSettings {
            mailto: Some("me@uni.edu.tr".into()),
            openalex_api_key: Some("KEY123".into()),
            use_openalex: true,
            use_pubmed: false,
            use_datacite: false,
        },
        Arc::new(cr),
        Arc::new(oa),
        cache,
    )
}

#[test]
fn crossref_parses_record() {
    let cr = Fake::default().route("/works/10.1111/abc.1", vec![resp(200, CROSSREF_OK)]);
    let ps = set(cr, Fake::default(), None);
    let m = ps.providers[0].lookup_doi("10.1111/abc.1").unwrap().unwrap();
    assert_eq!(m.title.as_deref(), Some("Deep learning for food safety"));
    assert_eq!(m.authors[0].family, "Smith");
    assert_eq!(m.year.as_deref(), Some("2020"));
    assert_eq!(m.doi.as_deref(), Some("10.1111/abc.1"));
    assert!(m.retraction.is_none());
}

#[test]
fn crossref_404_is_none_and_polite_mailto_sent() {
    let fake = Arc::new(Fake::default());
    let cr = Crossref::new(fake.clone(), Some("me@uni.edu.tr".into()));
    assert!(cr.lookup_doi("10.9999/nope").unwrap().is_none());
    let url = fake.seen.lock().unwrap()[0].clone();
    assert!(url.starts_with("https://api.crossref.org/works/10.9999/nope"));
    assert!(url.contains("mailto=me%40uni.edu.tr"));
}

#[test]
fn crossref_retraction_watch_flag() {
    let fake = Arc::new(Fake::default().route("/works/10.2222/r", vec![resp(200, CROSSREF_RETRACTED)]));
    let m = Crossref::new(fake, None).lookup_doi("10.2222/r").unwrap().unwrap();
    let r = m.retraction.unwrap();
    assert_eq!(r.kind, "retraction");
    assert_eq!(r.notice_doi.as_deref(), Some("10.2222/notice"));
    assert_eq!(r.date.as_deref(), Some("2018-03-04"));
    assert_eq!(r.source.as_deref(), Some("retraction-watch"));
    assert!(m.expression_of_concern);
}

#[test]
fn crossref_search_results() {
    let body = format!(r#"{{"message":{{"items":[{}]}}}}"#, &CROSSREF_OK[CROSSREF_OK.find("\"message\":").unwrap() + 10..CROSSREF_OK.len() - 1]);
    let fake = Arc::new(Fake::default().route("query.bibliographic", vec![resp(200, &body)]));
    let items = Crossref::new(fake.clone(), None)
        .search(&SearchQuery { title: "Deep learning for food safety".into(), first_author: Some("Smith".into()), year: Some("2020".into()) })
        .unwrap();
    assert_eq!(items.len(), 1);
    let url = fake.seen.lock().unwrap()[0].clone();
    assert!(url.contains("query.author=Smith") && url.contains("Deep%20learning%20for%20food%20safety"));
}

#[test]
fn openalex_parses_and_flags_retraction_and_sends_key() {
    let fake = Arc::new(Fake::default().route("/works/doi:10.1111/abc.1", vec![resp(200, OA_RETRACTED)]));
    let oa = OpenAlex::new(fake.clone(), Some("KEY123".into()), None);
    let m = oa.lookup_doi("10.1111/abc.1").unwrap().unwrap();
    assert_eq!(m.authors[0].family, "Smith");
    assert_eq!(m.pages.as_deref(), Some("123-134"));
    assert_eq!(m.doi.as_deref(), Some("10.1111/abc.1"));
    assert!(m.retraction.is_some());
    assert!(fake.seen.lock().unwrap()[0].contains("api_key=KEY123"));
}

#[test]
fn throttle_retries_429_with_backoff_then_succeeds() {
    let fake = Arc::new(Fake::default().route("x", vec![resp(429, ""), resp(503, ""), resp(200, "ok")]));
    let t = ThrottledHttp::new(fake.clone(), Throttle::instant());
    let r = t.get("http://x/").unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(fake.seen.lock().unwrap().len(), 3);
}

#[test]
fn throttle_gives_up_and_provider_reports_rate_limit() {
    let fake = Arc::new(Fake::default().route("crossref", vec![resp(429, "")]));
    let t = Arc::new(ThrottledHttp::new(fake.clone(), Throttle::instant()));
    let cr = Crossref::new(t, None);
    assert!(matches!(cr.lookup_doi("10.1/x"), Err(ProviderError::RateLimited)));
    assert_eq!(fake.seen.lock().unwrap().len(), 4); // 1 + 3 retries
}

#[test]
fn throttle_spaces_requests() {
    let fake = Arc::new(Fake::default().route("x", vec![resp(200, "ok")]));
    let cfg = Throttle { min_interval: std::time::Duration::from_millis(60), ..Throttle::instant() };
    let t = ThrottledHttp::new(fake, cfg);
    let start = std::time::Instant::now();
    for _ in 0..3 {
        t.get("http://x/").unwrap();
    }
    assert!(start.elapsed() >= std::time::Duration::from_millis(110));
}

#[test]
fn cache_avoids_second_request_incl_negative_results() {
    let cache = Arc::new(Cache::open_in_memory().unwrap());
    let cr = Arc::new(Fake::default().route("/works/10.1111/abc.1", vec![resp(200, CROSSREF_OK)]));
    let oa = Arc::new(Fake::default());
    let ps = build_with_http(&ProviderSettings { use_openalex: true, ..Default::default() }, cr.clone(), oa.clone(), Some(cache.clone()));
    for _ in 0..3 {
        assert!(ps.providers[0].lookup_doi("10.1111/abc.1").unwrap().is_some());
        assert!(ps.providers[0].lookup_doi("10.9/missing").unwrap().is_none());
    }
    assert_eq!(cr.seen.lock().unwrap().len(), 2);
    assert_eq!(ps.network_requests(), 2);
    assert_eq!(ps.cache_hits(), 4);
    assert_eq!(cache.len(), 2);
}

#[test]
fn errors_are_not_cached() {
    let cache = Arc::new(Cache::open_in_memory().unwrap());
    let cr = Arc::new(Fake::default().route("/works/", vec![resp(500, ""), resp(200, CROSSREF_OK)]));
    let ps = build_with_http(&ProviderSettings { use_openalex: false, ..Default::default() }, cr.clone(), cr.clone(), Some(cache.clone()));
    assert!(ps.providers[0].lookup_doi("10.1111/abc.1").is_err());
    assert!(cache.is_empty());
    assert!(ps.providers[0].lookup_doi("10.1111/abc.1").unwrap().is_some());
}

#[test]
fn sqlite_cache_persists_on_disk() {
    let path = std::env::temp_dir().join(format!("citecheck_cache_{}.sqlite", std::process::id()));
    {
        let c = Cache::open(&path).unwrap();
        c.put("k", "v");
    }
    let c = Cache::open(&path).unwrap();
    assert_eq!(c.get_with_age("k").unwrap().0, "v");
    drop(c);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn end_to_end_with_engine_and_data_minimisation() {
    let md = "Claim (Smith & Jones, 2020).\n\n## References\n\nSmith, J., & Jones, B. (2020). Deep learning for food safety. Journal of Food Science, 85(3), 123-134. https://doi.org/10.1111/abc.1\n";
    let doc = citecheck_parser::parse_markdown(md);
    let cr = Arc::new(Fake::default().route("/works/10.1111/abc.1", vec![resp(200, CROSSREF_OK)]));
    let oa = Arc::new(Fake::default().route("/works/doi:10.1111/abc.1", vec![resp(200, OA_RETRACTED)]));
    let ps = build_with_http(&ProviderSettings { use_openalex: true, ..Default::default() }, cr.clone(), oa.clone(), None);
    let rep = analyze(&doc, &ps.as_refs(), &AnalysisOptions::default(), &mut |_, _| true);
    // Crossref says fine, OpenAlex flags retraction => Retracted via secondary check
    assert_eq!(rep.results[0].status, Status::Retracted);
    // Data minimisation: only DOI crosses the network; no title/journal/context text in URLs.
    for u in cr.seen.lock().unwrap().iter().chain(oa.seen.lock().unwrap().iter()) {
        assert!(u.starts_with("https://api.crossref.org/") || u.starts_with("https://api.openalex.org/"), "{u}");
        assert!(!u.contains("Journal") && !u.contains("Claim") && !u.contains("123"), "{u}");
    }
}

const PUBMED_ESEARCH_OK: &str = r#"{"esearchresult":{"count":"1","idlist":["32100001"]}}"#;
const PUBMED_ESUMMARY_OK: &str = r#"{"result":{"uids":["32100001"],"32100001":{"uid":"32100001","pubdate":"2021 Jun","epubdate":"2020 Dec 15","source":"J Dairy Sci","fulljournalname":"Journal of Dairy Science","title":"Rapid biosensor detection in milk.","authors":[{"name":"Kaya A"},{"name":"Demir C"}],"volume":"104","issue":"6","pages":"500-510","pubtype":["Journal Article"],"articleids":[{"idtype":"pubmed","value":"32100001"},{"idtype":"doi","value":"10.3168/jds.2020-99999"}]}}}"#;

const DATACITE_OK: &str = r#"{"data":{"id":"10.5281/zenodo.123456","attributes":{"doi":"10.5281/zenodo.123456","titles":[{"title":"Turkish Raw Milk Spectral Dataset"}],"creators":[{"familyName":"Öztürk","givenName":"Ğ."}],"publicationYear":2022,"publisher":"Zenodo","types":{"resourceTypeGeneral":"Dataset"},"url":"https://zenodo.org/record/123456","descriptions":[{"description":"THIS ABSTRACT MUST NEVER BE EXTRACTED"}]}}}"#;

#[test]
fn pubmed_parses_esummary_with_print_and_online_years() {
    let fake = Arc::new(
        Fake::default()
            .route("esearch.fcgi", vec![resp(200, PUBMED_ESEARCH_OK)])
            .route("esummary.fcgi", vec![resp(200, PUBMED_ESUMMARY_OK)]),
    );
    let pm = PubMed::new(fake);
    let m = pm.lookup_doi("10.3168/jds.2020-99999").unwrap().unwrap();
    assert_eq!(m.source, "pubmed");
    assert_eq!(m.title.as_deref(), Some("Rapid biosensor detection in milk"));
    assert_eq!(m.authors[0].family, "Kaya");
    assert_eq!(m.authors[0].given.as_deref(), Some("A"));
    assert_eq!(m.year_print.as_deref(), Some("2021"));
    assert_eq!(m.year_online.as_deref(), Some("2020"));
    assert_eq!(m.container.as_deref(), Some("Journal of Dairy Science"));
    assert_eq!(m.doi.as_deref(), Some("10.3168/jds.2020-99999"));
}

#[test]
fn datacite_parses_dataset_and_ignores_descriptions() {
    let fake = Arc::new(Fake::default().route("/dois/10.5281/zenodo.123456", vec![resp(200, DATACITE_OK)]));
    let dc = DataCite::new(fake);
    let m = dc.lookup_doi("10.5281/zenodo.123456").unwrap().unwrap();
    assert_eq!(m.source, "datacite");
    assert_eq!(m.title.as_deref(), Some("Turkish Raw Milk Spectral Dataset"));
    assert_eq!(m.authors[0].family, "Öztürk");
    assert_eq!(m.year.as_deref(), Some("2022"));
    assert_eq!(m.container.as_deref(), Some("Zenodo"));
    // Fallback chain test: Crossref 404 -> OpenAlex 404 -> PubMed 404 -> DataCite 200
    let cr = Arc::new(Fake::default());
    let oa = Arc::new(Fake::default());
    let pm = Arc::new(Fake::default().route("esearch.fcgi", vec![resp(200, r#"{"esearchresult":{"idlist":[]}}"#)]));
    let dc_http = Arc::new(Fake::default().route("/dois/10.5281/zenodo.123456", vec![resp(200, DATACITE_OK)]));
    let ps = build_all_with_http(
        &ProviderSettings {
            mailto: None,
            openalex_api_key: None,
            use_openalex: true,
            use_pubmed: true,
            use_datacite: true,
        },
        cr,
        oa,
        Some(pm),
        Some(dc_http),
        None,
    );
    let doc = citecheck_parser::parse_markdown(
        "Data (Öztürk, 2022).\n\n## References\n\nÖztürk, Ğ. (2022). Turkish Raw Milk Spectral Dataset. Zenodo. https://doi.org/10.5281/zenodo.123456\n",
    );
    let rep = analyze(&doc, &ps.as_refs(), &AnalysisOptions::default(), &mut |_, _| true);
    assert_eq!(rep.results[0].status, Status::Verified);
    assert_eq!(rep.results[0].official.as_ref().unwrap().source, "datacite");
}
