import { getOsLocale, getSettings, saveSettings } from './api';
import { resolveLocale, textDir, type Lang } from './i18n';
import { t as translate } from './i18n';
import type {
  AnalysisReport,
  BatchFileSummary,
  CslStyle,
  Filter,
  FontSizeMode,
  Settings,
  ThemeMode,
} from './types';

export const THEME_STORAGE_KEY = 'citecheck.theme';
export const FONT_SIZE_STORAGE_KEY = 'citecheck.fontSize';
export const CSL_STORAGE_KEY = 'citecheck.cslStyle';
export const CSL_STYLES: { id: CslStyle; label: string }[] = [
  { id: 'apa7', label: 'APA 7' },
  { id: 'ieee', label: 'IEEE' },
  { id: 'vancouver', label: 'Vancouver' },
  { id: 'elsevier', label: 'Elsevier' },
  { id: 'springer', label: 'Springer' },
];

export function normalizeTheme(v: string | null | undefined): ThemeMode {
  return v === 'dark' ? 'dark' : 'light';
}

export function normalizeFontSize(v: string | null | undefined): FontSizeMode {
  return v === 'small' || v === 'large' ? v : 'normal';
}

export function normalizeCslStyle(v: string | null | undefined): CslStyle {
  if (v === 'ieee' || v === 'vancouver' || v === 'elsevier' || v === 'springer') return v;
  return 'apa7';
}

export function fontSizeCssPx(mode: FontSizeMode): string {
  switch (mode) {
    case 'small':
      return '14px';
    case 'large':
      return '18px';
    default:
      return '16px';
  }
}

function readLocalPref(key: string): string | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage.getItem(key) : null;
  } catch {
    return null;
  }
}

function writeLocalPref(key: string, val: string) {
  try {
    if (typeof localStorage !== 'undefined') localStorage.setItem(key, val);
  } catch {
    /* ignore */
  }
}

export function applyDocumentAppearance(lang: Lang, theme: ThemeMode, fontSize: FontSizeMode) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.lang = lang;
  root.dir = textDir(lang);
  root.dataset.theme = theme;
  root.dataset.fontSize = fontSize;
  root.style.fontSize = fontSizeCssPx(fontSize);
}

class AppState {
  lang = $state<Lang>(
    resolveLocale(typeof navigator !== 'undefined' ? navigator.language : 'en'),
  );
  theme = $state<ThemeMode>(normalizeTheme(readLocalPref(THEME_STORAGE_KEY)));
  fontSize = $state<FontSizeMode>(normalizeFontSize(readLocalPref(FONT_SIZE_STORAGE_KEY)));
  cslStyle = $state<CslStyle>(normalizeCslStyle(readLocalPref(CSL_STORAGE_KEY)));
  settings = $state<Settings>({
    mailto: null,
    openalex_api_key: null,
    use_openalex: true,
    use_pubmed: true,
    use_datacite: true,
    theme: 'light',
    font_size: 'normal',
    csl_style: 'apa7',
  });
  currentFileName = $state<string | null>(null);
  report = $state<AnalysisReport | null>(null);
  batchFiles = $state<BatchFileSummary[]>([]);
  filter = $state<Filter>('all');
  selected = $state<number | null>(null);
  busy = $state(false);
  progress = $state({ done: 0, total: 0 });
  offline = $state(false);
  error = $state<string | null>(null);
  stats = $state<{ hits: number; net: number } | null>(null);
  toast = $state<string | null>(null);

  t = (key: string, vars: Record<string, string | number> = {}) => translate(this.lang, key, vars);

  async load() {
    let browserLang = typeof navigator !== 'undefined' ? navigator.language : 'en';
    try {
      const osTag = await getOsLocale();
      if (osTag) browserLang = osTag;
    } catch {
      /* fallback to navigator.language */
    }
    this.lang = resolveLocale(browserLang);

    try {
      const s = await getSettings();
      const savedTheme = readLocalPref(THEME_STORAGE_KEY);
      const savedFont = readLocalPref(FONT_SIZE_STORAGE_KEY);
      const savedCsl = readLocalPref(CSL_STORAGE_KEY);
      this.theme = normalizeTheme(savedTheme ?? s.theme);
      this.fontSize = normalizeFontSize(savedFont ?? s.font_size);
      this.cslStyle = normalizeCslStyle(savedCsl ?? s.csl_style);
      this.settings = {
        ...s,
        use_pubmed: s.use_pubmed ?? true,
        use_datacite: s.use_datacite ?? true,
        theme: this.theme,
        font_size: this.fontSize,
        csl_style: this.cslStyle,
      };
    } catch {
      /* running outside Tauri */
    }
    applyDocumentAppearance(this.lang, this.theme, this.fontSize);
  }

  async setTheme(theme: ThemeMode) {
    this.theme = normalizeTheme(theme);
    this.settings = { ...this.settings, theme: this.theme };
    writeLocalPref(THEME_STORAGE_KEY, this.theme);
    applyDocumentAppearance(this.lang, this.theme, this.fontSize);
    try {
      await saveSettings(this.settings);
    } catch {
      /* ignore */
    }
  }

  async setFontSize(size: FontSizeMode) {
    this.fontSize = normalizeFontSize(size);
    this.settings = { ...this.settings, font_size: this.fontSize };
    writeLocalPref(FONT_SIZE_STORAGE_KEY, this.fontSize);
    applyDocumentAppearance(this.lang, this.theme, this.fontSize);
    try {
      await saveSettings(this.settings);
    } catch {
      /* ignore */
    }
  }

  async setCslStyle(style: CslStyle) {
    this.cslStyle = normalizeCslStyle(style);
    this.settings = { ...this.settings, csl_style: this.cslStyle };
    writeLocalPref(CSL_STORAGE_KEY, this.cslStyle);
    try {
      await saveSettings(this.settings);
    } catch {
      /* ignore */
    }
  }

  say(msg: string) {
    this.toast = msg;
    setTimeout(() => {
      if (this.toast === msg) this.toast = null;
    }, 2600);
  }

  reset() {
    this.report = null;
    this.batchFiles = [];
    this.currentFileName = null;
    this.selected = null;
    this.filter = 'all';
    this.error = null;
    this.stats = null;
  }
}

export const app = new AppState();
