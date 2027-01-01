<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Composer from './Composer.svelte';
  import EmptyState from './EmptyState.svelte';
  import RecentList from './RecentList.svelte';
  import SectionHeader from './SectionHeader.svelte';
  import { Composer as ComposerState } from './composerState.svelte';
  import { quotaRefreshMinutes } from './quotaTypes';
  import { quotaContexts } from './quotaContexts';
  import { catalogEntry, sentOptions } from './agents';
  import { cloudOptions } from './cloudStart';
  import { focusLost, landing } from './focus';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import { agentSwitchEdit } from './rowAgent';
  import { profileSwitchEdit } from './rowProfile';
  import { RESTART_COOLDOWN, RestartGate } from './rowStart';
  import type { DevDriveFlow } from './modals.svelte';
  import { LAUNCH_NOTICE, type Panel } from './panel.svelte';
  import type { AgentId, RecentSession, SessionMode, Snapshot } from './types';

  let {
    snapshot,
    panel,
    onInstall,
    onEdit,
    onDevDrive,
    onConnectGithub,
    onRetry,
  }: {
    snapshot: Snapshot | null;
    panel: Panel;
    /** Opens Einstellungen → Agenten at that agent. */
    onInstall: (agent: AgentId) => void;
    /** „Bearbeiten …“ of a „Workspaces“ row. */
    onEdit: (recent: RecentSession) => void;
    /** Opens the Dev Drive dialog; resolves once it closed. */
    onDevDrive: (flow: DevDriveFlow) => Promise<string | null>;
    /** Opens Einstellungen → GitHub. */
    onConnectGithub: () => void;
    /** Loads again after the first snapshot failed; settles with the answer. */
    onRetry: () => Promise<void>;
  } = $props();
  /** No snapshot, and none on its way: the panel says so and offers a retry. */
  const failed = $derived(!snapshot && !!panel.error);
  const loading = $derived(!snapshot && !failed);
  const text = $derived(t().dashboard);
  const composer = new ComposerState();
  /** Shared by the rows, so a re-rendered row keeps its cooldown. */
  const gate = new RestartGate();

  // Only the snapshot drives the sync; the composer's own state never does.
  $effect(() => {
    const value = snapshot;
    if (value) untrack(() => composer.sync(value));
  });
  $effect(() => {
    const move = panel.devDrives.moved;
    if (move) untrack(() => composer.follow(move));
  });

  /** The composer replaces the pressed button: its focus goes there. */
  async function retry() {
    await onRetry();
    await tick();
    if (focusLost()) landing()?.focus();
  }

  onMount(() => panel.quotas.observe());
  $effect(() => {
    if (!snapshot || !composer.ready) return;
    const contexts = quotaContexts(
      snapshot,
      composer.agent,
      composer.profile,
      composer.env,
    );
    const minutes = quotaRefreshMinutes(snapshot.settings);
    untrack(() => panel.quotas.follow(contexts, minutes));
  });

  /**
   * After a start folded the composer the rows moved up under the pointer: a
   * late second click on „Starten“ would start one of them or open its menu.
   * Keys work on.
   */
  let held = $state(false);
  let release: ReturnType<typeof setTimeout> | undefined;
  function hold() {
    held = true;
    clearTimeout(release);
    release = setTimeout(() => (held = false), RESTART_COOLDOWN);
  }

  /**
   * A row's start: exactly the options and ports it shows and its stored
   * Docker socket, once per press (`rowStart.ts`) — as a new session, or the
   * folder's last one („Fortsetzen“). A session started from a repository
   * sends its folder with the repository: Rust reuses the folder while it
   * exists and clones into the current Klon-Ordner only when it is gone, so a
   * clone that failed is tried again (#40). Its profile goes as stored; the row
   * blocks a start whose profile was removed since (#61), and Rust refuses one
   * that slips through with a message — never another profile. A cloud
   * row sends its stored prompt and environment and the options its row shows
   * and checks (`cloudOptions`, ADR-0018) — for Claude Code model, effort and
   * the profile. A row that is off says why (`off`) instead of doing nothing.
   */
  function restart(recent: RecentSession, session: SessionMode, off: string) {
    if (off) return void panel.notices.say(LAUNCH_NOTICE, off, 'danger');
    const entry = snapshot ? catalogEntry(snapshot, recent.agent) : undefined;
    gate.run(recent.id, () =>
      panel.launch({
        agent: recent.agent,
        env: recent.env,
        folder: recent.folder,
        ...(recent.repo && { repo: { ...recent.repo } }),
        options:
          recent.env === 'cloud'
            ? cloudOptions(
                recent.agent,
                session,
                sentOptions(entry, recent.options),
              )
            : sentOptions(entry, recent.options),
        session,
        ports: [...recent.ports],
        ...(recent.profile && { profile: recent.profile }),
        ...(recent.keepAgentModel && { keepAgentModel: true }),
        ...(recent.dockerSocket && { dockerSocket: true }),
        ...(recent.env === 'cloud' && {
          cloud: { prompt: '', ...recent.cloud },
        }),
      }),
    );
  }
  /**
   * „Entfernen“ and Entf on a row. Never while a start runs: its record of
   * the row would bring the row back with „Rückgängig“ still offered.
   */
  async function remove(recent: RecentSession) {
    if (!panel.launching) await panel.removeRecent(recent);
  }
  /**
   * „Profil wechseln“ on a row (issue 119): stored at once through „Bearbeiten …“'s
   * save, the rest of the row unchanged; a refusal shows as a notice. Never
   * while a start runs: its record of the row would overwrite the pick.
   */
  function switchProfile(recent: RecentSession, profile: string) {
    if (!snapshot || panel.launching) return;
    const edit = profileSwitchEdit(snapshot, recent, profile);
    panel
      .updateRecent(recent, ...edit)
      .catch((cause: unknown) =>
        panel.showNotice(errorMessage(cause), 'danger'),
      );
  }
  /**
   * „Agent wechseln“ on a row: stores the target agent and its defaults at
   * once through `update_recent` without starting the session; restores focus
   * onto the updated row's agent switch when invoked from it.
   */
  async function switchAgent(recent: RecentSession, nextAgent: AgentId) {
    if (!snapshot || panel.launching || nextAgent === recent.agent) return;
    const keepFocus =
      document.activeElement?.closest('.recent-agent-switch') !== null;
    const edit = agentSwitchEdit(snapshot, recent, nextAgent);
    try {
      await panel.updateRecent(recent, ...edit);
      if (!keepFocus) return;
      const updated = panel.snapshot?.recents.find(
        (item) =>
          item.agent === nextAgent &&
          item.env === recent.env &&
          item.folder.toLowerCase() === recent.folder.toLowerCase(),
      );
      if (!updated) return;
      await tick();
      document
        .querySelector<HTMLElement>(
          `.recent-row[data-recent-id="${CSS.escape(updated.id)}"] .recent-agent-switch .dropdown-icon`,
        )
        ?.focus();
    } catch (cause) {
      panel.showNotice(errorMessage(cause), 'danger');
    }
  }
</script>

<div class="dashboard" aria-busy={loading ? 'true' : undefined}>
  <!-- The composer sits right under the app bar, like RepoWatch's search
       field; its section is named for assistive tech only. -->
  <section class="dashboard-section" aria-label={text.newSession}>
    {#if snapshot && composer.ready}
      <Composer
        {snapshot}
        {composer}
        quotas={panel.quotas}
        devDrives={panel.devDrives}
        launching={panel.launching}
        {onDevDrive}
        onLaunch={(request) => panel.launch(request)}
        onFolded={hold}
        {onInstall}
        onPickFolder={(initial) => panel.pickFolder(initial)}
        {onConnectGithub}
        onFieldFocus={() => panel.github.refreshIfStale()}
      />
    {:else}
      <div class="composer">
        <!-- Before the first snapshot only a retry sets `refreshing`. -->
        <EmptyState
          icon={failed ? 'warning' : 'robot'}
          iconSize={20}
          title={failed ? text.loadFailed : text.loading}
          action={failed || panel.refreshing
            ? {
                label: text.retry,
                icon: 'refresh',
                busy: panel.refreshing,
                run: () => void retry(),
              }
            : undefined}
        />
      </div>
    {/if}
  </section>
  <section
    class="dashboard-section"
    class:held
    aria-labelledby="section-recent"
  >
    <SectionHeader
      id="section-recent"
      title={text.recent.heading}
      icon="clock"
      count={snapshot?.recents.length}
      unit={[text.recent.one, text.recent.many]}
    />
    {#if snapshot}
      <RecentList
        {snapshot}
        launching={panel.launching}
        onRestart={restart}
        {onEdit}
        devDrives={panel.devDrives.overview}
        onMove={(recent) => {
          const { folder, repo } = recent;
          const wsl = recent.env === 'docker';
          void onDevDrive({ project: { folder, repo }, recent, wsl });
        }}
        onOpenFolder={(path) => void panel.openFolder(path)}
        onCopyFolder={(path) => void panel.copyFolder(path)}
        onRemove={remove}
        {onInstall}
        onAgent={switchAgent}
        onProfile={switchProfile}
      />
    {/if}
  </section>
</div>
