<script lang="ts">
  import { t } from './i18n';
  import { knownSystem, languageOptions } from './languageOptions';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { Lang } from './types';

  // Staged like every setting: the panel switches once the saved snapshot
  // arrives with the language Rust resolved.
  let { draft, effective }: { draft: SettingsDraft; effective: Lang } =
    $props();
  const text = $derived(t().common.language);
  const options = $derived(
    languageOptions(knownSystem(draft.saved.language, effective)),
  );
</script>

<section class="theme-setting" aria-labelledby="language-heading">
  <h3 id="language-heading">{text.heading}</h3>
  <div
    class="theme-options"
    role="radiogroup"
    aria-labelledby="language-heading"
  >
    {#each options as option (option.value)}
      <label class="theme-option" title={option.title}>
        <input
          type="radio"
          name="language"
          value={option.value}
          bind:group={draft.value.language}
        />
        <span lang={option.lang}>{option.label}</span>
      </label>
    {/each}
  </div>
</section>
