<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';
  import { t } from './i18n';
  import { applyTheme, type ThemePreference } from './theme';

  const text = $derived(t().appSettings.theme);
  const options = $derived<
    { value: ThemePreference; label: string; icon: IconName }[]
  >([
    { value: 'system', label: text.system, icon: 'monitor' },
    { value: 'light', label: text.light, icon: 'sun' },
    { value: 'dark', label: text.dark, icon: 'moon' },
  ]);

  // A choice previews at once; the dialog's „Speichern“ keeps it and
  // „Abbrechen“ restores the saved one.
  let { value = $bindable() }: { value: ThemePreference } = $props();

  function choose(next: ThemePreference) {
    value = next;
    applyTheme(next);
  }
</script>

<section class="theme-setting" aria-labelledby="theme-heading">
  <h3 id="theme-heading">{text.heading}</h3>
  <div class="theme-options" role="radiogroup" aria-labelledby="theme-heading">
    {#each options as option (option.value)}
      <label class="theme-option">
        <input
          type="radio"
          name="theme-preference"
          value={option.value}
          checked={value === option.value}
          onchange={() => choose(option.value)}
        />
        <Icon name={option.icon} size={15} /><span>{option.label}</span>
      </label>
    {/each}
  </div>
</section>
