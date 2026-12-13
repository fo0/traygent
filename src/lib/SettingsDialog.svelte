<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import AgentSettings from './AgentSettings.svelte';
  import AgentUpdates from './AgentUpdates.svelte';
  import EnvSettings from './EnvSettings.svelte';
  import GithubSettings from './GithubSettings.svelte';
  import Icon from './Icon.svelte';
  import LanguageSetting from './LanguageSetting.svelte';
  import LogSetting from './LogSetting.svelte';
  import Modal from './Modal.svelte';
  import StartupSettings from './StartupSettings.svelte';
  import ThemeSetting from './ThemeSetting.svelte';
  import UpdatePanel from './UpdatePanel.svelte';
  import QuotaIntervalSetting from './QuotaIntervalSetting.svelte';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import { Autostart } from './autostart.svelte';
  import { errorMessage } from './format';
  import type { GithubActions } from './githubActions.svelte';
  import type { ProfileActions } from './profileActions.svelte';
  import { SettingsDraft } from './settingsDraft.svelte';
  import {
    changedTabs,
    SETTINGS_TABS,
    tabBadge,
    type SettingsTab,
    type TabBadge,
  } from './settingsTabs';
  import { isSaveShortcut } from './shortcuts';
  import { listedAgents, shownAgents } from './shownAgents';
  import { appliedTheme, applyTheme, rememberTheme } from './theme';
  import type {
    AgentId,
    AppSettings,
    CodexCloudEnvironment,
    Snapshot,
  } from './types';
  import type { Updater } from './updater.svelte';

  let {
    native,
    demo,
    updater,
    appVersion,
    snapshot,
    quotas,
    initialTab = 'agents',
    initialAgent = null,
    closeAfterInstall = false,
    returnFocus,
    github,
    profiles,
    onSaveSettings,
    onInstallAgent,
    onFetchCloud,
    onUpdateAgents,
    onOpenLogFolder,
    onPickFolder,
    onInstalled,
    onClose,
  }: {
    native: boolean;
    demo: boolean;
    updater: Updater;
    appVersion: string;
    /** Catalog and probes; its settings are the staged baseline. */
    snapshot: Snapshot;
    quotas: AgentQuotas;
    initialTab?: SettingsTab;
    /** The agent „Agenten“ opens at; the default agent otherwise. */
    initialAgent?: AgentId | null;
    /**
     * Opened by the composer's „Installieren …“: once the install terminal
     * opened, the flow is done and the dialog closes (UX rule 6), unless
     * something is staged or the agent's local status carries a `detail`.
     */
    closeAfterInstall?: boolean;
    /** Settings → GitHub: account actions that apply at once. */
    github: GithubActions;
    /** Settings → Agenten → „Profile“: sign-in and sync apply at once. */
    profiles: ProfileActions;
    /** Saves the whole settings object; rejects with the German message. */
    onSaveSettings: (settings: AppSettings) => Promise<Snapshot>;
    /** An immediate action, not staged: opens the install terminal. */
    onInstallAgent: (agent: AgentId) => Promise<void>;
    /** An immediate action, not staged: reads the Codex Cloud environments. */
    onFetchCloud: () => Promise<CodexCloudEnvironment[]>;
    /** An immediate action, not staged: starts an agent CLI update run. */
    onUpdateAgents: () => Promise<void>;
    /** An immediate action, not staged: shows the log folder. */
    onOpenLogFolder: () => Promise<void>;
    /** The native folder dialog for the Klon-Ordner; null when cancelled. */
    onPickFolder: (initial: string | null) => Promise<string | null>;
    /** The install flow closed the dialog: the panel says what comes next. */
    onInstalled?: () => void;
    returnFocus?: (() => HTMLElement | null | undefined) | undefined;
    /** Closes without applying: „Abbrechen“, Escape and the close button. */
    onClose: () => void;
  } = $props();

  // Settings are staged and applied together by „Speichern“; updates act at
  // once. A new tab adds its entry to SETTINGS_TABS, its panel below and its
  // staged changes to `changed`, `staged` and `save()`; a new setting names
  // its tab in `settingsTabs.ts`.
  let tab = $state<SettingsTab>(untrack(() => initialTab));
  let agent = $state<AgentId>(
    untrack(() => initialAgent ?? snapshot.settings.defaultAgent),
  );
  /** Opened at a hidden agent: „Agenten“ lists it while the dialog is open. */
  const pinned = untrack(() =>
    shownAgents(snapshot.settings.shownAgents).includes(agent) ? null : agent,
  );
  // Later snapshots (a finished detection) refresh the probes only.
  const draft = new SettingsDraft(
    untrack(() => snapshot.settings),
    untrack(() =>
      Object.fromEntries(snapshot.catalog.map((item) => [item.id, item.label])),
    ),
  );
  /** Hiding the selected agent moves „Agenten“ to the first one listed. */
  const listed = $derived(listedAgents(draft.value.shownAgents, pinned));
  const selected = $derived(listed.includes(agent) ? agent : listed[0]!);
  let error = $state('');
  // In the draft: an add at once (#37) and this save or a close wait for each other.
  const saving = $derived(draft.saving);
  let alive = true;
  // main.ts applied the saved theme; the choice only previews until saved.
  let savedTheme = $state(appliedTheme());
  /** Plain copy for the teardown, which reads state as it was before close. */
  let keptTheme = untrack(() => savedTheme);
  let theme = $state(untrack(() => savedTheme));
  const autostart = new Autostart(untrack(() => native));
  onDestroy(() => {
    alive = false;
    autostart.dispose();
    // Closing without „Speichern“ drops the preview.
    if (appliedTheme() !== keptTheme) applyTheme(keptTheme);
  });
  const changed = $derived({
    settings: draft.dirty,
    theme: theme !== savedTheme,
    autostart: autostart.pending !== null,
  });
  const dirty = $derived(Object.values(changed).some(Boolean));
  const saveBlocked = $derived(
    !dirty || saving || draft.adding || draft.invalid,
  );
  /** Tabs with staged changes; theme and autostart live on „App“. */
  const staged = $derived.by(() => {
    const tabs = changedTabs(draft.saved, $state.snapshot(draft.value));
    if (changed.theme || changed.autostart) tabs.add('app');
    return tabs;
  });
  /** Tab states: a dot whose text is part of the tab's name (`tabBadge`). */
  const invalidIn = (tab: SettingsTab) =>
    tab === 'environment'
      ? draft.invalidIn('docker') ||
        draft.invalidIn('environments') ||
        draft.invalidIn('shownAgents')
      : tab !== 'updates' && draft.invalidIn(tab);
  const badges = $derived(
    Object.fromEntries(
      SETTINGS_TABS.map(({ id }) => [
        id,
        tabBadge({
          invalid: invalidIn(id),
          update: id === 'updates' && !!updater.info,
          staged: staged.has(id),
        }),
      ]),
    ) as Record<SettingsTab, TabBadge | null>,
  );

  /**
   * Applies every staged change in turn and closes. A change that applied
   * becomes the new baseline; the first failure keeps the dialog open with
   * its error, and the remaining changes stay staged.
   */
  async function save() {
    if (saveBlocked) return;
    const pending = changed;
    draft.saving = true;
    error = '';
    try {
      if (pending.settings) {
        const next = await onSaveSettings(draft.current());
        if (alive) draft.commit(next.settings);
      }
      if (pending.theme) {
        const value = theme;
        savedTheme = keptTheme = value;
        if (!rememberTheme(value))
          throw new Error(
            'Darstellung ließ sich nicht speichern und gilt bis zum nächsten Start.',
          );
      }
      if (pending.autostart) await autostart.apply();
      if (alive) onClose();
    } catch (cause) {
      if (alive) error = errorMessage(cause);
    } finally {
      if (alive) draft.saving = false;
    }
  }

  /**
   * Resolves true when the install flow closed the dialog. A local status
   * with a `detail` (e.g. an OpenCode 1 to remove first) keeps it open, so
   * the reason the install may fail stays in view.
   */
  async function install(id: AgentId) {
    await onInstallAgent(id);
    if (!alive || !closeAfterInstall || dirty) return false;
    const local = snapshot.agents.find(
      (status) => status.agent === id && status.env === 'local',
    );
    if (local?.detail) return false;
    onInstalled?.();
    onClose();
    return true;
  }

  /** Ctrl+S saves like „Speichern“; never the webview's own save. */
  function saveKey(event: KeyboardEvent) {
    if (!isSaveShortcut(event) || event.isComposing) return;
    event.preventDefault();
    if (!event.repeat) void save();
  }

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

<svelte:window onkeydown={saveKey} />

<Modal
  title="Einstellungen"
  eyebrow={`TRAYGENT · ${demo ? 'DEMO' : 'LOKAL'}`}
  wide
  {returnFocus}
  closeDisabled={draft.busy}
  onClose={() => !draft.busy && onClose()}
>
  <div
    class="settings-tabs"
    role="tablist"
    tabindex="-1"
    aria-label="Einstellungsbereiche"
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
        <Icon
          name={item.icon}
          size={14}
        />{item.label}{#if badges[item.id]}<span
            class="tab-update-dot"
            data-tone={badges[item.id]?.tone}
            role="img"
            aria-label={badges[item.id]?.text}
            title={badges[item.id]?.text}
          ></span>{/if}
      </button>
    {/each}
  </div>
  <div
    class="modal-body"
    id="settings-panel"
    role="tabpanel"
    aria-labelledby={`settings-tab-${tab}`}
    tabindex="0"
  >
    {#if tab === 'agents'}
      <AgentSettings
        {snapshot}
        {quotas}
        {draft}
        bind:agent={() => selected, (id) => (agent = id)}
        {listed}
        {demo}
        {profiles}
        onInstall={install}
        {onFetchCloud}
      />
    {:else if tab === 'environment'}
      <EnvSettings {snapshot} {draft} />
    {:else if tab === 'github'}
      <GithubSettings {snapshot} {draft} actions={github} {onPickFolder} />
    {:else if tab === 'app'}
      <ThemeSetting bind:value={theme} />
      <LanguageSetting {draft} effective={snapshot.language} />
      <StartupSettings {native} {autostart} />
      <QuotaIntervalSetting {draft} />
      <LogSetting {draft} {native} onOpenFolder={onOpenLogFolder} />
    {:else}
      <UpdatePanel
        currentVersion={appVersion}
        {native}
        info={updater.info}
        phase={updater.phase}
        progress={updater.progress}
        error={updater.message}
        checkedAt={updater.checkedAt}
        onCheck={() => updater.check()}
        onInstall={updater.install}
      />
      <AgentUpdates {snapshot} {draft} onUpdate={onUpdateAgents} />
    {/if}
  </div>
  {#if error}<div class="dialog-alert danger" role="alert">
      {error}
    </div>{/if}
  <div class="modal-actions">
    <button
      type="button"
      class="secondary-button"
      disabled={draft.busy}
      onclick={() => onClose()}
    >
      Abbrechen
    </button><!-- Off via aria-disabled: it keeps focus while saving. --><button
      type="button"
      class="primary-button"
      aria-disabled={saveBlocked ? 'true' : undefined}
      aria-keyshortcuts="Control+S"
      title={draft.invalid
        ? 'Ungültige Eingabe'
        : draft.adding
          ? 'Profil wird hinzugefügt …'
          : dirty || saving
            ? 'Speichern (Strg+S)'
            : 'Keine Änderungen'}
      onclick={() => void save()}
    >
      {saving ? 'Wird gespeichert …' : 'Speichern'}
    </button>
  </div>
</Modal>
