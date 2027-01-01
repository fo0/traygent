<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { t } from './i18n';
  import { changesOf } from './installedChanges';
  import type { DownloadProgress, UpdateInfo } from './types';
  import { changelogSummary, releaseDate, type UpdatePhase } from './updates';

  let {
    currentVersion,
    native,
    info,
    phase,
    progress,
    error,
    checkedAt,
    onCheck,
    onInstall,
    auto = $bindable(),
  }: {
    currentVersion: string;
    native: boolean;
    info: UpdateInfo | null;
    phase: UpdatePhase;
    progress: DownloadProgress;
    error: string;
    checkedAt: string;
    onCheck: () => void;
    /** Downloads, verifies and installs in one go; the app then restarts. */
    onInstall: () => void;
    /** „Updates automatisch installieren“, staged until „Speichern“ (ADR-0020). */
    auto: boolean;
  } = $props();
  const busy = $derived(
    ['checking', 'downloading', 'verifying', 'installing'].includes(phase),
  );
  const percent = $derived(
    progress.total
      ? Math.min(100, Math.floor((progress.downloaded / progress.total) * 100))
      : undefined,
  );
  const published = $derived(info ? releaseDate(info.date) : '');
  const bullets = $derived(info ? changelogSummary(info.notes) : []);
  /** What the running version brought, until the next one is known. */
  const installed = $derived(
    native && !info ? changesOf(currentVersion) : undefined,
  );
  const text = $derived(t().appSettings.update);
  /** The running install step in words; empty while none runs. */
  const step = $derived(
    phase === 'downloading' || phase === 'verifying' || phase === 'installing'
      ? text[phase]
      : '',
  );

  // „Installieren“ gives way to the progress bar: the focus moves to the
  // phase box around it instead of dropping to <body>, and back to the
  // button when it returns as „Erneut versuchen“.
  let phaseBox: HTMLDivElement | undefined = $state();
  let installButton: HTMLButtonElement | undefined = $state();
  /** Where the focus goes once the phase has changed. */
  let refocus: 'box' | 'button' | null = null;
  $effect.pre(() => {
    void phase;
    refocus = untrack(() => {
      const focused = document.activeElement;
      if (focused && focused === installButton) return 'box';
      if (focused && focused === phaseBox) return 'button';
      return null;
    });
  });
  $effect(() => {
    void phase;
    const target = refocus;
    refocus = null;
    if (!target) return;
    void tick().then(() => {
      const focused = document.activeElement;
      if (target === 'box' && (!focused || focused === document.body))
        phaseBox?.focus();
      else if (
        target === 'button' &&
        focused === phaseBox &&
        installButton?.isConnected
      )
        installButton.focus();
    });
  });
</script>

<section class="update-panel" aria-label={text.label}>
  <div class="update-row">
    <div class="update-version">
      <strong>{text.version(currentVersion)}</strong>
      {#if native && checkedAt}<span>{text.checkedAt(checkedAt)}</span>{/if}
    </div>
    {#if native}<!-- Off via aria-disabled: it keeps focus while checking. --><button
        type="button"
        class="secondary-button"
        class:spinning={phase === 'checking'}
        aria-disabled={busy ? 'true' : undefined}
        aria-busy={phase === 'checking' ? 'true' : undefined}
        onclick={() => !busy && onCheck()}
      >
        <Icon name="refresh" size={14} />{text.check}
      </button>{/if}
  </div>
  <label class="switch-row" title={text.autoHint}>
    <input
      type="checkbox"
      class="switch-input"
      aria-describedby="update-auto-hint"
      bind:checked={auto}
    />
    <span class="switch" aria-hidden="true"></span>
    <span>{text.auto}</span>
  </label>
  <span id="update-auto-hint" hidden>{text.autoHint}</span>
  {#if !native}
    <p class="update-line">{text.demo}</p>
  {:else if phase === 'current'}
    <p class="update-line update-ok" role="status">
      <Icon name="check" size={14} />{text.current}
    </p>
  {:else if info}
    <div class="update-release">
      <p class="update-title">
        <strong>{text.available(info.version)}</strong>{#if published}<span>
            {published}
          </span>{/if}
      </p>
      {#if bullets.length}<ul class="update-notes" aria-label={text.changes}>
          {#each bullets as bullet, index (index)}<li>{bullet}</li>{/each}
        </ul>{/if}
      <div class="update-phase" tabindex="-1" bind:this={phaseBox}>
        <!-- Always present, so each step is announced; the percentage stays
             outside, or a screen reader would read out every one of them. -->
        <p class={step ? 'update-step' : undefined}>
          <span id="update-step" role="status">
            {step}
          </span>{#if phase === 'downloading' && percent !== undefined}<span
              id="update-percent"
            >
              {` ${percent} %`}
            </span>{/if}
        </p>
        {#if phase === 'downloading'}
          {#if percent === undefined}<progress aria-labelledby="update-step"
            ></progress>{:else}<progress
              aria-labelledby="update-step update-percent"
              max="100"
              value={percent}
            ></progress>{/if}
        {:else if !step}
          {#if error}<div class="alert danger" role="alert">
              <Icon name="warning" size={14} /><span>{error}</span>
            </div>{/if}
          <button
            class="primary-button"
            disabled={busy}
            onclick={onInstall}
            bind:this={installButton}
          >
            {error ? text.retry : text.install}
          </button>
        {/if}
      </div>
    </div>
  {/if}
  {#if error && !info}<div class="alert danger" role="alert">
      <Icon name="warning" size={14} /><span>{error}</span>
    </div>{/if}
  {#if installed}{@const date = releaseDate(installed.date)}
    <div class="update-release">
      <p class="update-title">
        <strong id="update-installed">{text.installed}</strong>{#if date}<span>
            {date}
          </span>{/if}
      </p>
      <ul class="update-notes" aria-labelledby="update-installed">
        {#each installed.changes as change, index (index)}<li>
            {change}
          </li>{/each}
      </ul>
    </div>{/if}
</section>
