import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open, save } from '@tauri-apps/plugin-dialog';
import type {
  AnalysisReport,
  BatchFileSummary,
  CslStyle,
  ExportKind,
  ProgressEvent,
  Settings,
} from './types';

export interface AnalysisOutcome {
  report: AnalysisReport;
  batch_files: BatchFileSummary[];
  cache_hits: number;
  network_requests: number;
}

export const SUPPORTED = ['docx', 'md', 'markdown', 'bib', 'ris', 'txt'];

export function extOf(path: string): string {
  const base = basenameOf(path);
  const i = base.lastIndexOf('.');
  return i < 0 ? '' : base.slice(i + 1).toLowerCase();
}

export function basenameOf(path: string): string {
  const trimmed = path.trim().replace(/[\\/]+$/, '');
  const parts = trimmed.split(/[\\/]/);
  return parts[parts.length - 1] || trimmed;
}

export const analyzeFile = (path: string, offline: boolean) =>
  invoke<AnalysisOutcome>('analyze_file', { path, offline });
export const analyzeFolder = (path: string, offline: boolean) =>
  invoke<AnalysisOutcome>('analyze_folder_cmd', { path, offline });
export const analyzeText = (text: string, offline: boolean) =>
  invoke<AnalysisOutcome>('analyze_text', { text, offline });
export const cancelAnalysis = () => invoke<void>('cancel_analysis');
export const getSettings = () => invoke<Settings>('get_settings');
export const saveSettings = (settings: Settings) => invoke<void>('save_settings', { settings });
export const getOsLocale = () => invoke<string>('get_os_locale');
export const clearCache = () => invoke<number>('clear_cache');
export const dataDir = () => invoke<string>('data_dir');
export const exportText = (kind: ExportKind | CslStyle, lang: string) =>
  invoke<string>('export_text', { kind, lang });
export const recordText = (id: number, kind: 'bibtex' | 'ris' | 'csl' | CslStyle) =>
  invoke<string>('record_text', { id, kind });
export const writeTextFile = (path: string, content: string) =>
  invoke<void>('write_text_file', { path, content });

export function onProgress(cb: (p: ProgressEvent) => void): Promise<UnlistenFn> {
  return listen<ProgressEvent>('progress', (e) => cb(e.payload));
}

export function onFileDrop(cb: (path: string) => void, setHover: (h: boolean) => void): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === 'enter' || p.type === 'over') setHover(true);
    else if (p.type === 'leave') setHover(false);
    else if (p.type === 'drop') {
      setHover(false);
      if (p.paths.length > 0) cb(p.paths[0]);
    }
  });
}

export async function pickFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: 'Documents', extensions: ['docx', 'md', 'markdown', 'bib', 'ris', 'txt'] }],
  });
  return typeof r === 'string' ? r : null;
}

export async function pickFolder(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: true,
  });
  return typeof r === 'string' ? r : null;
}

const EXT: Record<ExportKind, string> = {
  markdown: 'md',
  html: 'html',
  csv: 'csv',
  json: 'json',
  bibtex: 'bib',
  ris: 'ris',
  csl: 'txt',
};

export async function exportToFile(kind: ExportKind, lang: string): Promise<string | null> {
  const path = await save({
    defaultPath: `citecheck-${kind === 'bibtex' || kind === 'ris' || kind === 'csl' ? 'verified' : 'report'}.${EXT[kind]}`,
    filters: [{ name: kind, extensions: [EXT[kind]] }],
  });
  if (!path) return null;
  const content = await exportText(kind, lang);
  await writeTextFile(path, content);
  return path;
}
