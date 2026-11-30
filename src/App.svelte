<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from './lib/state.svelte';
  import type { FontSizeMode } from './lib/types';
  import InputScreen from './components/InputScreen.svelte';
  import ResultsScreen from './components/ResultsScreen.svelte';
  import SettingsDialog from './components/SettingsDialog.svelte';
  import PrivacyDialog from './components/PrivacyDialog.svelte';

  let settingsOpen = $state(false);
  let privacyOpen = $state(false);
  onMount(() => app.load());
</script>

<header class="top">
  <div class="brand-wrap">
    <h1 class="brand-title" title={app.currentFileName ? `CiteCheck — ${app.currentFileName}` : 'CiteCheck'}>
      <img class="brand-logo" src="/logo.png" alt="" width="28" height="28" />
      <span class="brand-name">CiteCheck</span>
      {#if app.currentFileName}
        <span class="brand-sep" aria-hidden="true">—</span>
        <span class="brand-file">{app.currentFileName}</span>
      {/if}
    </h1>
    <p class="muted">{app.t('app.tagline')}</p>
  </div>
  <div class="top-actions">
    <div class="seg" role="group" aria-label={app.t('settings.fontSize')}>
      {#each (['small', 'normal', 'large'] as FontSizeMode[]) as fs}
        <button
          class="seg-btn"
          class:active={app.fontSize === fs}
          title={`${app.t('settings.fontSize')}: ${app.t(`settings.fontSize.${fs}`)}`}
          onclick={() => app.setFontSize(fs)}
        >
          {fs === 'small' ? 'A-' : fs === 'normal' ? 'A' : 'A+'}
        </button>
      {/each}
    </div>
    <div class="seg" role="group" aria-label={app.t('settings.theme')}>
      <button
        class="seg-btn"
        class:active={app.theme === 'light'}
        aria-pressed={app.theme === 'light'}
        title={`${app.t('settings.theme')}: ${app.t('settings.theme.light')}`}
        onclick={() => app.setTheme('light')}
      >
        ☀
      </button>
      <button
        class="seg-btn"
        class:active={app.theme === 'dark'}
        aria-pressed={app.theme === 'dark'}
        title={`${app.t('settings.theme')}: ${app.t('settings.theme.dark')}`}
        onclick={() => app.setTheme('dark')}
      >
        🌙
      </button>
    </div>
    <button class="ghost" aria-label={app.t('privacy.button')} onclick={() => (privacyOpen = true)}>
      🔒 {app.t('privacy.button')}
    </button>
    <button class="ghost" aria-label={app.t('settings.title')} onclick={() => (settingsOpen = true)}>
      ⚙ {app.t('settings.title')}
    </button>
  </div>
</header>

<main>
  {#if app.report}
    <ResultsScreen report={app.report} />
    {#if app.error}<p class="error" role="alert">{app.t('error.generic', { d: app.error })}</p>{/if}
  {:else}
    <InputScreen />
  {/if}
</main>

<footer>{app.t('footer.disclaimer')}</footer>

{#if settingsOpen}<SettingsDialog onclose={() => (settingsOpen = false)} onopenprivacy={() => { settingsOpen = false; privacyOpen = true; }} />{/if}
{#if privacyOpen}<PrivacyDialog onclose={() => (privacyOpen = false)} />{/if}
{#if app.toast}<div class="toast" role="status">{app.toast}</div>{/if}
