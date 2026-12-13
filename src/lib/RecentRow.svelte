<script lang="ts">
  import AgentBadge from './AgentBadge.svelte';
  import Icon from './Icon.svelte';
  import RecentAgentSwitch from './RecentAgentSwitch.svelte';
  import RecentMeta from './RecentMeta.svelte';
  import RecentProfileSwitch from './RecentProfileSwitch.svelte';
  import {
    catalogEntry,
    choiceLabel,
    effortChoices,
    envInfo,
    folderName,
    parentPath,
    permissionChoice,
    sentOptions,
    shimStart,
    startState,
  } from './agents';
  import { landing } from './focus';
  import { t } from './i18n';
  import { handOffFocus } from './focusHandoff.svelte';
  import { closedPopup, menu, openingFocus, type MenuFocus } from './menu';
  import { cloudControls, cloudOptions, cloudStartProblem } from './cloudStart';
  import { rowAgents } from './rowAgent';
  import { rowCloudParts } from './rowCloud';
  import { rowProfiles } from './rowProfile';
  import { rowDetails, rowPorts } from './rowTitle';
  import {
    repeatClick,
    repeatKey,
    startRunning,
    startThrough,
  } from './rowStart';
  import type { AgentId, RecentSession, Snapshot } from './types';
  import { repoLabel } from './target';
  import { PROFILE_REMOVED_REASON } from './profiles';
  import { optionsProblem } from './validation';

  let {
    recent,
    shortcut,
    snapshot,
    now,
    profile,
    mark,
    profileRemoved,
    launching,
    onRestart,
    onEdit,
    onOpenFolder,
    onCopyFolder,
    onRemove,
    onInstall,
    onAgent,
    onProfile,
  }: {
    recent: RecentSession;
    /** Its Ctrl+digit start (1–9), 0 for none. */
    shortcut: number;
    snapshot: Snapshot;
    /** The shared minute clock, for the relative time. */
    now: number;
    /** The label of the row's profile, `''` for „Standard“. */
    profile: string;
    /** Its mark on the agent tile (issue 119). */
    mark: string;
    /**
     * Its stored profile is no longer listed: the start is blocked, never
     * sent with another profile (#61 in BACKLOG.md).
     */
    profileRemoved: boolean;
    /** A start runs; the row's start, edit and removal wait for it. */
    launching: boolean;
    /** Starts exactly these options again, as a new session. */
    onRestart: (recent: RecentSession) => void;
    /** „Bearbeiten …“: the options and ports the start sends. */
    onEdit: (recent: RecentSession) => void;
    onOpenFolder: (path: string) => void;
    /** „Pfad kopieren“: the folder path on the clipboard. */
    onCopyFolder: (path: string) => void;
    onRemove: (recent: RecentSession) => Promise<void>;
    onInstall: (agent: AgentId) => void;
    /** „Profil wechseln“ (issue 119): stores the row's profile at once. */
    onProfile: (recent: RecentSession, profile: string) => void;
    /** „Agent wechseln“: switches the row's agent at once without starting. */
    onAgent: (recent: RecentSession, agent: AgentId) => void;
  } = $props();
  const uid = $props.id();
  const text = $derived(t().dashboard);

  const entry = $derived(catalogEntry(snapshot, recent.agent));
  const label = $derived(entry?.label ?? recent.agent);
  const name = $derived(folderName(recent.folder));
  const parent = $derived(parentPath(recent.folder));
  const env = $derived(envInfo(recent.env));
  const repo = $derived(
    recent.repo ? text.row.repo(repoLabel(recent.repo)) : '',
  );
  const cloud = $derived(recent.env === 'cloud');
  /**
   * What a restart sends: an effort the model cannot use never shows, and a
   * cloud row (ADR-0018) sends what its agent takes there (`cloudOptions`).
   */
  const options = $derived(
    cloud
      ? cloudOptions(recent.agent, 'new', sentOptions(entry, recent.options))
      : sentOptions(entry, recent.options),
  );
  const permission = $derived(permissionChoice(entry, options.permission));
  /** Never hidden: a one-click restart names the arguments it passes. */
  const args = $derived(options.extraArgs.trim());
  const argsNote = $derived(args ? ` · ${text.row.args(args)}` : '');
  /** The ports a restart publishes, as the chip shows them (`rowTitle.ts`). */
  const ports = $derived(rowPorts(recent.ports));
  const shim = $derived(shimStart(snapshot, recent.agent, recent.env));
  const problem = $derived(
    cloud
      ? cloudStartProblem(
          recent.agent,
          recent.cloud,
          options.model,
          shim ? label : '',
        )
      : optionsProblem(recent, shim),
  );
  const start = $derived(startState(snapshot, recent));
  const agents = $derived(rowAgents(snapshot, recent, profile));
  const profiles = $derived(rowProfiles(snapshot, recent));
  const blockedBy = $derived(profileRemoved ? PROFILE_REMOVED_REASON : problem);
  const target = $derived(
    start.kind === 'ready' && blockedBy
      ? { kind: 'blocked' as const, reason: blockedBy }
      : start,
  );
  /**
   * The options as symbols (owner request, #17): a chosen model as its
   * letter badge, the thinking level as signal bars wherever the agent sends
   * one with this model, „Standard“ as dim bars.
   */
  const modelLabel = $derived(choiceLabel(entry?.models ?? [], options.model));
  const thinks = $derived(
    (!cloud || cloudControls(recent.agent, 'new').effort) &&
      effortChoices(entry, options.model).length > 0,
  );
  const effortLabel = $derived(
    choiceLabel(entry?.efforts ?? [], options.effort),
  );
  /** Everything the start passes, for its tooltip (`rowTitle.ts`). */
  const details = $derived(
    rowDetails({
      recent,
      options,
      repo,
      envLabel: env.label,
      profile,
      modelLabel,
      effortLabel,
      permissionLabel: permission.label,
      portsTitle: ports.title,
      args,
      cloud: cloud
        ? rowCloudParts(recent, snapshot.settings.codexCloud)
        : undefined,
    }),
  );
  const restartTitle = $derived(
    target.kind === 'install'
      ? text.row.notInstalled(label)
      : target.kind === 'blocked'
        ? target.reason
        : `${text.row.restart(label)}${shortcut ? ` (${text.ctrl}+${shortcut})` : ''} · ${details}`,
  );

  let open = $state(false);
  let up = $state(false);
  let initial = $state<MenuFocus>('first');
  let trigger = $state<HTMLButtonElement>();
  let starter = $state<HTMLButtonElement>();
  // Fixing a removed profile can remove the switch: ▶ takes its focus.
  handOffFocus(
    () => !!profiles,
    () => document.activeElement?.id === `${uid}-profile`,
    () => starter,
  );

  /** Height of the row menu's four items, for the direction it opens. */
  const MENU_HEIGHT = 163;
  /** Opens upwards when the menu would run past the bottom of the list. */
  function openMenu(focus: MenuFocus) {
    const bottom = trigger?.closest('.content')?.getBoundingClientRect().bottom;
    const below = trigger?.getBoundingClientRect().bottom ?? 0;
    up = bottom !== undefined && below + MENU_HEIGHT > bottom;
    initial = focus;
    open = true;
  }
  /**
   * One start per press: the rest of a multi-click never starts again, and
   * a press that only closed a popup (a row menu, the ports popover) never
   * starts at all.
   */
  function restart(event: MouseEvent) {
    if (closedPopup(event) || repeatClick(event) || launching) return;
    if (target.kind === 'install') onInstall(recent.agent);
    else if (target.kind === 'ready') onRestart(recent);
  }
  function choose(action: () => void) {
    open = false;
    trigger?.focus();
    action();
  }
  /** Focus moves to the neighbouring row first; the removed row is gone. */
  async function remove() {
    if (launching) return;
    // Focus leaves the menu first, so closing it never drops focus.
    trigger?.focus();
    open = false;
    const row = trigger?.closest('li');
    const next = (
      row?.nextElementSibling ?? row?.previousElementSibling
    )?.querySelector<HTMLElement>('.recent-more');
    await onRemove(recent);
    (next?.isConnected ? next : landing())?.focus();
  }
</script>

{#snippet profileSwitch()}{#if profiles}<RecentProfileSwitch
      id={`${uid}-profile`}
      {profiles}
      disabled={launching}
      onChange={(id) => onProfile(recent, id)}
    />{/if}{/snippet}

<li class="recent-row" data-recent-id={recent.id} use:startThrough={restart}>
  {#if agents}<RecentAgentSwitch
      id={`${uid}-agent`}
      agent={recent.agent}
      {agents}
      {profile}
      {mark}
      {profileRemoved}
      disabled={launching}
      onChange={(next) => onAgent(recent, next)}
    />{:else}<AgentBadge
      agent={recent.agent}
      {label}
      {profile}
      {mark}
      {profileRemoved}
    />{/if}
  <span class="recent-text">
    <span class="recent-name">{name}</span>{#if parent}<span
        class="recent-parent"
      >
        <bdi>{parent}</bdi>
      </span>{/if}
  </span>
  <RecentMeta
    args={!!args}
    {repo}
    {env}
    agentModel={!!recent.keepAgentModel}
    model={options.model}
    {modelLabel}
    {thinks}
    effort={options.effort}
    {effortLabel}
    portsText={ports.text}
    portsTitle={ports.title}
    exposed={ports.exposed}
    permission={cloud ? undefined : permission}
    lastStartedAt={recent.lastStartedAt}
    {now}
    profileSwitch={profiles ? profileSwitch : undefined}
  />
  <!-- „⋯“, then the start at the far right. The start's hit area covers the
       row (owner request, #17); „⋯“ and the menu sit above it. A held key or
       the second click of a double-click never starts again. -->
  <span class="recent-actions">
    <button
      bind:this={trigger}
      type="button"
      class="icon-button small recent-more"
      aria-label={text.row.actionsFor(name)}
      title={text.row.actions}
      aria-haspopup="menu"
      aria-expanded={open}
      onclick={() => (open ? (open = false) : openMenu('first'))}
      onkeydown={(event) => {
        const focus = openingFocus(event.key);
        if (!focus) return;
        event.preventDefault();
        openMenu(focus);
      }}
    >
      <Icon name="more" size={16} />
    </button>
    <button
      type="button"
      bind:this={starter}
      class="recent-start"
      aria-label={`${text.row.start(label, name)}${argsNote}`}
      aria-describedby={`${uid}-folder`}
      aria-keyshortcuts={shortcut ? `Control+${shortcut}` : undefined}
      title={restartTitle}
      aria-disabled={target.kind === 'blocked' || launching
        ? 'true'
        : undefined}
      onclick={restart}
      onkeydown={(event) => repeatKey(event) && event.preventDefault()}
    >
      <Icon name="play" size={12} />
    </button>
    <!-- The start's description: the folder alone. The long tooltip repeats
         what the row's labelled icons and the name already say. -->
    <span id={`${uid}-folder`} hidden>{recent.folder}</span>
    {#if open}
      <div
        class="menu row-menu"
        class:up
        role="menu"
        aria-label={text.row.actionsFor(name)}
        use:menu={{ trigger, initial, onClose: () => (open = false) }}
      >
        <button
          type="button"
          role="menuitem"
          class="menu-item"
          aria-disabled={launching ? 'true' : undefined}
          title={launching ? startRunning() : undefined}
          onclick={() => !launching && choose(() => onEdit(recent))}
        >
          <Icon name="edit" size={14} />{text.row.edit}
        </button>
        <button
          type="button"
          role="menuitem"
          class="menu-item"
          onclick={() => choose(() => onOpenFolder(recent.folder))}
        >
          <Icon name="external" size={14} />{text.row.openFolder}
        </button>
        <button
          type="button"
          role="menuitem"
          class="menu-item"
          onclick={() => choose(() => onCopyFolder(recent.folder))}
        >
          <Icon name="copy" size={14} />{text.row.copyPath}
        </button>
        <button
          type="button"
          role="menuitem"
          class="menu-item danger"
          aria-disabled={launching ? 'true' : undefined}
          title={launching ? startRunning() : undefined}
          onclick={() => void remove()}
        >
          <Icon name="trash" size={14} />{text.row.remove}
        </button>
      </div>
    {/if}
  </span>
</li>
