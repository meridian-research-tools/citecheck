<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { app, CSL_STYLES } from '../lib/state.svelte';
  import { exportText, exportToFile } from '../lib/api';
  import { filterCounts } from '../lib/filters';
  import type { CslStyle, ExportKind, Filter, AnalysisReport } from '../lib/types';
  import SummaryStrip from './SummaryStrip.svelte';
  import ResultList from './ResultList.svelte';
  import EvidencePanel from './EvidencePanel.svelte';

  let { report }: { report: AnalysisReport } = $props();
  const FILTERS: Filter[] = ['all', 'errors', 'retracted', 'unverified', 'verified', 'intext'];
  let counts = $derived(filterCounts(report));
  let selectedResult = $derived(app.selected === null ? null : (report.results[app.selected] ?? null));
  let cslLabel = $derived(CSL_STYLES.find((s) => s.id === app.cslStyle)?.label ?? 'APA 7');
  let menu = $state(false);
  let menuFlipLeft = $state(false);
  let menuWrapEl: HTMLDivElement | undefined = $state();

  function toggleMenu() {
    if (!menu && menuWrapEl && typeof window !== 'undefined') {
      const rect = menuWrapEl.getBoundingClientRect();
      menuFlipLeft = rect.right < 245;
    }
    menu = !menu;
  }

  function handleDocClick(e: MouseEvent) {
    if (menu && menuWrapEl && !menuWrapEl.contains(e.target as Node)) {
      menu = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (menu && e.key === 'Escape') {
      menu = false;
    }
  }

  onMount(() => {
    if (typeof window !== 'undefined') {
      window.addEventListener('click', handleDocClick);
      window.addEventListener('keydown', handleKeydown);
    }
  });

  onDestroy(() => {
    if (typeof window !== 'undefined') {
      window.removeEventListener('click', handleDocClick);
      window.removeEventListener('keydown', handleKeydown);
    }
  });

  async function doExport(kind: ExportKind) {
    menu = false;
    try {
      const p = await exportToFile(kind, app.lang);
      if (p) app.say(app.t('export.saved', { p }));
    } catch (e) {
      app.error = String(e);
    }
  }

  async function copyAllFormatted() {
    try {
      const txt = await exportText(app.cslStyle, app.lang);
      await navigator.clipboard.writeText(txt);
      app.say(app.t('action.copied'));
    } catch (e) {
      app.error = String(e);
    }
  }
</script>

<SummaryStrip summary={report.summary} offline={report.offline} />

{#if app.batchFiles.length > 0}
  <section class="batch-box">
    <h4>📁 {app.t('batch.title')} ({app.batchFiles.length})</h4>
    <table class="batch-table">
      <thead>
        <tr>
          <th>{app.t('batch.file')}</th>
          <th>{app.t('summary.total')}</th>
          <th>{app.t('summary.verified')}</th>
          <th>{app.t('summary.mismatch')}</th>
          <th>{app.t('summary.retracted')}</th>
          <th>{app.t('summary.unverified')}</th>
        </tr>
      </thead>
      <tbody>
        {#each app.batchFiles as bf}
          <tr>
            <td><code>{bf.file_name}</code></td>
            <td>{bf.summary.total}</td>
            <td>{bf.summary.verified}</td>
            <td>{bf.summary.mismatch + bf.summary.doi_not_found}</td>
            <td>{bf.summary.retracted}</td>
            <td>{bf.summary.unverified}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/if}

{#each report.warnings as w}
  <p class="warn">{app.t(`warn.${w}`)}</p>
{/each}
{#if report.cancelled}<p class="warn">{app.t('cancelled')}</p>{/if}

<div class="toolbar">
  <div class="filters" role="tablist">
    {#each FILTERS as f}
      <button role="tab" aria-selected={app.filter === f} class:active={app.filter === f} onclick={() => (app.filter = f)}>
        {app.t(`filter.${f}`)} <span class="count">{counts[f]}</span>
      </button>
    {/each}
  </div>
  <div class="tools">
    <select
      class="csl-select"
      aria-label={app.t('csl.style')}
      value={app.cslStyle}
      onchange={(e) => app.setCslStyle(e.currentTarget.value as CslStyle)}
    >
      {#each CSL_STYLES as st}
        <option value={st.id}>{st.label}</option>
      {/each}
    </select>
    <button class="ghost" onclick={copyAllFormatted}>
      {app.t('action.copyAllCsl', { s: cslLabel })}
    </button>
    <div class="menu-wrap" bind:this={menuWrapEl}>
      <button class="ghost" aria-haspopup="menu" aria-expanded={menu} onclick={toggleMenu}>
        {app.t('action.export')} ▾
      </button>
      {#if menu}
        <div class="menu" class:flip-left={menuFlipLeft} role="menu">
          {#each ['markdown', 'html', 'csv', 'json', 'csl', 'bibtex', 'ris'] as k}
            <button role="menuitem" onclick={() => doExport(k as ExportKind)}>{app.t(`export.${k}`)}</button>
          {/each}
        </div>
      {/if}
    </div>
    <button class="ghost" onclick={() => app.reset()}>{app.t('action.newCheck')}</button>
  </div>
</div>

<div class="split">
  <ResultList {report} />
  <div class="detail">
    {#if selectedResult}
      {#key selectedResult.reference.id}
        <EvidencePanel result={selectedResult} />
      {/key}
    {:else}
      <p class="muted center">{app.t('detail.select')}</p>
    {/if}
  </div>
</div>

{#if app.stats && !report.offline}
  <p class="muted small">{app.t('cache.stats', { h: app.stats.hits, n: app.stats.net })}</p>
{/if}
