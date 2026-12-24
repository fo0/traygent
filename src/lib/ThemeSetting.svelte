<script lang="ts">
  import Segmented, { type Segment } from './Segmented.svelte';
  import { t } from './i18n';
  import { applyTheme, type ThemePreference } from './theme';

  // A choice previews at once; the dialog's „Speichern“ keeps it and
  // „Abbrechen“ restores the saved one.
  let { value = $bindable() }: { value: ThemePreference } = $props();
  const text = $derived(t().appSettings.theme);
  const options = $derived<Segment<ThemePreference>[]>([
    { id: 'system', label: text.system, icon: 'monitor' },
    { id: 'light', label: text.light, icon: 'sun' },
    { id: 'dark', label: text.dark, icon: 'moon' },
  ]);

  function choose(next: ThemePreference) {
    value = next;
    applyTheme(next);
  }
</script>

<span class="field-label" aria-hidden="true">{text.heading}</span>
<Segmented
  name="theme-preference"
  label={text.heading}
  items={options}
  {value}
  onChange={choose}
/>
