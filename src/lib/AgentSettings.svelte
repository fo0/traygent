<script lang="ts">
  import { onDestroy } from 'svelte';
  import AgentDefaults from './AgentDefaults.svelte';
  import CloudEnvironments from './CloudEnvironments.svelte';
  import CopyField from './CopyField.svelte';
  import Icon from './Icon.svelte';
  import ProfileSettings from './ProfileSettings.svelte';
  import QuotaSettings from './QuotaSettings.svelte';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import {
    AGENT_ICONS,
    STATE_LABELS,
    agentStatus,
    catalogEntry,
    dockerLine,
    envStatus,
  } from './agents';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import { installNote } from './panel.svelte';
  import { hasQuota } from './quotaTypes';
  import type { ProfileActions } from './profileActions.svelte';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type {
    AgentId,
    CodexCloudEnvironment,
    ProbeState,
    Snapshot,
  } from './types';

  // „Agenten“: one agent at a time — what was detected, how to install it,
  // and its staged defaults.
  let {
    snapshot,
    quotas,
    draft,
    agent = $bindable(),
    listed,
    demo,
    profiles,
    onInstall,
    onFetchCloud,
  }: {
    snapshot: Snapshot;
    quotas: AgentQuotas;
    draft: SettingsDraft;
    agent: AgentId;
    /** The agents the picker offers, in catalog order (`listedAgents`). */
    listed: AgentId[];
    demo: boolean;
    /** „Profile“: sign-in and sync, both immediate. */
    profiles: ProfileActions;
    /**
     * Opens the install terminal; rejects on failure. Resolves true when the
     * dialog closes with it (the composer's install flow), so no note is due.
     */
    onInstall: (agent: AgentId) => Promise<boolean>;
    /** „Environments abrufen“: an immediate read; rejects in the app language. */
    onFetchCloud: () => Promise<CodexCloudEnvironment[]>;
  } = $props();

  const text = $derived(t().agentSettings.agent);
  const entry = $derived(catalogEntry(snapshot, agent));
  const local = $derived(agentStatus(snapshot, agent, 'local'));
  const docker = $derived.by(() => {
    const engine = envStatus(snapshot, 'docker');
    const status = agentStatus(snapshot, agent, 'docker');
    if (engine?.state !== 'ready')
      return { ...dockerLine(engine), detail: engine?.detail };
    const state: ProbeState = status?.state ?? 'unknown';
    return { text: STATE_LABELS[state], state, detail: status?.detail };
  });
  const localText = $derived(
    local?.state === 'ready'
      ? (local.version ?? text.ready)
      : local?.state === 'missing'
        ? text.notInstalled
        : STATE_LABELS[local?.state ?? 'unknown'],
  );
  /** One line each; the tooltip holds everything, also what is cut off. */
  const localTitle = $derived(
    [
      localText,
      local?.detail,
      local?.path,
      entry?.install.update && text.update(entry.install.update),
    ]
      .filter(Boolean)
      .join(' · '),
  );
  const dockerTitle = $derived(
    [docker.text, docker.detail].filter(Boolean).join(' · '),
  );
  const agents = $derived<Segment<AgentId>[]>(
    snapshot.catalog
      .filter((item) => listed.includes(item.id))
      .map((item) => {
        const state = agentStatus(snapshot, item.id, 'local')?.state;
        return {
          id: item.id,
          label: item.label,
          icon: AGENT_ICONS[item.id],
          dot: state ?? 'unknown',
          hint: text.localState(STATE_LABELS[state ?? 'unknown']),
        };
      }),
  );

  let installing = $state(false);
  /** An install was started: its note, built when shown, follows a language switch. */
  let installed = $state(false);
  const note = $derived(installed ? installNote(demo) : '');
  let failure = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(timer));
  async function install() {
    if (installing) return;
    installing = true;
    installed = false;
    failure = '';
    clearTimeout(timer);
    try {
      if (await onInstall(agent)) return;
      installed = true;
      timer = setTimeout(() => (installed = false), 3000);
    } catch (cause) {
      failure = errorMessage(cause);
    } finally {
      installing = false;
    }
  }
</script>

<Segmented
  name="settings-agent"
  label={text.picker}
  items={agents}
  value={agent}
  onChange={(id) => {
    agent = id;
    installed = false;
    failure = '';
  }}
/>
{#if entry}
  <!-- An agent without a quota source gets no switch and no preview. -->
  {#if hasQuota(entry.id)}<QuotaSettings {entry} {draft} {quotas} />{/if}
  <section class="settings-group" aria-label={entry.label}>
    <dl class="status-lines">
      <div>
        <dt><Icon name="monitor" size={13} />{text.local}</dt>
        <dd data-state={local?.state ?? 'unknown'} title={localTitle}>
          {localText}{#if local?.detail}<span class="status-detail">
              {` · ${local.detail}`}
            </span>{/if}
        </dd>
      </div>
      {#if draft.dockerInView}<div>
          <dt><Icon name="docker" size={13} />Docker</dt>
          <dd data-state={docker.state} title={dockerTitle}>
            {docker.text}{#if docker.detail}<span class="status-detail">
                {` · ${docker.detail}`}
              </span>{/if}
          </dd>
        </div>{/if}
    </dl>
  </section>
  <section class="settings-group" aria-labelledby="install-heading">
    <h3 id="install-heading">
      {text.install.heading}<span
        class="info-tip"
        role="img"
        aria-label={text.install.docs(entry.install.docsUrl)}
        title={entry.install.docsUrl}
      >
        <Icon name="info" size={13} />
      </span>
    </h3>
    <div class="install-row">
      <CopyField
        value={entry.install.command}
        label={text.install.command}
        copyLabel={text.install.copyCommand}
      />
      <button
        type="button"
        class="secondary-button compact"
        aria-disabled={installing ? 'true' : undefined}
        title={text.install.opensTerminal}
        onclick={() => void install()}
      >
        {installing ? text.install.opening : text.install.install}
      </button>
    </div>
    {#if entry.install.requires}<p class="field-help">
        {entry.install.requires}
      </p>{/if}
    {#if note}<p class="install-note" role="status">
        <Icon name="check" size={13} />{note}
      </p>{/if}
    {#if failure}<div class="alert danger" role="alert">
        <Icon name="warning" size={16} /><span>{failure}</span>
      </div>{/if}
  </section>
  <AgentDefaults {entry} {draft} />
  {#if entry.id === 'codex' && draft.cloudInView}<CloudEnvironments
      {draft}
      {demo}
      onFetch={onFetchCloud}
    />{/if}
  {#if entry.profiles}<ProfileSettings
      {entry}
      {snapshot}
      {draft}
      {demo}
      actions={profiles}
    />{/if}
{/if}
