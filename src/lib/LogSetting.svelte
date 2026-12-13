<script lang="ts">
  import { debugTooltip, LOG_LEVELS } from './logLevel';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import type { SettingsDraft } from './settingsDraft.svelte';

  // „Protokoll“: the level is staged like every setting; „Ordner
  // öffnen“ acts at once and exists only natively — the browser demo writes
  // no log file.
  let {
    draft,
    native,
    onOpenFolder,
  }: {
    draft: SettingsDraft;
    native: boolean;
    onOpenFolder: () => Promise<void>;
  } = $props();
  let error = $state('');
  const text = $derived(t().appSettings.log);

  async function open() {
    error = '';
    try {
      await onOpenFolder();
    } catch (cause) {
      error = errorMessage(cause);
    }
  }
</script>

<section class="log-setting" aria-labelledby="log-heading">
  <h3 id="log-heading">{text.heading}</h3>
  <div class="log-row">
    <div class="theme-options" role="radiogroup" aria-labelledby="log-heading">
      {#each LOG_LEVELS as level (level.value)}
        <label
          class="theme-option"
          title={level.value === 'debug' ? debugTooltip() : undefined}
        >
          <input
            type="radio"
            name="log-level"
            value={level.value}
            bind:group={draft.value.logLevel}
          />
          <span>{level.label}</span>
        </label>
      {/each}
    </div>
    {#if native}<button
        type="button"
        class="secondary-button"
        onclick={() => void open()}
      >
        {text.openFolder}
      </button>{/if}
  </div>
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
</section>
