import { describe, expect, it } from 'vitest';
import {
  SUPPORTED_LANGS,
  dictionaries,
  isRtl,
  resolveLocale,
  t,
  textDir,
} from './i18n';
import { diffStrings } from './diff';
import { filterCounts, filterResults, sortByPriority } from './filters';
import { buildGoogleScholarUrl, formatOfficialCitation } from './scholar';
import {
  CSL_STYLES,
  fontSizeCssPx,
  normalizeCslStyle,
  normalizeFontSize,
  normalizeTheme,
} from './state.svelte';
import { basenameOf } from './api';
import type { AnalysisReport, ReferenceResult, Status } from './types';

function res(id: number, status: Status, extra: Partial<ReferenceResult> = {}): ReferenceResult {
  return {
    reference: {
      id,
      raw: `ref ${id}`,
      number: null,
      key: null,
      doi: null,
      authors: [],
      year: null,
      title: null,
      container: null,
      volume: null,
      issue: null,
      pages: null,
    },
    status,
    signals: [],
    diffs: [],
    official: null,
    suggested_doi: null,
    cited_contexts: [],
    duplicate_group: null,
    ...extra,
  };
}

const report = (results: ReferenceResult[]): AnalysisReport => ({
  offline: false,
  cancelled: false,
  results,
  missing_in_references: [{ raw: '(Ghost, 2001)', context: '', hint: null, related_reference: null }],
  uncited: [],
  duplicates: [],
  summary: {
    total: results.length,
    verified: 0,
    mismatch: 0,
    doi_not_found: 0,
    retracted: 0,
    unverified: 0,
    unchecked: 0,
    missing_in_references: 1,
    uncited: 0,
    duplicate_groups: 0,
  },
  warnings: [],
  providers_used: [],
});

describe('11-language i18n, auto-locale & RTL', () => {
  it('defines all 11 required languages with identical key sets', () => {
    expect(SUPPORTED_LANGS).toEqual(['en', 'tr', 'fr', 'ru', 'pt', 'zh', 'ja', 'ko', 'fa', 'es', 'de']);
    const enKeys = Object.keys(dictionaries.en).sort();
    for (const lang of SUPPORTED_LANGS) {
      expect(Object.keys(dictionaries[lang]).sort(), `missing keys in ${lang}`).toEqual(enKeys);
    }
  });

  it('auto-detects supported OS locales and falls back to en for unsupported ones', () => {
    expect(resolveLocale('tr-TR')).toBe('tr');
    expect(resolveLocale('fr-FR')).toBe('fr');
    expect(resolveLocale('ru_RU.UTF-8')).toBe('ru');
    expect(resolveLocale('pt-BR')).toBe('pt');
    expect(resolveLocale('zh-Hans-CN')).toBe('zh');
    expect(resolveLocale('ja-JP')).toBe('ja');
    expect(resolveLocale('ko-KR')).toBe('ko');
    expect(resolveLocale('fa-IR')).toBe('fa');
    expect(resolveLocale('es-MX')).toBe('es');
    expect(resolveLocale('de-AT')).toBe('de');
    expect(resolveLocale('en-GB')).toBe('en');
    // Unsupported locales fall back to 'en'
    expect(resolveLocale('it-IT')).toBe('en');
    expect(resolveLocale('ar-SA')).toBe('en');
    expect(resolveLocale('nl-NL')).toBe('en');
    expect(resolveLocale('')).toBe('en');
    expect(resolveLocale(null)).toBe('en');
  });

  it('sets RTL only for Persian (fa) and LTR for the remaining 10 languages', () => {
    for (const lang of SUPPORTED_LANGS) {
      if (lang === 'fa') {
        expect(isRtl(lang)).toBe(true);
        expect(textDir(lang)).toBe('rtl');
      } else {
        expect(isRtl(lang)).toBe(false);
        expect(textDir(lang)).toBe('ltr');
      }
    }
  });

  it('contains the mandated Turkish Metadata Mismatch tooltip, unverified signal, and read-only warning', () => {
    expect(t('tr', 'tooltip.metadata_mismatch')).toBe(
      'Makale Crossref/OpenAlex veritabanında bulundu, ancak kaynakçadaki yıl, yazar veya başlık alanlarından en az biri resmi dizin kaydıyla birebir örtüşmüyor.',
    );
    expect(t('tr', 'signal.not_in_international_indexes')).toBe(
      'Uluslararası dizinlerde bulunamadı — manuel kontrol önerilir',
    );
    expect(t('tr', 'detail.readonly.notice')).toContain('manuel olarak');
    expect(t('tr', 'settings.mailto.hint')).toBe(
      'Bu e-posta yalnızca Crossref hız sınırını artırmak için doğrudan Crossref sunucusuna gönderilir; geliştirici tarafından toplanmaz.',
    );
    expect(t('tr', 'signal.early_view_year_diff', { d: '2022 / 2023' })).toBe(
      'Erken Görünüm Yıl Farkı: 2022 / 2023',
    );
    expect(t('en', 'signal.early_view_year_diff', { d: '2022 / 2023' })).toBe(
      'Early View Year Difference: 2022 / 2023',
    );
    expect(t('tr', 'privacy.title')).toBe('Gizlilik ve Veri Akışı');
    expect(t('tr', 'footer.disclaimer')).toContain('kesin hüküm yerine geçmez');
    expect(t('en', 'footer.disclaimer')).toContain('not a substitute for a definitive judgment');
  });
});

describe('CSL styles & theme/font size helpers', () => {
  it('supports all 5 required CSL styles and falls back to apa7', () => {
    expect(CSL_STYLES.map((s) => s.id)).toEqual(['apa7', 'ieee', 'vancouver', 'elsevier', 'springer']);
    expect(normalizeCslStyle('ieee')).toBe('ieee');
    expect(normalizeCslStyle('vancouver')).toBe('vancouver');
    expect(normalizeCslStyle('elsevier')).toBe('elsevier');
    expect(normalizeCslStyle('springer')).toBe('springer');
    expect(normalizeCslStyle('apa7')).toBe('apa7');
    expect(normalizeCslStyle('unknown')).toBe('apa7');
  });
});

describe('theme, font size & header filename helpers', () => {
  it('normalizes theme and font size states', () => {
    expect(normalizeTheme('dark')).toBe('dark');
    expect(normalizeTheme('light')).toBe('light');
    expect(normalizeTheme('unknown')).toBe('light');
    expect(normalizeFontSize('small')).toBe('small');
    expect(normalizeFontSize('normal')).toBe('normal');
    expect(normalizeFontSize('large')).toBe('large');
    expect(normalizeFontSize('huge')).toBe('normal');
    expect(fontSizeCssPx('small')).toBe('14px');
    expect(fontSizeCssPx('normal')).toBe('16px');
    expect(fontSizeCssPx('large')).toBe('18px');
  });

  it('extracts clean basename for header display on Windows and POSIX paths', () => {
    expect(basenameOf('C:\\Documents\\Papers\\manuscript_v5_FINAL.docx')).toBe('manuscript_v5_FINAL.docx');
    expect(basenameOf('/home/user/papers/review.md')).toBe('review.md');
  });
});

describe('Google Scholar URL builder & official citation formatter', () => {
  it('builds a Google Scholar query from title + first author surname + year', () => {
    const url = buildGoogleScholarUrl({
      title: 'Deep learning for food safety',
      authors: ['Smith', 'Jones'],
      year: '2020',
      raw: 'Smith, J., & Jones, B. (2020). Deep learning for food safety.',
    });
    expect(url).toBe(
      'https://scholar.google.com/scholar?q=Deep%20learning%20for%20food%20safety%20Smith%202020',
    );
  });

  it('falls back to raw reference text when structured fields are absent', () => {
    const url = buildGoogleScholarUrl({
      title: null,
      authors: [],
      year: null,
      raw: 'TS 1330 İçme Sütü Standardı',
    });
    expect(url).toContain('https://scholar.google.com/scholar?q=');
    expect(decodeURIComponent(url)).toContain('TS 1330 İçme Sütü Standardı');
  });

  it('formats an official record for top-bottom comparison', () => {
    const r = res(0, 'metadata_mismatch', {
      official: {
        source: 'crossref',
        doi: '10.1111/good',
        title: 'Deep learning for food safety',
        authors: [{ family: 'Smith', given: 'J.' }],
        year: '2021',
        container: 'Journal of Food Science',
        volume: '85',
        issue: '3',
        pages: '123-134',
        work_type: 'journal-article',
        url: null,
        retraction: null,
        expression_of_concern: false,
      },
    });
    const line = formatOfficialCitation(r);
    expect(line).toContain('Smith, J. (2021). Deep learning for food safety.');
    expect(line).toContain('https://doi.org/10.1111/good');
  });
});

describe('priority sorting and filters', () => {
  const rep = report([
    res(0, 'verified'),
    res(1, 'unverified'),
    res(2, 'metadata_mismatch'),
    res(3, 'retracted'),
    res(4, 'doi_not_found'),
    res(5, 'verified', { signals: [{ code: 'uncited', detail: null }] }),
  ]);
  it('puts suspicious records first', () => {
    expect(sortByPriority(rep.results).map((r) => r.reference.id)).toEqual([3, 4, 2, 1, 5, 0]);
  });
  it('filters', () => {
    expect(filterResults(rep, 'errors').map((r) => r.reference.id)).toEqual([4, 2]);
    expect(filterResults(rep, 'retracted').map((r) => r.reference.id)).toEqual([3]);
    expect(filterResults(rep, 'unverified').map((r) => r.reference.id)).toEqual([1]);
    expect(filterResults(rep, 'verified').map((r) => r.reference.id)).toEqual([5, 0]);
    expect(filterResults(rep, 'intext').map((r) => r.reference.id)).toEqual([5]);
  });
  it('counts include in-text gaps not tied to a row', () => {
    const c = filterCounts(rep);
    expect(c.all).toBe(6);
    expect(c.intext).toBe(2);
  });
});

describe('diffStrings', () => {
  it('highlights the differing year digit', () => {
    const d = diffStrings('2022', '2023');
    expect(d.left.filter((p) => p.changed).map((p) => p.text)).toEqual(['2']);
    expect(d.right.filter((p) => p.changed).map((p) => p.text)).toEqual(['3']);
  });
  it('is case-insensitive and handles Turkish characters', () => {
    const d = diffStrings('Çiğ Süt', 'çiğ süt');
    expect(d.left.every((p) => !p.changed)).toBe(true);
  });
  it('handles empty input', () => {
    expect(diffStrings('', 'abc').right).toEqual([{ text: 'abc', changed: true }]);
  });
});
