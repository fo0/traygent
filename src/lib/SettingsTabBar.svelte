<script lang="ts">
  import Icon from './Icon.svelte';
  import { t } from './i18n';
  import {
    SETTINGS_TABS,
    type SettingsTab,
    type TabBadge,
  } from './settingsTabs';

  // The settings dialog's tab list: arrow keys, Home and End move between
  // the tabs; a tab's dot is part of its accessible name (`tabBadge`).
  let {
    tab = $bindable(),
    badges,
  }: {
    tab: SettingsTab;
    badges: Record<SettingsTab, TabBadge | null>;
  } = $props();

  function tabKey(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    const direction =
      event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!direction && event.key !== 'Home' && event.key !== 'End') return;
    event.preventDefault();
    const count = SETTINGS_TABS.length;
    const index = SETTINGS_TABS.findIndex((item) => item.id === tab);
    const next =
      event.key === 'Home'
        ? 0
        : event.key === 'End'
          ? count - 1
          : (index + direction + count) % count;
    const target = SETTINGS_TABS[next];
    if (!target) return;
    tab = target.id;
    event.currentTarget
      .querySelectorAll<HTMLButtonElement>('[role=tab]')
      [next]?.focus();
  }
</script>

<div
  class="settings-tabs"
  role="tablist"
  tabindex="-1"
  aria-label={t().appSettings.dialog.tabs}
  onkeydown={tabKey}
>
  {#each SETTINGS_TABS as item (item.id)}
    <button
      id={`settings-tab-${item.id}`}
      role="tab"
      aria-selected={tab === item.id}
      aria-controls="settings-panel"
      tabindex={tab === item.id ? 0 : -1}
      onclick={() => (tab = item.id)}
    >
      <Icon name={item.icon} size={14} />{item.label}{#if badges[item.id]}<span
          class="tab-update-dot"
          data-tone={badges[item.id]?.tone}
          role="img"
          aria-label={badges[item.id]?.text}
          title={badges[item.id]?.text}
        ></span>{/if}
    </button>
  {/each}
</div>
