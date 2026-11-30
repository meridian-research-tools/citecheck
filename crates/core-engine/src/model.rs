use citecheck_parser::Reference;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Author {
    pub family: String,
    pub given: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Retraction {
    pub kind: String,
    pub notice_doi: Option<String>,
    pub date: Option<String>,
    /// e.g. "retraction-watch", "publisher", "openalex"
    pub source: Option<String>,
}

/// Official bibliographic metadata record returned by an index (Crossref / OpenAlex / PubMed / DataCite).
/// Never includes copyrighted full text or abstracts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct WorkMetadata {
    pub source: String,
    pub doi: Option<String>,
    pub title: Option<String>,
    pub authors: Vec<Author>,
    /// Primary display year (preferring print/issued, falling back to online).
    pub year: Option<String>,
    /// Print / issue publication year (`published-print`) if available.
    #[serde(default)]
    pub year_print: Option<String>,
    /// Online early-view publication year (`published-online`) if available.
    #[serde(default)]
    pub year_online: Option<String>,
    pub container: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub work_type: Option<String>,
    pub url: Option<String>,
    pub retraction: Option<Retraction>,
    pub expression_of_concern: bool,
}

#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub title: String,
    pub first_author: Option<String>,
    pub year: Option<String>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ProviderError {
    #[error("network error: {0}")]
    Network(String),
    #[error("rate limited")]
    RateLimited,
    #[error("HTTP status {0}")]
    Http(u16),
    #[error("could not parse response: {0}")]
    Parse(String),
}

/// Implemented by `crates/providers` (and by mocks in tests).
pub trait MetadataProvider: Send + Sync {
    fn name(&self) -> &str;
    /// `Ok(None)` means the index definitively does not know this DOI.
    fn lookup_doi(&self, doi: &str) -> Result<Option<WorkMetadata>, ProviderError>;
    fn search(&self, q: &SearchQuery) -> Result<Vec<WorkMetadata>, ProviderError>;
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Verified,
    DoiNotFound,
    MetadataMismatch,
    Retracted,
    Unverified,
    /// Offline mode: no online check performed.
    Unchecked,
}

impl Status {
    /// Lower = more urgent (used for default ordering).
    pub fn priority(self) -> u8 {
        match self {
            Status::Retracted => 0,
            Status::DoiNotFound => 1,
            Status::MetadataMismatch => 2,
            Status::Unverified => 3,
            Status::Unchecked => 4,
            Status::Verified => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SignalCode {
    DoiResolves,
    DoiNotFound,
    DoiOtherWork,
    YearMismatch,
    /// Low-priority informational signal: document year matches either online early-view or print year (±1 yr).
    EarlyViewYearDiff,
    AuthorMismatch,
    TitleMismatch,
    DoiSuggested,
    Retracted,
    RetractionSecondary,
    ExpressionOfConcern,
    NotInInternationalIndexes,
    NetworkError,
    InsufficientFields,
    Uncited,
    InTextYearMismatch,
    Duplicate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Signal {
    pub code: SignalCode,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldDiff {
    pub field: String,
    pub document: Option<String>,
    pub official: Option<String>,
    pub matches: bool,
    /// true when this field's difference drives the Metadata Mismatch status.
    pub decisive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceResult {
    pub reference: Reference,
    pub status: Status,
    pub signals: Vec<Signal>,
    pub diffs: Vec<FieldDiff>,
    pub official: Option<WorkMetadata>,
    pub suggested_doi: Option<String>,
    pub cited_contexts: Vec<String>,
    pub duplicate_group: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingCitation {
    pub raw: String,
    pub context: String,
    pub hint: Option<String>,
    pub related_reference: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Summary {
    pub total: usize,
    pub verified: usize,
    pub mismatch: usize,
    pub doi_not_found: usize,
    pub retracted: usize,
    pub unverified: usize,
    pub unchecked: usize,
    pub missing_in_references: usize,
    pub uncited: usize,
    pub duplicate_groups: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub offline: bool,
    pub cancelled: bool,
    pub results: Vec<ReferenceResult>,
    pub missing_in_references: Vec<MissingCitation>,
    pub uncited: Vec<usize>,
    pub duplicates: Vec<Vec<usize>>,
    pub summary: Summary,
    pub warnings: Vec<String>,
    pub providers_used: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchFileSummary {
    pub file_name: String,
    pub path: String,
    pub summary: Summary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchReport {
    pub folder_path: String,
    pub files: Vec<BatchFileSummary>,
    pub combined: AnalysisReport,
}

#[derive(Debug, Clone, Copy)]
pub struct AnalysisOptions {
    pub offline: bool,
    /// Ask the second provider about retractions even if the first found the DOI.
    pub secondary_retraction_check: bool,
}

impl Default for AnalysisOptions {
    fn default() -> Self {
        Self { offline: false, secondary_retraction_check: true }
    }
}
