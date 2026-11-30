export type Status =
  | 'verified'
  | 'doi_not_found'
  | 'metadata_mismatch'
  | 'retracted'
  | 'unverified'
  | 'unchecked';

export type SignalCode =
  | 'doi_resolves'
  | 'doi_not_found'
  | 'doi_other_work'
  | 'year_mismatch'
  | 'early_view_year_diff'
  | 'author_mismatch'
  | 'title_mismatch'
  | 'doi_suggested'
  | 'retracted'
  | 'retraction_secondary'
  | 'expression_of_concern'
  | 'not_in_international_indexes'
  | 'network_error'
  | 'insufficient_fields'
  | 'uncited'
  | 'in_text_year_mismatch'
  | 'duplicate';

export type ThemeMode = 'light' | 'dark';
export type FontSizeMode = 'small' | 'normal' | 'large';
export type CslStyle = 'apa7' | 'ieee' | 'vancouver' | 'elsevier' | 'springer';

export interface Signal {
  code: SignalCode;
  detail: string | null;
}

export interface Reference {
  id: number;
  raw: string;
  number: number | null;
  key: string | null;
  doi: string | null;
  authors: string[];
  year: string | null;
  title: string | null;
  container: string | null;
  volume: string | null;
  issue: string | null;
  pages: string | null;
}

export interface Author {
  family: string;
  given: string | null;
}

export interface Retraction {
  kind: string;
  notice_doi: string | null;
  date: string | null;
  source: string | null;
}

export interface WorkMetadata {
  source: string;
  doi: string | null;
  title: string | null;
  authors: Author[];
  year: string | null;
  year_print?: string | null;
  year_online?: string | null;
  container: string | null;
  volume: string | null;
  issue: string | null;
  pages: string | null;
  work_type: string | null;
  url: string | null;
  retraction: Retraction | null;
  expression_of_concern: boolean;
}

export interface FieldDiff {
  field: string;
  document: string | null;
  official: string | null;
  matches: boolean;
  decisive: boolean;
}

export interface ReferenceResult {
  reference: Reference;
  status: Status;
  signals: Signal[];
  diffs: FieldDiff[];
  official: WorkMetadata | null;
  suggested_doi: string | null;
  cited_contexts: string[];
  duplicate_group: number | null;
}

export interface MissingCitation {
  raw: string;
  context: string;
  hint: string | null;
  related_reference: number | null;
}

export interface Summary {
  total: number;
  verified: number;
  mismatch: number;
  doi_not_found: number;
  retracted: number;
  unverified: number;
  unchecked: number;
  missing_in_references: number;
  uncited: number;
  duplicate_groups: number;
}

export interface BatchFileSummary {
  file_name: string;
  path: string;
  summary: Summary;
}

export interface AnalysisReport {
  offline: boolean;
  cancelled: boolean;
  results: ReferenceResult[];
  missing_in_references: MissingCitation[];
  uncited: number[];
  duplicates: number[][];
  summary: Summary;
  warnings: string[];
  providers_used: string[];
}

export interface Settings {
  mailto: string | null;
  openalex_api_key: string | null;
  use_openalex: boolean;
  use_pubmed: boolean;
  use_datacite: boolean;
  theme: ThemeMode;
  font_size: FontSizeMode;
  csl_style: CslStyle;
}

export interface ProgressEvent {
  done: number;
  total: number;
}

export type Filter = 'all' | 'errors' | 'retracted' | 'unverified' | 'verified' | 'intext';
export type ExportKind = 'markdown' | 'html' | 'csv' | 'json' | 'bibtex' | 'ris' | 'csl';
