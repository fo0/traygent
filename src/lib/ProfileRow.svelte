<script lang="ts">
  import { tick, untrack } from 'svelte';
  import CopyField from './CopyField.svelte';
  import Icon from './Icon.svelte';
  import ProfileGlyph from './ProfileGlyph.svelte';
  import { dateTime } from './format';
  import { t } from './i18n';
  import {
    planLabel,
    rowAccount,
    tileFixed,
    tileHint,
    type TileChoice,
  } from './profileRow';
  import {
    iconProblem,
    profileInitial,
    profileMarkText,
    stageIcon,
  } from './profileMarks';
  import { repeatClick, repeatKey } from './rowStart';
  import { profileFolder, renameProblem, standardLabel } from './profiles';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { AgentId, ProfileStatus } from './types';

  // One profile in Settings → Agenten → „Profile“ (#37, #41, #43): a single
  // line — mark, name, sign-in dot, account (or organization, when another
  // row has the same account), warning, „Anmelden“ while signed out, the
  // staged „Im Tile zeigen“ (#94), remove — that opens in place to its
  // details with „Neu anmelden“. A pending sign-in turns the same button
  // into its cancel; when it leaves a signed-in row the focus moves to the
  // details toggle. An extra profile's name is a staged rename and its
  // „Kürzel“ (issue 119) a staged mark; id and folder stay.
  let {
    agent,
    id,
    draft,
    status,
    statuses,
    open,
    busy,
    running,
    cancellable,
    tile,
    onToggle,
    onLogin,
    onCancel,
    onTile,
  }: {
    agent: AgentId;
    id: string;
    draft: SettingsDraft;
    /** Undefined until the snapshot lists the profile. */
    status: ProfileStatus | undefined;
    /** Every profile of the agent, to tell same-account rows apart. */
    statuses: readonly ProfileStatus[];
    open: boolean;
    /** An immediate action of the block runs. */
    busy: boolean;
    /** Its sign-in is pending. */
    running: boolean;
    /** The pending sign-in runs hidden: the button cancels it. */
    cancellable: boolean;
    /** Its place in the quota tile (#94); absent while there is no choice. */
    tile?: TileChoice | undefined;
    onToggle: () => void;
    onLogin: () => void;
    onCancel: () => void;
    onTile?: (show: boolean) => void;
  } = $props();

  const text = $derived(t().agentSettings.profileRow);
  const shared = $derived(t().agentSettings);
  /** Staged: one more read per shown profile, the start profile always. */
  const tileTitle = $derived(tile ? tileHint(tile) : '');
  const tileLocked = $derived(!!tile && tileFixed(tile));

  const list = $derived(draft.value.profiles[agent] ?? []);
  /** Its place in the staged list; -1 for „Standard“. */
  const index = $derived(list.findIndex((item) => item.id === id));
  const label = $derived(list[index]?.label ?? standardLabel());
  const shown = $derived(label || status?.label || id);
  const problem = $derived(index < 0 ? '' : renameProblem(list, index));
  /** Name and mark each show their own problem under their field. */
  const nameError = $derived(renameProblem(list, index, false));
  const iconError = $derived(iconProblem(list[index]?.icon ?? ''));
  const mark = $derived(profileMarkText(list[index] ?? { label: shown }));
  const row = $derived(rowAccount(status, statuses));
  /** The detail shows the account itself, never the organization. */
  const account = $derived(
    status?.signedIn ? (status.account ?? text.signedIn) : row.text,
  );
  const blocked = $derived(!status || busy);
  /** „Anmelden“ while signed out, its cancel while a sign-in is pending. */
  const acting = $derived(running || !status?.signedIn);
  /** A hidden sign-in: the button is its cancel. With „Debug“ it only waits. */
  const cancel = $derived(running && cancellable);

  /**
   * The second click of a multi-click and a held key never act again: they
   * would cancel the sign-in their first press just started (`rowStart.ts`).
   */
  function press(event: MouseEvent) {
    if (repeatClick(event)) return;
    if (cancel) onCancel();
    else if (!running && !blocked) onLogin();
  }
  let toggle: HTMLButtonElement | undefined = $state();
  let action: HTMLButtonElement | undefined = $state();
  /** The action button had the focus right before it left the row. */
  let refocus = false;
  $effect.pre(() => {
    if (acting) return;
    refocus = untrack(() => !!action && document.activeElement === action);
  });
  $effect(() => {
    if (acting || !refocus) return;
    refocus = false;
    // Never leave the focus on <body>: the row's toggle takes it.
    void tick().then(() => toggle?.focus());
  });
  const detail = $derived(`profile-detail-${agent}-${id}`);
  /** What was typed; the staged label and mark are trimmed copies. */
  let typedName = $state(untrack(() => label));
  let iconText = $state(untrack(() => list[index]?.icon ?? ''));

  /**
   * Focus moves to the next row's remove (the previous row's, or its details
   * toggle on „Standard“) first; the removed row is gone.
   */
  function remove() {
    const row = toggle?.closest('li');
    const next = row?.nextElementSibling ?? row?.previousElementSibling;
    (
      next?.querySelector<HTMLElement>('.profile-remove') ??
      next?.querySelector<HTMLElement>('.profile-toggle')
    )?.focus();
    draft.removeProfile(agent, id);
  }

  function rename(value: string) {
    typedName = value;
    const item = list[index];
    if (item) item.label = value.trim();
  }
  function setIcon(value: string) {
    iconText = value;
    const item = list[index];
    if (item) stageIcon(item, value);
  }
</script>

<li data-open={open ? 'true' : undefined}>
  <div class="profile-row">
    <button
      type="button"
      class="profile-toggle"
      aria-expanded={open}
      aria-controls={open ? detail : undefined}
      aria-label={text.detailsOf(shown)}
      aria-describedby={problem ? `${detail}-why` : undefined}
      title={problem || (open ? text.closeDetails : text.details)}
      bind:this={toggle}
      onclick={onToggle}
    >
      <Icon name="down" size={12} /><span class="profile-glyph">
        <ProfileGlyph {id} {mark} />
      </span><span
        class="profile-name"
        data-invalid={problem ? 'true' : undefined}
      >
        {shown}
      </span>{#if problem}<span id={`${detail}-why`} class="sr-only">
          {problem}
        </span>{/if}
    </button>
    {#if status}<span
        class="profile-dot"
        data-in={status.signedIn ? 'true' : undefined}
        role={status.signedIn ? 'img' : undefined}
        aria-label={status.signedIn ? text.signedIn : undefined}
        aria-hidden={status.signedIn ? undefined : 'true'}
        title={status.signedIn ? text.signedIn : text.signedOut}
      ></span>{/if}
    <span
      class="profile-account"
      data-out={row.out ? 'true' : undefined}
      title={row.title}
    >
      {row.text}
    </span>
    {#if status?.syncError}<span
        class="profile-warn"
        role="img"
        aria-label={text.syncFailed(status.syncError)}
        title={status.syncError}
      >
        <Icon name="warning" size={13} />
      </span>{/if}
    {#if acting}<!-- One element for both states, so the focus stays. --><button
        type="button"
        class={running
          ? 'icon-button small spinning profile-login'
          : 'text-button profile-login'}
        aria-label={cancel ? text.cancelSignIn(shown) : text.signInNamed(shown)}
        aria-busy={running ? 'true' : undefined}
        aria-disabled={(running && !cancel) || (!running && blocked)
          ? 'true'
          : undefined}
        title={cancel ? text.signingIn : text.inBrowser}
        bind:this={action}
        onclick={press}
        onkeydown={(event) => repeatKey(event) && event.preventDefault()}
      >
        {#if running}<Icon name="refresh" size={14} />{:else}{text.signIn}{/if}
      </button>{/if}
    {#if tile}<button
        type="button"
        class="icon-button small profile-tile"
        aria-label={text.showInTile(shown)}
        aria-pressed={tile.on}
        aria-disabled={tileLocked ? 'true' : undefined}
        title={tileTitle}
        onclick={() => !tileLocked && onTile?.(!tile.on)}
      >
        <Icon name="gauge" size={14} />
      </button>{/if}
    {#if index < 0}<span class="profile-slot" aria-hidden="true"
      ></span>{:else}<button
        type="button"
        class="icon-button small profile-remove"
        aria-label={shared.removeNamed(shown)}
        title={shared.remove}
        onclick={remove}
      >
        <Icon name="trash" size={14} />
      </button>{/if}
  </div>
  {#if open}<div id={detail} class="field-grid profile-detail">
      {#if index < 0}<span class="field-label">{text.name}</span><span
          class="profile-value"
        >
          {label}
        </span>{:else}<label for={`${detail}-name`}>{text.name}</label>
        <div class="field-cell">
          <input
            id={`${detail}-name`}
            class="text-field"
            type="text"
            spellcheck="false"
            autocomplete="off"
            title={text.keepsFolder}
            aria-invalid={nameError ? 'true' : undefined}
            aria-describedby={nameError ? `${detail}-error` : undefined}
            value={typedName}
            oninput={(event) => rename(event.currentTarget.value)}
          />
          {#if nameError}<p id={`${detail}-error`} class="field-error">
              {nameError}
            </p>{/if}
        </div>
        <label for={`${detail}-icon`}>{text.mark}</label>
        <div class="field-cell">
          <input
            id={`${detail}-icon`}
            class="text-field profile-icon-field"
            type="text"
            spellcheck="false"
            autocomplete="off"
            placeholder={profileInitial(label)}
            title={text.markHint}
            aria-invalid={iconError ? 'true' : undefined}
            aria-describedby={iconError ? `${detail}-icon-error` : undefined}
            value={iconText}
            oninput={(event) => setIcon(event.currentTarget.value)}
          />
          {#if iconError}<p id={`${detail}-icon-error`} class="field-error">
              {iconError}
            </p>{/if}
        </div>{/if}
      <span class="field-label">{text.account}</span><span
        class="profile-value profile-account-value"
        data-out={status?.signedIn ? undefined : 'true'}
      >
        <span>{account}</span>{#if status?.signedIn}<button
            type="button"
            class="text-button"
            aria-label={text.signInAgainNamed(shown)}
            aria-disabled={blocked || running ? 'true' : undefined}
            title={text.inBrowser}
            onclick={() => !blocked && !running && onLogin()}
          >
            {text.signInAgain}
          </button>{/if}
      </span>
      {#if status?.organization}<span class="field-label">
          {text.organization}
        </span><span class="profile-value">{status.organization}</span>{/if}
      {#if status?.signedIn && status.plan}<span class="field-label">
          {text.plan}
        </span><span class="profile-value">{planLabel(status.plan)}</span>{/if}
      <span class="field-label">{text.folder}</span><CopyField
        value={status?.dir || profileFolder(agent, id)}
        label={text.folderOf(shown)}
      />
      {#if status?.syncedAt}<span class="field-label">
          {text.syncedAt}
        </span><span class="profile-value">
          {dateTime(status.syncedAt)}
        </span>{/if}
      {#if status?.syncError}<span class="field-label">{text.sync}</span><span
          class="profile-value"
          data-warn="true"
        >
          {status.syncError}
        </span>{/if}
    </div>{/if}
</li>
