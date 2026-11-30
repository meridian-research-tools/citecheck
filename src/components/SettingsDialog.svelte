<script lang="ts">
  import { onMount } from 'svelte';
  import { app, CSL_STYLES } from '../lib/state.svelte';
  import { clearCache, dataDir, saveSettings } from '../lib/api';
  import type { CslStyle, FontSizeMode, ThemeMode } from '../lib/types';

  let { onclose, onopenprivacy }: { onclose: () => void; onopenprivacy?: () => void } = $props();
  let mailto = $state(app.settings.mailto ?? '');
  let key = $state(app.settings.openalex_api_key ?? '');
  let useOa = $state(app.settings.use_openalex);
  let usePm = $state(app.settings.use_pubmed ?? true);
  let useDc = $state(app.settings.use_datacite ?? true);
  let theme = $state<ThemeMode>(app.theme);
  let fontSize = $state<FontSizeMode>(app.fontSize);
  let cslStyle = $state<CslStyle>(app.cslStyle);
  let dir = $state('');

  onMount(async () => {
    dir = await dataDir().catch(() => '');
  });

  function selectTheme(next: ThemeMode) {
    theme = next;
    app.setTheme(next);
  }

  async function save() {
    await app.setTheme(theme);
    await app.setFontSize(fontSize);
    await app.setCslStyle(cslStyle);
    app.settings = {
      mailto: mailto.trim() || null,
      openalex_api_key: key.trim() || null,
      use_openalex: useOa,
      use_pubmed: usePm,
      use_datacite: useDc,
      theme,
      font_size: fontSize,
      csl_style: cslStyle,
    };
    try {
      await saveSettings(app.settings);
      onclose();
    } catch (e) {
      app.error = String(e);
    }
  }

  async function clear() {
    await clearCache().catch(() => 0);
    app.say(app.t('settings.cacheCleared'));
  }
</script>

<div class="overlay" role="presentation" onclick={onclose} onkeydown={(e) => e.key === 'Escape' && onclose()}>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={app.t('settings.title')}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.stopPropagation()}
  >
    <h2>{app.t('settings.title')}</h2>

    <div class="field-row">
      <span>{app.t('settings.theme')}</span>
      <div class="seg" role="group" aria-label={app.t('settings.theme')}>
        <button
          type="button"
          class="seg-btn"
          class:active={theme === 'light'}
          aria-pressed={theme === 'light'}
          onclick={() => selectTheme('light')}
        >
          ☀ {app.t('settings.theme.light')}
        </button>
        <button
          type="button"
          class="seg-btn"
          class:active={theme === 'dark'}
          aria-pressed={theme === 'dark'}
          onclick={() => selectTheme('dark')}
        >
          🌙 {app.t('settings.theme.dark')}
        </button>
      </div>
    </div>

    <label>
      {app.t('settings.fontSize')}
      <select bind:value={fontSize} onchange={() => app.setFontSize(fontSize)}>
        <option value="small">{app.t('settings.fontSize.small')}</option>
        <option value="normal">{app.t('settings.fontSize.normal')}</option>
        <option value="large">{app.t('settings.fontSize.large')}</option>
      </select>
    </label>

    <label>
      {app.t('csl.style')}
      <select bind:value={cslStyle} onchange={() => app.setCslStyle(cslStyle)}>
        {#each CSL_STYLES as st}
          <option value={st.id}>{st.label}</option>
        {/each}
      </select>
    </label>

    <label>
      {app.t('settings.mailto')}
      <input type="email" bind:value={mailto} placeholder="name@university.edu" autocomplete="off" />
      <small>{app.t('settings.mailto.hint')}</small>
    </label>

    <label>
      {app.t('settings.openalex')}
      <input type="password" bind:value={key} autocomplete="off" />
    </label>

    <label class="inline">
      <input type="checkbox" bind:checked={useOa} />
      {app.t('settings.useOpenalex')}
    </label>

    <label class="inline">
      <input type="checkbox" bind:checked={usePm} />
      {app.t('settings.usePubmed')}
    </label>

    <label class="inline">
      <input type="checkbox" bind:checked={useDc} />
      {app.t('settings.useDatacite')}
    </label>

    {#if dir}<p class="muted small">{app.t('settings.dataDir')}: <code>{dir}</code></p>{/if}

    <div class="dialog-actions">
      <button class="ghost" onclick={clear}>{app.t('settings.clearCache')}</button>
      {#if onopenprivacy}
        <button class="ghost" onclick={onopenprivacy}>🔒 {app.t('privacy.button')}</button>
      {/if}
      <span class="spacer"></span>
      <button class="ghost" onclick={onclose}>{app.t('settings.close')}</button>
      <button class="primary" onclick={save}>{app.t('settings.save')}</button>
    </div>
  </div>
</div>
