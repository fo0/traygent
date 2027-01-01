<script lang="ts">
  import AgentBadge from './AgentBadge.svelte';
  import Icon from './Icon.svelte';
  import type { MoveGoal } from './devDrive';
  import RecentAgentSwitch from './RecentAgentSwitch.svelte';
  import RecentMenu, { contextMenu } from './RecentMenu.svelte';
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
  import { t } from './i18n';
  import { handOffFocus } from './focusHandoff.svelte';
  import { closedPopup } from './menu';
  import { cloudControls, cloudOptions, cloudStartProblem } from './cloudStart';
  import { rowAgents } from './rowAgent';
  import { rowCloudParts } from './rowCloud';
  import { rowProfiles } from './rowProfile';
  import { rowDetails, rowPorts, startTitle } from './rowTitle';
  import { repeatClick, repeatKey, startOff, startThrough } from './rowStart';
  import type { AgentId, RecentSession, SessionMode, Snapshot } from './types';
  import { repoLabel } from './target';
  import { profileRemovedReason } from './profiles';
  import { optionsProblem } from './validation';

  let {
    recent,
    shortcut,
    digits,
    snapshot,
    now,
    profile,
    mark,
    profileRemoved,
    launching,
    onRestart,
    onEdit,
    moveTo,
    onMove,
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
    /** Shows that digit in place of the ▶ glyph (`ctrlHeld.ts`). */
    digits: boolean;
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
    /** Starts exactly these options again; `off` says why it cannot instead. */
    onRestart: (recent: RecentSession, mode: SessionMode, off: string) => void;
    /** „Bearbeiten …“: the options and ports the start sends. */
    onEdit: (recent: RecentSession) => void;
    /** Where it would be faster: „Auf Dev Drive …“ or „In WSL verschieben …“. */
    moveTo: MoveGoal | undefined;
    onMove: (recent: RecentSession) => void;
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
  const blockedBy = $derived(profileRemoved ? profileRemovedReason() : problem);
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
  /** „Fortsetzen“ is offered; a cloud row has no session in this folder. */
  const continues = $derived(!cloud && !!entry?.sessions.includes('continue'));
  /** Why the row itself cannot start; a start that runs is no such reason. */
  const off = $derived(startOff(target, label, false));
  const restartTitle = $derived(
    off || startTitle(label, shortcut, continues, details),
  );
  let actions = $state<RecentMenu>();
  let starter = $state<HTMLButtonElement>();
  // Fixing a removed profile can remove the switch: ▶ takes its focus.
  handOffFocus(
    () => !!profiles,
    () => document.activeElement?.id === `${uid}-profile`,
    () => starter,
  );

  /**
   * One start per press: the rest of a multi-click never starts again, and
   * a press that only closed a popup (a row menu, the ports popover) never
   * starts at all.
   */
  function launch(event: MouseEvent, session: SessionMode) {
    if (closedPopup(event) || repeatClick(event) || launching) return;
    if (target.kind === 'install') onInstall(recent.agent);
    else onRestart(recent, session, off);
  }
  /** Space clicks when it is let go: Shift held as it went down counts too. */
  let shifted = false;
  /** ▶ and the row: a new session, with Shift what „Fortsetzen“ does. */
  function restart(event: MouseEvent) {
    const shift = event.shiftKey || (!event.detail && shifted);
    launch(event, shift && continues ? 'continue' : 'new');
    shifted = false;
  }
  function startKey(event: KeyboardEvent) {
    if (repeatKey(event)) event.preventDefault();
    // A Space the list's search took (`rowKeys`) clicks nothing.
    else
      shifted = event.key === ' ' && event.shiftKey && !event.defaultPrevented;
  }
</script>

{#snippet profileSwitch()}{#if profiles}<RecentProfileSwitch
      id={`${uid}-profile`}
      {profiles}
      disabled={launching}
      onChange={(id) => onProfile(recent, id)}
    />{/if}{/snippet}

<li
  class="recent-row"
  data-recent-id={recent.id}
  use:startThrough={restart}
  use:contextMenu={(place) => actions?.openAt(place)}
>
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
    <RecentMenu
      bind:this={actions}
      {name}
      {launching}
      continueOff={startOff(target, label, launching)}
      onContinue={continues ? (event) => launch(event, 'continue') : undefined}
      onEdit={() => onEdit(recent)}
      {moveTo}
      onMove={() => onMove(recent)}
      onOpenFolder={() => onOpenFolder(recent.folder)}
      onCopyFolder={() => onCopyFolder(recent.folder)}
      onRemove={() => onRemove(recent)}
    />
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
      onkeydown={startKey}
      onblur={() => (shifted = false)}
    >
      {#if digits && shortcut}
        <span class="recent-digit" aria-hidden="true">{shortcut}</span>
      {:else}<Icon name="play" size={12} />{/if}
    </button>
    <!-- The start's description: why it is off, the folder, and a port the
         network reaches, which a narrow row shows by colour alone. The rest of
         the tooltip is in the labelled icons and the name. -->
    <span id={`${uid}-folder`} hidden>
      {off && `${off} · `}{recent.folder}{ports.exposed
        ? ` · ${ports.title}`
        : ''}
    </span>
  </span>
</li>
