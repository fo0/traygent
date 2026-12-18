<script lang="ts">
  import { repoLabel } from './target';
  import { onDestroy, untrack } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import OptionFields from './OptionFields.svelte';
  import PortPicker from './PortPicker.svelte';
  import ProfileGlyph from './ProfileGlyph.svelte';
  import RecentCloudFields from './RecentCloudFields.svelte';
  import Segmented from './Segmented.svelte';
  import {
    AGENT_ICONS,
    catalogEntry,
    effortProblem,
    envInfo,
    folderName,
    sentOptions,
    shimStart,
  } from './agents';
  import type { RecentEdit } from './bridgeTypes';
  import {
    cloudControls,
    cloudInputs,
    cloudOptions,
    cloudStartProblem,
  } from './cloudStart';
  import { errorMessage } from './format';
  import { t } from './i18n';
  import { normalizePorts } from './ports';
  import { DEFAULT_PROFILE, recentProfileItems } from './profiles';
  import {
    editAgentChoices,
    editEnvChoices,
    modelModes,
    resolvedEditProfile,
    type ModelMode,
  } from './recentEdit';
  import { isSaveShortcut } from './shortcuts';
  import type {
    AgentId,
    EnvId,
    LaunchOptions,
    RecentSession,
    Snapshot,
  } from './types';
  import {
    argsProblem,
    launchPortsProblem,
    modelProblem,
    shimArgsProblem,
  } from './validation';

  // „Bearbeiten …“ of a „Workspaces“ row: agent, environment, options, ports
  // and Docker socket (Docker), profile (when supported) and „Modell & Denken“
  // mode its ▶ sends. A cloud row (ADR-0018) edits its prompt and what its
  // agent takes there (`cloudControls`: Claude Code model, thinking and
  // profile; Codex environment and model), never its environment. Staged like
  // the settings; „Speichern“ stores them without a start.
  let {
    snapshot,
    recent,
    returnFocus,
    onOpenFolder,
    onSave,
    onClose,
  }: {
    snapshot: Snapshot;
    recent: RecentSession;
    returnFocus?: () => HTMLElement | null | undefined;
    onOpenFolder: (path: string) => void;
    /** Rejects with the app-language message; the dialog then stays open. */
    onSave: (...edit: RecentEdit) => Promise<void>;
    onClose: () => void;
  } = $props();

  const text = $derived(t().dashboard);
  let agent = $state<AgentId>(untrack(() => recent.agent));
  let env = $state<EnvId>(untrack(() => recent.env));
  const agentChoices = $derived(editAgentChoices(snapshot, recent.agent, env));
  const envChoices = $derived(editEnvChoices(snapshot, agent, recent.env));
  const entry = $derived(catalogEntry(snapshot, agent));
  const originalEntry = $derived(catalogEntry(snapshot, recent.agent));
  const docker = $derived(env === 'docker');
  const cloud = $derived(env === 'cloud');
  let prompt = $state(untrack(() => recent.cloud?.prompt ?? ''));
  let cloudEnv = $state(untrack(() => recent.cloud?.environment ?? ''));
  /** The option rows a cloud row shows (`OptionFields` → `parts`). */
  const cloudParts = $derived.by(() => {
    const shown = cloudControls(agent, 'new');
    if (shown.effort) return 'thinking' as const;
    return shown.model ? ('model' as const) : ('none' as const);
  });
  let options = $state<LaunchOptions>(untrack(() => ({ ...recent.options })));
  let ports = $state<string[]>(untrack(() => [...recent.ports]));
  let socket = $state(untrack(() => !!recent.dockerSocket));
  let dockerInit = untrack(() => recent.env === 'docker');
  /** „Standard“ first; `[]` when the entry has no profile to choose. */
  const profiles = $derived(
    recentProfileItems(
      snapshot,
      agent,
      env,
      agent === recent.agent ? recent.profile : undefined,
    ),
  );
  /** A profile no longer listed shows (and saves) as „Standard“. */
  let profile = $state(
    untrack(() => {
      const stored = recent.profile;
      return profiles.some((item) => item.id === stored) && stored
        ? stored
        : DEFAULT_PROFILE;
    }),
  );

  function selectAgent(nextAgent: AgentId) {
    if (nextAgent === agent) return;
    agent = nextAgent;
    options =
      nextAgent === recent.agent
        ? { ...recent.options }
        : { ...snapshot.settings.agents[nextAgent] };
    profile = resolvedEditProfile(snapshot, recent, nextAgent, env);
  }

  function selectEnv(nextEnv: EnvId) {
    if (nextEnv === env) return;
    env = nextEnv;
    if (nextEnv === 'docker' && !dockerInit) {
      dockerInit = true;
      if (!ports.length) ports = [...snapshot.settings.docker.ports];
      socket = snapshot.settings.docker.socket;
    }
    const items = recentProfileItems(
      snapshot,
      agent,
      nextEnv,
      agent === recent.agent ? recent.profile : undefined,
    );
    if (!items.some((item) => item.id === profile))
      profile = resolvedEditProfile(snapshot, recent, agent, nextEnv);
  }

  let mode = $state<ModelMode>(
    untrack(() => (recent.keepAgentModel ? 'agent' : 'traygent')),
  );
  const keepAgentModel = $derived(mode === 'agent');
  let error = $state('');
  let saving = $state(false);
  let alive = true;
  onDestroy(() => (alive = false));

  const model = $derived(modelProblem(options.model, agent));
  /** As the row's ▶ checks them: an npm `.cmd` shim re-parses the arguments. */
  const args = $derived(
    argsProblem(options.extraArgs) ||
      (shimStart(snapshot, agent, env)
        ? shimArgsProblem(options.extraArgs)
        : ''),
  );
  const effort = $derived(effortProblem(entry, options));
  const portsProblem = $derived(
    launchPortsProblem({ env, ports: docker ? ports : [] }),
  );
  const shimLabel = $derived(
    shimStart(snapshot, agent, env) ? (entry?.label ?? agent) : '',
  );
  const sentCloud = $derived(
    cloudInputs(agent, env, { prompt, environment: cloudEnv }),
  );
  /** As a cloud row's ▶ checks them; empty outside Cloud. */
  const cloudProblem = $derived(
    cloud ? cloudStartProblem(agent, sentCloud, options.model, shimLabel) : '',
  );
  /** A thinking level counts where the row sends one. */
  const effortSent = $derived(!cloud || cloudParts === 'thinking');
  const invalid = $derived(
    cloud
      ? !!(cloudProblem || (effortSent && effort))
      : !!(model || args || effort || portsProblem),
  );
  /** What „Speichern“ would store, compared with what the row has. */
  const next = $derived({
    agent,
    env,
    options: cloud
      ? cloudOptions(agent, 'new', sentOptions(entry, options))
      : sentOptions(entry, options),
    ports: docker ? normalizePorts(ports) : [],
    profile:
      profiles.length && profile !== DEFAULT_PROFILE ? profile : undefined,
    keepAgentModel: keepAgentModel && !cloud,
    dockerSocket: docker && socket,
    cloud: sentCloud,
  });
  const dirty = $derived(
    JSON.stringify(next) !==
      JSON.stringify({
        agent: recent.agent,
        env: recent.env,
        options: sentOptions(originalEntry, recent.options),
        ports: recent.ports,
        profile: recent.profile,
        keepAgentModel: !!recent.keepAgentModel,
        dockerSocket: !!recent.dockerSocket,
        cloud: cloudInputs(recent.agent, recent.env, recent.cloud),
      }),
  );
  const blocked = $derived(!dirty || saving || invalid);

  async function save() {
    if (blocked) return;
    saving = true;
    error = '';
    try {
      await onSave(
        next.agent,
        next.env,
        $state.snapshot(next.options),
        [...next.ports],
        next.profile,
        next.keepAgentModel,
        next.dockerSocket,
        next.cloud && { ...next.cloud },
      );
      if (alive) onClose();
    } catch (cause) {
      if (alive) error = errorMessage(cause);
    } finally {
      if (alive) saving = false;
    }
  }
  /** Ctrl+S saves like „Speichern“; never the webview's own save. */
  function saveKey(event: KeyboardEvent) {
    if (!isSaveShortcut(event) || event.isComposing) return;
    event.preventDefault();
    if (!event.repeat) void save();
  }
</script>

<svelte:window onkeydown={saveKey} />

<Modal
  title={folderName(recent.folder)}
  eyebrow={`${(entry?.label ?? agent).toUpperCase()} · ${envInfo(env).label.toUpperCase()}`}
  {returnFocus}
  closeDisabled={saving}
  {dirty}
  onClose={() => !saving && onClose()}
>
  <form
    novalidate
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <div class="modal-body">
      {#if entry}
        <OptionFields
          {entry}
          {options}
          onChange={(patch) => Object.assign(options, patch)}
          prefix="recent"
          modelProblem={model}
          argsProblem={args}
          modelOff={keepAgentModel && !cloud ? text.row.agentModel : ''}
          parts={cloud ? cloudParts : 'all'}
        >
          {#snippet lead()}
            {#if cloud && recent.repo}
              <!-- The session runs for the repository; the folder is only its clone. -->
              <span class="field-label">Repository</span>
              <span
                class="field-cell recent-folder-path mono"
                title={repoLabel(recent.repo)}
              >
                <bdi>{repoLabel(recent.repo)}</bdi>
              </span>
            {/if}
            <span class="field-label" aria-hidden="true">
              {text.edit.folder}
            </span>
            <div class="field-cell recent-folder-row">
              <span class="recent-folder-path mono" title={recent.folder}>
                <bdi>{recent.folder}</bdi>
              </span>
              <button
                type="button"
                class="icon-button small"
                aria-label={text.row.openFolder}
                title={text.edit.openFolder(recent.folder)}
                onclick={() => onOpenFolder(recent.folder)}
              >
                <Icon name="external" size={14} />
              </button>
            </div>
            {#if envChoices.length > 1}
              <span class="field-label" aria-hidden="true">
                {text.edit.environment}
              </span>
              <Segmented
                name="recent-env"
                label={text.edit.environment}
                items={envChoices}
                value={env}
                onChange={selectEnv}
              />
            {/if}
            {#if agentChoices.length > 1}
              <label for="recent-agent">Agent</label>
              <div class="field-cell">
                <Dropdown
                  id="recent-agent"
                  label="Agent"
                  items={agentChoices}
                  value={agent}
                  onChange={(id) => selectAgent(id as AgentId)}
                  variant="field"
                >
                  {#snippet lead()}<Icon
                      name={AGENT_ICONS[agent]}
                      size={14}
                    />{/snippet}{#snippet itemLead(item)}<Icon
                      name={AGENT_ICONS[item.id as AgentId]}
                      size={14}
                    />{/snippet}
                </Dropdown>
              </div>
            {/if}
            {#if cloud}
              <RecentCloudFields
                {agent}
                codexCloud={snapshot.settings.codexCloud}
                bind:prompt
                bind:environment={cloudEnv}
                {shimLabel}
                problem={cloudProblem === model ? '' : cloudProblem}
              />
            {:else}
              <span class="field-label" aria-hidden="true">
                {text.edit.modelMode}
              </span>
              <Segmented
                name="recent-model-mode"
                label={text.edit.modelMode}
                items={modelModes()}
                value={mode}
                onChange={(value) => (mode = value)}
              />
            {/if}
          {/snippet}
          {#if profiles.length}
            <label for="recent-profile">{text.row.profileLabel}</label>
            <div class="field-cell">
              <Dropdown
                id="recent-profile"
                label={text.row.profileLabel}
                items={profiles}
                value={profile}
                onChange={(id) => (profile = id)}
                variant="field"
              >
                {#snippet itemLead(item)}<ProfileGlyph
                    id={item.id}
                    mark={item.mark ?? ''}
                  />{/snippet}
              </Dropdown>
            </div>
          {/if}
          {#if docker}
            <span class="field-label" aria-hidden="true">Ports</span>
            <PortPicker
              id="recent-ports"
              label="Ports"
              presets={snapshot.portPresets}
              value={ports}
              onChange={(value) => (ports = value)}
            />
          {/if}
        </OptionFields>
      {/if}
      {#if docker}
        <label class="switch-row" title={text.edit.socketTitle}>
          <input type="checkbox" class="switch-input" bind:checked={socket} />
          <span class="switch" aria-hidden="true"></span>
          <span>{text.edit.socket}</span>
        </label>
      {/if}
    </div>
    {#if error || (effort && effortSent)}<div
        class="dialog-alert danger"
        role="alert"
      >
        {error || effort}
      </div>{/if}
    <div class="modal-actions">
      <button
        type="button"
        class="secondary-button"
        disabled={saving}
        onclick={() => onClose()}
      >
        {t().common.cancel}
      </button><!-- Off via aria-disabled: it keeps focus while saving. --><button
        type="submit"
        class="primary-button"
        aria-disabled={blocked ? 'true' : undefined}
        aria-keyshortcuts="Control+S"
        title={invalid
          ? text.edit.invalid
          : dirty || saving
            ? `${t().common.save} (${text.ctrl}+S)`
            : text.edit.unchanged}
      >
        {saving ? text.edit.saving : t().common.save}
      </button>
    </div>
  </form>
</Modal>
