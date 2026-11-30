use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Docx,
    Markdown,
    Bib,
    Ris,
    Text,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Reference {
    pub id: usize,
    pub raw: String,
    /// Numeric label ([1], 1.) if present or implied by list order.
    pub number: Option<u32>,
    /// BibTeX key if the source was a .bib file.
    pub key: Option<String>,
    pub doi: Option<String>,
    /// Author surnames in order.
    pub authors: Vec<String>,
    pub year: Option<String>,
    pub title: Option<String>,
    pub container: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CitationKind {
    Numeric,
    AuthorYear,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Citation {
    pub raw: String,
    pub kind: CitationKind,
    pub numbers: Vec<u32>,
    pub authors: Vec<String>,
    pub year: Option<String>,
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParsedDocument {
    pub source_kind: SourceKind,
    pub citations: Vec<Citation>,
    pub references: Vec<Reference>,
    pub warnings: Vec<String>,
}
