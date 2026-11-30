<script lang="ts">
  import { app, CSL_STYLES } from '../lib/state.svelte';
  import { diffStrings } from '../lib/diff';
  import { recordText } from '../lib/api';
  import { signalText } from '../lib/labels';
  import { buildGoogleScholarUrl, formatOfficialCitation } from '../lib/scholar';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import type { CslStyle, ReferenceResult } from '../lib/types';
  import StatusBadge from './StatusBadge.svelte';

  let { result }: { result: ReferenceResult } = $props();

  const FIELDS = ['title', 'authors', 'year', 'container', 'volume', 'issue', 'pages'];
  let diffs = $derived(
    FIELDS.map((f) => result.diffs.find((d) => d.field === f)).filter((d) => d !== undefined),
  );

  let isNonVerified = $derived(result.status !== 'verified');
  let officialFullLine = $derived(formatOfficialCitation(result));
  let lineDiff = $derived(
    result.official && isNonVerified && officialFullLine
      ? diffStrings(result.reference.raw, officialFullLine)
      : null,
  );
  let scholarUrl = $derived(buildGoogleScholarUrl(result.reference));
  let cslLabel = $derived(CSL_STYLES.find((s) => s.id === app.cslStyle)?.label ?? 'APA 7');

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      app.say(app.t('action.copied'));
    } catch (e) {
      app.error = String(e);
    }
  }

  async function copyRecord(kind: 'bibtex' | 'ris' | CslStyle) {
    copy(await recordText(result.reference.id, kind));
  }

  let doiToCopy = $derived(result.suggested_doi ?? result.reference.doi);
  let docDoi = $derived(result.reference.doi);
  let officialDoi = $derived(result.official?.doi ?? null);

  function openExternal(url: string) {
    openUrl(url).catch((e) => (app.error = String(e)));
  }

  function openDoi(doi: string) {
    openExternal(`https://doi.org/${doi}`);
  }
</script>

<article class="evidence">
  <header>
    <StatusBadge status={result.status} />
    <span class="num">#{result.reference.id + 1}</span>
    <div class="actions">
      {#if doiToCopy}
        <button class="ghost" onclick={() => copy(doiToCopy!)}>{app.t('action.copyDoi')}</button>
      {/if}
      <button class="ghost" onclick={() => copyRecord(app.cslStyle)}>
        {app.t('action.copyCsl', { s: cslLabel })}
      </button>
      <button class="ghost" onclick={() => copyRecord('bibtex')}>{app.t('action.copyBibtex')}</button>
      <button class="ghost" onclick={() => copyRecord('ris')}>{app.t('action.copyRis')}</button>
    </div>
  </header>

  {#if result.signals.length > 0}
    <ul class="signals">
      {#each result.signals as s}
        <li class="sig-{s.code}">{signalText(app.lang, s)}</li>
      {/each}
    </ul>
  {/if}

  <div class="stack-compare">
    {#if isNonVerified}
      <p class="compare-caption">{app.t('detail.comparison')}</p>
    {/if}

    <section class="stack-card doc-card">
      <div class="stack-head">
        <h4>{app.t('detail.document')}</h4>
        {#if docDoi}
          <button class="link" onclick={() => openDoi(docDoi!)}>
            DOI: {docDoi}
          </button>
        {/if}
      </div>
      <p class="rawline">
        {#if lineDiff}
          {#each lineDiff.left as p}<span class:chg-red={p.changed}>{p.text}</span>{/each}
        {:else}
          {result.reference.raw}
        {/if}
      </p>
    </section>

    <section class="stack-card official-card">
      <div class="stack-head">
        <h4>
          {app.t('detail.official')}
          {#if result.official}
            <small class="muted">({app.t('detail.source')}: {result.official.source})</small>
          {/if}
        </h4>
        {#if officialDoi}
          <button class="link" onclick={() => openDoi(officialDoi!)}>
            {app.t('detail.openDoi')}: {officialDoi}
          </button>
        {/if}
      </div>

      {#if result.official}
        <p class="rawline">
          {#if lineDiff}
            {#each lineDiff.right as p}<span class:chg-red={p.changed}>{p.text}</span>{/each}
          {:else}
            {officialFullLine}
          {/if}
        </p>
        {#if result.official.retraction}
          <p class="retract">
            ⚠ {result.official.retraction.kind}
            {result.official.retraction.date ?? ''}
            {#if result.official.retraction.notice_doi}
              — <button class="link" onclick={() => openDoi(result.official!.retraction!.notice_doi!)}>
                {result.official.retraction.notice_doi}
              </button>
            {/if}
          </p>
        {/if}
      {:else}
        <p class="muted">{app.t('detail.noofficial')}</p>
      {/if}
    </section>
  </div>

  {#if diffs.length > 0}
    <table class="diff">
      <thead>
        <tr>
          <th></th>
          <th>{app.t('detail.document')}</th>
          <th>{app.t('detail.official')}</th>
        </tr>
      </thead>
      <tbody>
        {#each diffs as d (d.field)}
          {@const dd = !d.matches && d.document && d.official ? diffStrings(d.document, d.official) : null}
          <tr class:bad={!d.matches} class:decisive={d.decisive}>
            <th scope="row">{app.t(`field.${d.field}`)}</th>
            <td>
              {#if dd}
                {#each dd.left as p}<span class:chg-red={p.changed}>{p.text}</span>{/each}
              {:else}
                <span class:chg-red={!d.matches}>{d.document ?? '—'}</span>
              {/if}
            </td>
            <td>
              {#if dd}
                {#each dd.right as p}<span class:chg-red={p.changed}>{p.text}</span>{/each}
              {:else}
                <span class:chg-red={!d.matches}>{d.official ?? '—'}</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <div class="scholar-row">
    <button class="scholar-btn" onclick={() => openExternal(scholarUrl)} title={scholarUrl}>
      🔎 {app.t('detail.scholar')} ↗
    </button>
  </div>

  {#if isNonVerified}
    <div class="readonly-alert" role="note">
      <strong>🔒</strong>
      <span>{app.t('detail.readonly.notice')}</span>
    </div>
  {/if}

  <section class="cited-section">
    <h5>{app.t('detail.cited')}</h5>
    {#if result.cited_contexts.length === 0}
      <p class="muted">{app.t('detail.notcited')}</p>
    {:else}
      <ul class="ctx">
        {#each result.cited_contexts as c}<li>{c}</li>{/each}
      </ul>
    {/if}
  </section>
</article>
