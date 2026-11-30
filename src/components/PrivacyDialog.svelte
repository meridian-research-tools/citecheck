<script lang="ts">
  import { app } from '../lib/state.svelte';

  let { onclose }: { onclose: () => void } = $props();
</script>

<div class="overlay" role="presentation" onclick={onclose} onkeydown={(e) => e.key === 'Escape' && onclose()}>
  <div
    class="dialog privacy-dialog"
    role="dialog"
    aria-modal="true"
    aria-label={app.t('privacy.title')}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
  >
    <h2>🔒 {app.t('privacy.title')}</h2>

    <section class="privacy-card stays">
      <h4>💻 {app.t('privacy.stays.title')}</h4>
      <p>{app.t('privacy.stays.body')}</p>
    </section>

    <section class="privacy-card leaves">
      <h4>🌐 {app.t('privacy.leaves.title')}</h4>
      <p>{app.t('privacy.leaves.body')}</p>
    </section>

    <section class="privacy-card disclaimer">
      <h4>⚖ {app.t('privacy.disclaimer.title')}</h4>
      <p>{app.t('footer.disclaimer')}</p>
      <p class="muted small">Meridian Suite • Copyright (C) 2026 Meridian Suite Contributors • GPL-3.0-or-later</p>
    </section>

    <div class="dialog-actions">
      <span class="spacer"></span>
      <button class="primary" onclick={onclose}>{app.t('settings.close')}</button>
    </div>
  </div>
</div>
