import type { Lang } from './i18n';
import type { MissingCitation, Signal, Status } from './types';
import { t } from './i18n';

export function statusLabel(lang: Lang, s: Status): string {
  return t(lang, `status.${s}`);
}

export function statusTooltip(lang: Lang, s: Status): string {
  return t(lang, `tooltip.${s}`);
}

export function signalText(lang: Lang, s: Signal): string {
  return t(lang, `signal.${s.code}`, { d: s.detail ?? '' });
}

export function hintText(lang: Lang, m: MissingCitation): string {
  if (!m.hint) return '';
  const [kind, a, b] = m.hint.split(':');
  if (kind === 'no_entry_number') return t(lang, 'hint.no_entry_number', { n: a, m: b });
  if (kind === 'year_differs') return t(lang, 'hint.year_differs', { a, b });
  return '';
}
