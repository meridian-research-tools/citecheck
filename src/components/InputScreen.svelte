<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { app } from '../lib/state.svelte';
  import { SUPPORTED, extOf, onFileDrop, pickFile, pickFolder, cancelAnalysis } from '../lib/api';
  import { checkFile, checkFolder, checkText } from '../lib/run';

  let tab = $state<'file' | 'paste'>('file');
  let hover = $state(false);
  let text = $state('');
  let unlisten: (() => void) | null = null;

  function handlePath(p: string) {
    if (app.busy) return;
    const ext = extOf(p);
    // If dropped item has no extension, backend `analyze_file` checks if it is a folder
    if (ext && !SUPPORTED.includes(ext)) {
      app.error = app.t('drop.unsupported');
      return;
    }
    checkFile(p);
  }

  async function choose() {
    const p = await pickFile();
    if (p) handlePath(p);
  }

  async function chooseFolder() {
    const p = await pickFolder();
    if (p) checkFolder(p);
  }

  onMount(async () => {
    try {
      unlisten = await onFileDrop(handlePath, (h) => (hover = h));
    } catch {
      /* not running in Tauri */
    }
  });
  onDestroy(() => unlisten?.());
</script>

<section class="input">
  <div class="tabs" role="tablist">
    <button role="tab" aria-selected={tab === 'file'} class:active={tab === 'file'} onclick={() => (tab = 'file')}>
      {app.t('drop.tab.file')}
    </button>
    <button role="tab" aria-selected={tab === 'paste'} class:active={tab === 'paste'} onclick={() => (tab = 'paste')}>
      {app.t('drop.tab.paste')}
    </button>
  </div>

  {#if app.busy}
    <div class="panel busy" aria-live="polite">
      <div class="spinner"></div>
      <p>{app.t('progress.checking')}</p>
      {#if app.progress.total > 0}
        <progress max={app.progress.total} value={app.progress.done}></progress>
        <p class="muted">{app.progress.done} / {app.progress.total}</p>
      {/if}
      <button class="ghost" onclick={() => cancelAnalysis()}>{app.t('progress.cancel')}</button>
    </div>
  {:else if tab === 'file'}
    <div class="panel drop" class:hover role="region" aria-label={app.t('drop.title')}>
      <div class="icon" aria-hidden="true">
        <img src="/logo.png" alt="" width="56" height="56" />
      </div>
      <h2>{app.t('drop.title')}</h2>
      <p class="muted">{app.t('drop.hint')}</p>
      <div class="drop-actions">
        <button class="primary" onclick={choose}>{app.t('drop.choose')}</button>
        <button class="ghost" onclick={chooseFolder}>📁 {app.t('drop.chooseFolder')}</button>
      </div>
    </div>
  {:else}
    <div class="panel paste">
      <textarea bind:value={text} placeholder={app.t('drop.paste.placeholder')} rows="12"></textarea>
      <button class="primary" disabled={text.trim().length < 10} onclick={() => checkText(text)}>
        {app.t('drop.paste.run')}
      </button>
    </div>
  {/if}

  <label class="offline">
    <input type="checkbox" bind:checked={app.offline} disabled={app.busy} />
    <span>
      <strong>{app.t('mode.offline')}</strong>
      <small>{app.t('mode.offline.hint')}</small>
    </span>
  </label>

  {#if app.error}
    <p class="error" role="alert">{app.t('error.generic', { d: app.error })}</p>
  {/if}
  <p class="privacy">🔒 {app.t('privacy.note')}</p>
</section>
