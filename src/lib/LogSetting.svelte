<script lang="ts">
  import Segmented from './Segmented.svelte';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import { logLevels } from './logLevel';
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

<span class="field-label" aria-hidden="true">{text.heading}</span>
<div class="field-cell">
  <div class="setting-row">
    <Segmented
      name="log-level"
      label={text.heading}
      items={logLevels()}
      value={draft.value.logLevel}
      onChange={(value) => (draft.value.logLevel = value)}
    />
    {#if native}<button
        type="button"
        class="secondary-button"
        onclick={() => void open()}
      >
        {text.openFolder}
      </button>{/if}
  </div>
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
</div>
