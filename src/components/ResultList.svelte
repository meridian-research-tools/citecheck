<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { filterResults, statusColor } from '../lib/filters';
  import { hintText, signalText } from '../lib/labels';
  import type { AnalysisReport } from '../lib/types';
  import StatusBadge from './StatusBadge.svelte';

  let { report }: { report: AnalysisReport } = $props();
  let rows = $derived(filterResults(report, app.filter));
  let showGaps = $derived(app.filter === 'all' || app.filter === 'intext');
</script>

<div class="list" role="listbox" aria-label="references">
  {#each rows as r (r.reference.id)}
    <button
      role="option"
      aria-selected={app.selected === r.reference.id}
      class="row {statusColor(r.status)}"
      class:sel={app.selected === r.reference.id}
      onclick={() => (app.selected = r.reference.id)}
    >
      <StatusBadge status={r.status} />
      <span class="num">#{r.reference.id + 1}</span>
      <span class="raw">{r.reference.raw}</span>
      {#if r.signals.length > 0 && r.status !== 'verified'}
        <span class="sig">{signalText(app.lang, r.signals[0])}</span>
      {/if}
    </button>
  {:else}
    <p class="muted empty">—</p>
  {/each}

  {#if showGaps && report.missing_in_references.length > 0}
    <h3>{app.t('missing.title')}</h3>
    <ul class="gaps">
      {#each report.missing_in_references as m}
        <li>
          <code>{m.raw}</code>
          <span class="muted">{m.context}</span>
          {#if m.hint}<em>{hintText(app.lang, m)}</em>{/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if showGaps && report.uncited.length > 0}
    <h3>{app.t('uncited.title')}</h3>
    <ul class="gaps">
      {#each report.uncited as i}
        <li>
          <button class="link" onclick={() => (app.selected = i)}>#{i + 1}</button>
          {report.results[i].reference.raw}
        </li>
      {/each}
    </ul>
  {/if}

  {#if showGaps && report.duplicates.length > 0}
    <h3>{app.t('dup.title')}</h3>
    <ul class="gaps">
      {#each report.duplicates as g}
        <li>
          {#each g as i}<button class="link" onclick={() => (app.selected = i)}>#{i + 1}</button>{' '}{/each}
        </li>
      {/each}
    </ul>
  {/if}
</div>
