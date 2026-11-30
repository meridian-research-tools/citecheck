<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { statusColor } from '../lib/filters';
  import { statusLabel, statusTooltip } from '../lib/labels';
  import type { Status } from '../lib/types';

  let { status }: { status: Status } = $props();
  let open = $state(false);
  let align = $state<'start' | 'end'>('start');
  let wrapEl: HTMLSpanElement | undefined = $state();

  function show() {
    if (wrapEl && typeof window !== 'undefined') {
      const rect = wrapEl.getBoundingClientRect();
      const vw = window.innerWidth || 800;
      align = rect.left + 290 > vw ? 'end' : 'start';
    }
    open = true;
  }

  function hide() {
    open = false;
  }
</script>

<span
  bind:this={wrapEl}
  class="status-wrap"
  role="group"
  onmouseenter={show}
  onmouseleave={hide}
  onfocusin={show}
  onfocusout={hide}
>
  <span class="badge {statusColor(status)}">
    <span>{statusLabel(app.lang, status)}</span>
    <span class="info-icon" aria-label={statusTooltip(app.lang, status)}>ⓘ</span>
  </span>
  {#if open}
    <span class="tooltip-bubble {align}" role="tooltip">
      {statusTooltip(app.lang, status)}
    </span>
  {/if}
</span>
