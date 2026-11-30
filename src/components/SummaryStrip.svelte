<script lang="ts">
  import { app } from '../lib/state.svelte';
  import type { Summary } from '../lib/types';

  let { summary, offline }: { summary: Summary; offline: boolean } = $props();
  let cells = $derived([
    { key: 'summary.total', value: summary.total, tone: 'neutral' },
    ...(offline
      ? [{ key: 'summary.unchecked', value: summary.unchecked, tone: 'gray' }]
      : [
          { key: 'summary.verified', value: summary.verified, tone: 'green' },
          { key: 'summary.mismatch', value: summary.mismatch + summary.doi_not_found, tone: 'orange' },
          { key: 'summary.retracted', value: summary.retracted, tone: 'red' },
          { key: 'summary.unverified', value: summary.unverified, tone: 'gray' },
        ]),
    { key: 'summary.intext', value: summary.missing_in_references + summary.uncited, tone: 'blue' },
  ]);
</script>

<div class="strip" role="group">
  {#each cells as c (c.key)}
    <div class="cell {c.tone}" class:alert={c.tone === 'red' && c.value > 0}>
      <b>{c.value}</b>
      <span>{app.t(c.key)}</span>
    </div>
  {/each}
</div>
