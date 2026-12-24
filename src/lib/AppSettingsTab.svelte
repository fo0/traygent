<script lang="ts">
  import LanguageSetting from './LanguageSetting.svelte';
  import LogSetting from './LogSetting.svelte';
  import QuotaIntervalSetting from './QuotaIntervalSetting.svelte';
  import StartupSettings from './StartupSettings.svelte';
  import ThemeSetting from './ThemeSetting.svelte';
  import type { Autostart } from './autostart.svelte';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { ThemePreference } from './theme';
  import type { Lang } from './types';

  // „App“: one label/control grid like „Agenten“; each setting adds its label
  // and its control. „Autostart“ comes last: it alone grows, with what
  // Windows reports, and so moves no other row.
  let {
    theme = $bindable(),
    draft,
    language,
    native,
    autostart,
    onOpenLogFolder,
  }: {
    theme: ThemePreference;
    draft: SettingsDraft;
    /** The language Rust resolved. */
    language: Lang;
    native: boolean;
    autostart: Autostart;
    onOpenLogFolder: () => Promise<void>;
  } = $props();
</script>

<div class="field-grid app-settings">
  <ThemeSetting bind:value={theme} />
  <LanguageSetting {draft} effective={language} />
  <QuotaIntervalSetting {draft} />
  <LogSetting {draft} {native} onOpenFolder={onOpenLogFolder} />
  <StartupSettings {native} {autostart} />
</div>
