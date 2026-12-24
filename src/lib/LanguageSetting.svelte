<script lang="ts">
  import Segmented from './Segmented.svelte';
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

<span class="field-label" aria-hidden="true">{text.heading}</span>
<Segmented
  name="language"
  label={text.heading}
  items={options}
  value={draft.value.language}
  onChange={(value) => (draft.value.language = value)}
/>
