<script lang="ts">
  import { flushSync, onMount } from 'svelte';
  import AppBar from './lib/AppBar.svelte';
  import AppFooter from './lib/AppFooter.svelte';
  import Dashboard from './lib/Dashboard.svelte';
  import DevDriveDialog from './lib/DevDriveDialog.svelte';
  import NetworkFolderDialog from './lib/NetworkFolderDialog.svelte';
  import RecentEditDialog from './lib/RecentEditDialog.svelte';
  import SettingsDialog from './lib/SettingsDialog.svelte';
  import StatusBanners from './lib/StatusBanners.svelte';
  import appPackage from '../package.json';
  import { bridge, native, observeSnapshots } from './lib/bridge';
  import { blockBrowserMenu } from './lib/browserMenu';
  import { dismissPanel } from './lib/dismiss';
  import { Modals } from './lib/modals.svelte';
  import { Panel } from './lib/panel.svelte';
  import { createTargetPaste } from './lib/pasteTarget';
  import { redetectOnShow } from './lib/redetect';
  import { createShortcuts } from './lib/shortcuts';
  import { scheduleUpdateChecks } from './lib/updateSchedule';
  import { Updater } from './lib/updater.svelte';
  import type { RecentSession } from './lib/types';

  const appVersion = appPackage.version;
  const modals = new Modals();
  const panel = new Panel({
    bridge,
    native,
    observe: observeSnapshots,
    askNetworkFolder: modals.askNetworkFolder,
  });
  // The saved setting and the panel's dialogs; the shell adds the rest of
  // „idle“ (ADR-0020).
  const updater = new Updater(native, () => ({
    on: panel.snapshot?.settings.autoInstallUpdates ?? false,
    dialogOpen: modals.kind !== null,
  }));
  const snapshot = $derived(panel.snapshot);
  const demo = $derived(panel.demo);

  /** The brand leads home: the dashboard from its top. */
  function goHome() {
    document.querySelector('.tray .content')?.scrollTo({ top: 0 });
  }

  /** A load error offers a retry before any snapshot exists, also while it runs. */
  const canRefresh = $derived(!!snapshot || !!panel.error || panel.refreshing);

  onMount(() => {
    const stop = panel.load(() => {
      if (native) updater.checkAtStartup();
    });
    void panel.devDrives.refresh();
    void panel.devDrives.leftovers.refresh();
    const stopChecks = native ? scheduleUpdateChecks(updater) : undefined;
    const stopRedetect = native
      ? redetectOnShow(() => void panel.redetection.check())
      : undefined;
    return () => {
      stopChecks?.();
      stopRedetect?.();
      stop();
    };
  });

  /** A refresh that recovers from a load error also runs the skipped startup update check. */
  async function refreshPanel() {
    const recovering = !panel.snapshot;
    void panel.devDrives.refresh();
    void panel.devDrives.leftovers.refresh();
    const next = await panel.refresh();
    if (native && recovering && next) updater.checkAtStartup();
  }
  /**
   * A „Bearbeiten …“ save that changes the agent or environment, or a move of
   * its project, re-keys its row, so the opener „⋯“ is gone: focus returns to the same row's new „⋯“
   * instead.
   */
  let edited: Pick<RecentSession, 'agent' | 'env' | 'folder'> | null = null;
  function editReturnFocus() {
    const opener = modals.returnFocus();
    const saved = edited;
    edited = null;
    if (opener?.isConnected || !saved) return opener;
    const { agent, env, folder } = saved;
    const row = snapshot?.recents.find(
      (item) =>
        item.agent === agent &&
        item.env === env &&
        item.folder.toLowerCase() === folder.toLowerCase(),
    );
    return row
      ? document.querySelector<HTMLElement>(
          `.recent-row[data-recent-id="${CSS.escape(row.id)}"] .recent-more`,
        )
      : opener;
  }
  // „Bearbeiten …“ of an entry that is gone (removed elsewhere) closes.
  $effect(() => {
    if (
      modals.kind === 'recent' &&
      snapshot &&
      !snapshot.recents.some((item) => item.id === modals.recentId)
    )
      modals.close();
  });
  /** Ctrl+L and a pasted target: the folder field, open, focused and selected. */
  function folderField() {
    // Folded fields open first, as a press on their line would.
    document
      .querySelector<HTMLElement>('.composer-toggle[aria-expanded="false"]')
      ?.click();
    flushSync();
    const field = document.querySelector<HTMLInputElement>('.folder-input');
    field?.focus();
    field?.select();
    return field;
  }
  const blocked = () => modals.kind !== null;
  const pasteTarget = createTargetPaste({ blocked, field: folderField });
  const shortcuts = createShortcuts({
    blocked,
    refresh: () => void (canRefresh && refreshPanel()),
    folder: () => !!folderField(),
    // Like the gear button, which stays disabled until a snapshot exists.
    settings: () => {
      if (!snapshot) return false;
      modals.openSettings();
      return true;
    },
    undo: () => panel.undoRemoval(),
    // The same press as a click on the row's ▶, with its guards and its
    // „Installieren …“ for a missing CLI.
    workspace: (index) => {
      const start = document.querySelectorAll<HTMLButtonElement>(
        '.recent-list .recent-start',
      )[index];
      start?.click();
      return !!start;
    },
    // Menus, popups and the folder field handle their own Escape first; with
    // nothing left to close it dismisses the tray panel.
    escape: () => dismissPanel(native),
  });
</script>

<svelte:window
  onkeydown={shortcuts}
  onpaste={pasteTarget}
  oncontextmenu={native ? blockBrowserMenu : undefined}
/>

<!-- `inert` already hides the page from assistive tech while a dialog is
     open; aria-hidden states it for tools that do not model `inert`. -->
<main
  class="desktop"
  inert={modals.kind !== null}
  aria-hidden={modals.kind !== null ? 'true' : undefined}
>
  <section class="tray" aria-label="Traygent">
    <AppBar
      {native}
      {demo}
      refreshing={panel.refreshing}
      detecting={panel.detecting}
      ready={!!snapshot}
      {canRefresh}
      onHome={goHome}
      onRefresh={() => void refreshPanel()}
      onSettings={() => modals.openSettings()}
    />

    <div class="content">
      <Dashboard
        {snapshot}
        {panel}
        onInstall={(agent) => modals.openInstall(agent)}
        onEdit={(recent) => modals.openRecent(recent.id)}
        onDevDrive={modals.openDevDrive}
        onConnectGithub={() => modals.openSettings('github')}
        onRetry={refreshPanel}
      />
    </div>
    <StatusBanners
      update={updater.info}
      {demo}
      error={panel.error}
      notice={snapshot?.notice}
      notices={panel.notices.items}
      paused={modals.kind !== null}
      onShowUpdate={() => modals.openSettings('updates')}
      onDismissNotice={(id) => panel.notices.dismiss(id)}
    />

    <AppFooter
      {demo}
      checkedAt={snapshot?.checkedAt}
      docker={snapshot?.settings.environments.includes('docker')
        ? snapshot.environments.find((env) => env.env === 'docker')
        : undefined}
      refreshing={panel.refreshing}
      detecting={panel.detecting}
      {canRefresh}
      onRefresh={() => void refreshPanel()}
    />
  </section>
</main>

{#if modals.kind === 'settings' && snapshot}
  <SettingsDialog
    {native}
    {demo}
    {updater}
    {appVersion}
    {snapshot}
    bind:tab={modals.settingsTab}
    initialAgent={modals.settingsAgent}
    closeAfterInstall={modals.installFlow}
    returnFocus={modals.returnFocus}
    quotas={panel.quotas}
    github={panel.github}
    profiles={panel.profiles}
    onSaveSettings={(settings) => panel.saveSettings(settings)}
    onInstallAgent={(agent) => panel.installAgent(agent)}
    onFetchCloud={() => bridge.codexCloudEnvironments()}
    onUpdateAgents={() => panel.updateAgents()}
    onOpenLogFolder={() => bridge.openLogFolder()}
    onPickFolder={(initial) => bridge.pickFolder(initial)}
    onInstalled={() => panel.announceInstall()}
    onClose={modals.close}
  />
{/if}
<!-- Follows the entry in every snapshot; one removed meanwhile closes it
     (the effect above), so the page never stays inert without a dialog. -->
{#if modals.kind === 'recent'}
  {@const recent = snapshot?.recents.find(
    (item) => item.id === modals.recentId,
  )}
  {#if snapshot && recent}
    <RecentEditDialog
      {snapshot}
      {recent}
      returnFocus={editReturnFocus}
      onOpenFolder={(path) => void panel.openFolder(path)}
      onSave={(...edit) => {
        edited = { agent: edit[0], env: edit[1], folder: recent.folder };
        const saving = panel.updateRecent(recent, ...edit);
        // A failed save leaves the row as it was; the dialog stays open.
        saving.catch(() => (edited = null));
        return saving;
      }}
      onClose={modals.close}
    />
  {/if}
{/if}
{#if modals.kind === 'devDrive'}
  <DevDriveDialog
    flow={modals.devDrive}
    actions={panel.devDrives}
    dockerReady={panel.snapshot?.environments.some(
      ({ env, state }) => env === 'docker' && state === 'ready',
    ) ?? false}
    returnFocus={editReturnFocus}
    onPickFolder={(initial) => bridge.pickFolder(initial)}
    onDone={(result) => {
      const { recent } = modals.devDrive;
      if (result && recent) edited = { ...recent, folder: result };
      modals.closeDevDrive(result);
    }}
  />
{/if}
{#if modals.kind === 'network'}
  <NetworkFolderDialog
    folder={modals.networkFolder}
    returnFocus={modals.returnFocus}
    onAnswer={modals.answerNetworkFolder}
  />
{/if}
