import type { Reference, ReferenceResult } from './types';

/**
 * Builds a Google Scholar search URL from a reference (title + first author surname + year),
 * falling back to the raw bibliography line when structured fields are unavailable.
 * Never scrapes Google Scholar — only opens in the user's external browser.
 */
export function buildGoogleScholarUrl(ref: Pick<Reference, 'title' | 'authors' | 'year' | 'raw'>): string {
  const parts: string[] = [];
  const title = ref.title?.trim();
  const firstAuthor = ref.authors?.[0]?.trim();
  const year = ref.year?.trim();

  if (title) {
    parts.push(title);
  }
  if (firstAuthor) {
    parts.push(firstAuthor);
  }
  if (year) {
    parts.push(year);
  }

  const query = parts.length > 0 ? parts.join(' ') : ref.raw.trim();
  return `https://scholar.google.com/scholar?q=${encodeURIComponent(query)}`;
}

/**
 * Formatting helper for displaying the official record as a single human-readable citation string
 * for top-bottom comparison against the user's raw bibliography line.
 */
export function formatOfficialCitation(result: ReferenceResult): string {
  const m = result.official;
  if (!m) return '';
  const authors = m.authors
    .map((a) => (a.given ? `${a.family}, ${a.given}` : a.family))
    .join('; ');
  const year = m.year ? `(${m.year}).` : '';
  const title = m.title ? `${m.title}.` : '';
  const container = m.container ?? '';
  const volIssue = [m.volume, m.issue ? `(${m.issue})` : ''].filter(Boolean).join('');
  const pages = m.pages ? `, ${m.pages}` : '';
  const doi = m.doi ? ` https://doi.org/${m.doi}` : '';
  return [authors, year, title, [container, volIssue].filter(Boolean).join(', ') + pages]
    .filter((s) => s && s.trim().length > 0)
    .join(' ')
    .trim() + doi;
}
