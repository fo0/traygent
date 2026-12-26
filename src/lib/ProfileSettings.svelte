<script lang="ts">
  import { onDestroy } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import ProfileGlyph from './ProfileGlyph.svelte';
  import ProfileRow from './ProfileRow.svelte';
  import ProfileShareFields from './ProfileShareFields.svelte';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import { debugHint, type ProfileActions } from './profileActions.svelte';
  import { profileMarkText } from './profileMarks';
  import {
    DEFAULT_PROFILE,
    agentProfiles,
    profileFolder,
    profileId,
    renameProblem,
    standardLabel,
  } from './profiles';
  import type { TileChoice } from './profileRow';
  import { MAX_QUOTA_PROFILES, quotaReadOn } from './quotaTypes';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { AgentCatalogEntry, Snapshot } from './types';

  // „Profile“ of one agent (#33, #37, #41): adding a profile saves it at
  // once, so it signs in right away; the default, removals and renames are
  // staged with „Speichern“; „Anmelden“ and „Jetzt synchronisieren“ act at
  // once. A hidden sign-in runs in `actions`, so closing the dialog keeps it.
  let {
    entry,
    snapshot,
    draft,
    demo,
    actions,
  }: {
    entry: AgentCatalogEntry;
    snapshot: Snapshot;
    draft: SettingsDraft;
    demo: boolean;
    actions: ProfileActions;
  } = $props();

  const text = $derived(t().agentSettings.profileSettings);
  const agent = $derived(entry.id);
  const statuses = $derived(agentProfiles(snapshot, agent));
  const extra = $derived(draft.value.profiles[agent] ?? []);
  const rows = $derived([
    { id: DEFAULT_PROFILE, label: standardLabel() },
    ...extra,
  ]);
  /** The quota tile's profiles (#94): a choice only while read and with two. */
  const tiled = $derived(
    quotaReadOn(draft.value, agent) && rows.length > 1
      ? draft.quotaProfiles(agent)
      : null,
  );
  const tile = (id: string): TileChoice | undefined =>
    tiled
      ? {
          on: tiled.includes(id),
          start: id === (draft.value.agentProfile[agent] ?? DEFAULT_PROFILE),
          full: tiled.length >= MAX_QUOTA_PROFILES,
        }
      : undefined;
  /** Invalid renames, each named as its row shows it. */
  const renames = $derived(
    extra.flatMap((item, index) => {
      const why = renameProblem(extra, index);
      const saved = statuses.find((status) => status.id === item.id);
      return why
        ? [
            {
              id: item.id,
              text: `${item.label || saved?.label || item.id}: ${why}`,
            },
          ]
        : [];
    }),
  );
  // An open row shows its rename problem itself; a closed one's shows here,
  // so a blocked „Speichern“ always has a visible reason.
  const problem = $derived(
    renames.find((rename) => rename.id !== opened)?.text ??
      (renames.length ? '' : draft.problem(`agents.${agent}.profiles`)),
  );

  let name = $state('');
  /** Why the typed name was not added; cleared on every keystroke. */
  let typed = $state('');
  /** The one profile whose details are open. */
  let opened = $state('');
  let busy = $state(false);
  /** This dialog's sync, or one started before it was opened again. */
  const syncing = $derived(busy || actions.syncing);
  /** The success note, built when shown: it follows a language switch. */
  let note = $state<() => string>(() => '');
  let failure = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(timer));

  /** A success note that goes away after 3 s (UX rule 7). */
  function done(text: () => string) {
    note = text;
    clearTimeout(timer);
    timer = setTimeout(() => (note = () => ''), 3000);
  }
  /** The failed sign-in of this agent, kept by the panel. */
  const loginFailure = $derived(
    actions.failure?.agent === agent ? actions.failure : null,
  );
  /** „<Name>: <reason>“, like a rename problem. */
  const loginText = $derived.by(() => {
    if (!loginFailure) return '';
    const row = rows.find((item) => item.id === loginFailure.profile);
    const saved = statuses.find((item) => item.id === loginFailure.profile);
    const name = row?.label || saved?.label || loginFailure.profile;
    return `${name}: ${loginFailure.text}`;
  });
  async function act(run: () => Promise<unknown>, text: () => string) {
    if (busy) return;
    busy = true;
    note = () => '';
    failure = '';
    actions.failure = null;
    try {
      if ((await run()) !== false) done(text);
    } catch (cause) {
      failure = errorMessage(cause);
    } finally {
      busy = false;
    }
  }
  /** Signs a profile in; success notes go away, a failure stays inline. */
  async function login(id: string) {
    note = () => '';
    failure = '';
    const result = await actions.login(agent, id);
    if (result === 'signedIn')
      done(() => (demo ? text.signedInDemo : text.signedIn));
    else if (result === 'opened')
      done(() => (demo ? text.demoNoTerminal : text.loginOpened));
  }
  /** Saves the typed profile at once; a refusal keeps the name typed. */
  async function add() {
    if (!name.trim() || draft.busy) return;
    actions.failure = null;
    const result = await draft.addProfile(agent, name, actions.save);
    if (result === null) return;
    typed = result;
    if (!result) name = '';
  }
</script>

<section class="settings-group profiles" aria-labelledby="profiles-heading">
  <!-- The immediate sync sits level with the heading, not in a row of its own. -->
  <div class="profiles-head">
    <h3 id="profiles-heading">
      {text.heading}<span
        class="info-tip"
        role="img"
        aria-label={text.help}
        title={text.help}
      >
        <Icon name="info" size={13} />
      </span>
    </h3>
    <!-- Off via aria-disabled: it keeps focus while the sync runs. --><button
      type="button"
      class="text-button profile-sync"
      class:spinning={syncing}
      title={text.syncAuto}
      aria-disabled={syncing ? 'true' : undefined}
      aria-busy={syncing ? 'true' : undefined}
      onclick={() =>
        void act(
          () => actions.sync(),
          () => (demo ? text.syncedDemo : text.synced),
        )}
    >
      <Icon name="refresh" size={13} />{text.syncNow}
    </button>
  </div>
  <div class="field-grid">
    <label for="profile-default">{text.defaultProfile}</label>
    <Dropdown
      id="profile-default"
      label={text.defaultProfile}
      variant="field"
      items={rows.map(({ id, label, icon }) => ({
        id,
        label,
        mark: profileMarkText({ label, icon }),
      }))}
      value={draft.value.agentProfile[agent] ?? DEFAULT_PROFILE}
      onChange={(id) => (draft.value.agentProfile[agent] = id)}
    >
      {#snippet itemLead(item)}<ProfileGlyph
          id={item.id}
          mark={item.mark ?? ''}
        />{/snippet}
    </Dropdown>
  </div>
  <ul class="profile-list" aria-label={text.heading}>
    {#each rows as row (row.id)}
      <ProfileRow
        {agent}
        id={row.id}
        {draft}
        status={statuses.find((item) => item.id === row.id)}
        {statuses}
        open={opened === row.id}
        {busy}
        running={actions.running(agent, row.id)}
        cancellable={actions.cancellable(agent, row.id)}
        tile={tile(row.id)}
        onTile={(show) => draft.setQuotaProfile(agent, row.id, show)}
        onToggle={() => (opened = opened === row.id ? '' : row.id)}
        onLogin={() => void login(row.id)}
        onCancel={() => void actions.cancel(agent, row.id)}
      />
    {/each}
  </ul>
  <div class="port-add profile-add">
    <input
      bind:value={name}
      class="text-field"
      type="text"
      aria-label={text.newProfile}
      placeholder={text.newProfile}
      title={name.trim()
        ? profileFolder(agent, profileId(name))
        : text.nameExample}
      spellcheck="false"
      autocomplete="off"
      readonly={draft.adding}
      aria-busy={draft.adding ? 'true' : undefined}
      aria-invalid={typed ? 'true' : undefined}
      aria-describedby={typed || problem ? 'profile-error' : undefined}
      oninput={() => (typed = '')}
      onkeydown={(event) => {
        if (event.key !== 'Enter') return;
        event.preventDefault();
        event.stopPropagation();
        void add();
      }}
    /><button
      type="button"
      class="icon-button small"
      class:spinning={draft.adding}
      aria-label={draft.adding ? text.adding : text.add}
      aria-disabled={draft.busy ? 'true' : undefined}
      title={draft.adding ? text.addingTitle : t().agentSettings.addEnter}
      onclick={() => void add()}
    >
      <Icon name={draft.adding ? 'refresh' : 'plus'} size={14} />
    </button>
  </div>
  {#if typed || problem}<p id="profile-error" class="field-error" role="alert">
      {typed || problem}
    </p>{/if}
  <!-- Nothing to share with before a second profile exists. -->
  {#if draft.value.profiles[agent]?.length}<ProfileShareFields
      {agent}
      {draft}
    />{/if}
  {#if note()}<p class="install-note" role="status">
      <Icon name="check" size={13} />{note()}
    </p>{/if}
  {#if failure}<div class="alert danger" role="alert">
      <Icon name="warning" size={16} /><span>{failure}</span>
    </div>{:else if loginFailure}<div
      class="alert danger"
      role="alert"
      title={loginFailure.hint ? debugHint() : undefined}
    >
      <Icon name="warning" size={16} /><span>{loginText}</span>
    </div>{/if}
</section>
