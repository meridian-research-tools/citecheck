import { analyzeFile, analyzeFolder, analyzeText, basenameOf, onProgress, type AnalysisOutcome } from './api';
import { app } from './state.svelte';

/** Runs an analysis while wiring up progress events and error handling. */
export async function runAnalysis(
  start: () => Promise<AnalysisOutcome>,
  fileName: string | null,
): Promise<void> {
  app.busy = true;
  app.error = null;
  app.currentFileName = fileName;
  app.progress = { done: 0, total: 0 };
  const un = await onProgress((p) => (app.progress = p)).catch(() => null);
  try {
    const out = await start();
    app.report = out.report;
    app.batchFiles = out.batch_files ?? [];
    app.stats = { hits: out.cache_hits, net: out.network_requests };
    app.selected = null;
    app.filter = 'all';
  } catch (e) {
    app.error = String(e);
  } finally {
    un?.();
    app.busy = false;
  }
}

export const checkFile = (path: string) =>
  runAnalysis(() => analyzeFile(path, app.offline), basenameOf(path));
export const checkFolder = (path: string) =>
  runAnalysis(() => analyzeFolder(path, app.offline), basenameOf(path));
export const checkText = (text: string) =>
  runAnalysis(() => analyzeText(text, app.offline), null);
