import type { AnalysisReport, Filter, ReferenceResult, Status } from './types';

const STATUS_PRIORITY: Record<Status, number> = {
  retracted: 0,
  doi_not_found: 1,
  metadata_mismatch: 2,
  unverified: 3,
  unchecked: 4,
  verified: 5,
};

export function hasInTextIssue(r: ReferenceResult): boolean {
  return r.signals.some((s) => s.code === 'uncited' || s.code === 'in_text_year_mismatch');
}

/** Most suspicious first; stable within equal priority. */
export function sortByPriority(results: ReferenceResult[]): ReferenceResult[] {
  return results
    .map((r, i) => ({ r, i }))
    .sort((a, b) => {
      const pa = STATUS_PRIORITY[a.r.status] * 2 + (hasInTextIssue(a.r) ? 0 : 1);
      const pb = STATUS_PRIORITY[b.r.status] * 2 + (hasInTextIssue(b.r) ? 0 : 1);
      return pa - pb || a.i - b.i;
    })
    .map((x) => x.r);
}

export function matchesFilter(r: ReferenceResult, f: Filter): boolean {
  switch (f) {
    case 'all':
      return true;
    case 'errors':
      return r.status === 'doi_not_found' || r.status === 'metadata_mismatch';
    case 'retracted':
      return r.status === 'retracted';
    case 'unverified':
      return r.status === 'unverified';
    case 'verified':
      return r.status === 'verified';
    case 'intext':
      return hasInTextIssue(r);
  }
}

export function filterResults(report: AnalysisReport, f: Filter): ReferenceResult[] {
  return sortByPriority(report.results).filter((r) => matchesFilter(r, f));
}

export function filterCounts(report: AnalysisReport): Record<Filter, number> {
  const out = { all: 0, errors: 0, retracted: 0, unverified: 0, verified: 0, intext: 0 } as Record<Filter, number>;
  for (const f of Object.keys(out) as Filter[]) {
    out[f] = report.results.filter((r) => matchesFilter(r, f)).length;
  }
  // text citations missing from the reference list are not tied to a result row
  out.intext += report.missing_in_references.filter((m) => m.related_reference === null).length;
  return out;
}

export function statusColor(s: Status): 'green' | 'orange' | 'red' | 'gray' {
  switch (s) {
    case 'verified':
      return 'green';
    case 'metadata_mismatch':
    case 'doi_not_found':
      return 'orange';
    case 'retracted':
      return 'red';
    default:
      return 'gray';
  }
}
