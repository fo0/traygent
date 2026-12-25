<script lang="ts">
  import PortPicker from './PortPicker.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import Icon from './Icon.svelte';
  import { AGENT_ICONS, ENVIRONMENTS, soonText } from './agents';
  import { cloudDefaultText, lastEnv, noEnvironmentText } from './environments';
  import { t } from './i18n';
  import { agentSegments, lastAgent, noAgentText } from './shownAgents';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { EnvId, Snapshot, TerminalId } from './types';

  // „Umgebung“: which environments and agents the composer offers, where and
  // in which window a start runs by default, the Docker image per shown agent,
  // the default ports and what a container gets from the host. Everything is
  // staged until „Speichern“.
  let { snapshot, draft }: { snapshot: Snapshot; draft: SettingsDraft } =
    $props();
  const settings = $derived(draft.value);
  const text = $derived(t().appSettings.env);
  /** The default is one of the shown environments; one alone needs no row. */
  const environments = $derived<Segment<EnvId>[]>(
    ENVIRONMENTS.filter((env) => settings.environments.includes(env.id)).map(
      (env) => ({
        id: env.id,
        label: env.label,
        icon: env.icon,
        // Neither can be the default: WSL is not available, Cloud never is.
        disabled: env.id === 'wsl' || env.id === 'cloud',
        hint:
          env.id === 'wsl'
            ? soonText()
            : env.id === 'cloud'
              ? cloudDefaultText()
              : undefined,
      }),
    ),
  );
  const envsProblem = $derived(draft.problem('environments'));
  /** Why a toggle is locked or what it means; the last usable one stays on. */
  const toggleHint = (env: EnvId) =>
    lastEnv(settings.environments, env)
      ? noEnvironmentText()
      : env === 'wsl'
        ? soonText()
        : undefined;
  const agentsProblem = $derived(draft.problem('shownAgents'));
  /** The staged shown agents, in catalog order. */
  const shown = $derived(
    snapshot.catalog.filter((entry) => settings.shownAgents.includes(entry.id)),
  );
  /** The default is one of the shown agents; one alone needs no row. */
  const agents = $derived(agentSegments(snapshot, settings.shownAgents));
  const terminals = $derived<Segment<TerminalId>[]>([
    {
      id: 'windowsTerminal',
      label: 'Windows Terminal',
      icon: 'terminal',
      hint: text.windowsTerminalHint,
    },
    {
      id: 'console',
      label: text.console,
      icon: 'monitor',
      hint: text.consoleHint,
    },
  ]);
</script>

<section class="settings-group" aria-labelledby="env-defaults-heading">
  <h3 id="env-defaults-heading">{text.heading}</h3>
  <div class="field-grid">
    <span class="field-label" aria-hidden="true">{text.environments}</span>
    <div class="field-cell">
      <div
        class="env-toggles"
        role="group"
        aria-label={text.environments}
        aria-describedby={envsProblem ? 'settings-envs-error' : undefined}
      >
        {#each ENVIRONMENTS as env (env.id)}
          {@const hint = toggleHint(env.id)}
          {@const locked = lastEnv(settings.environments, env.id)}
          <!-- Locked via aria-disabled: it keeps its focus and its reason. -->
          <label class="env-toggle" title={hint}>
            <input
              type="checkbox"
              checked={settings.environments.includes(env.id)}
              aria-disabled={locked ? 'true' : undefined}
              aria-describedby={hint
                ? `settings-env-${env.id}-hint`
                : undefined}
              onclick={(event) => locked && event.preventDefault()}
              onchange={(event) =>
                draft.toggleEnv(env.id, event.currentTarget.checked)}
            /><Icon name={env.icon} size={13} />{env.label}
          </label>
          {#if hint}<span id={`settings-env-${env.id}-hint`} hidden>
              {hint}
            </span>{/if}
        {/each}
      </div>
      {#if envsProblem}<p id="settings-envs-error" class="field-error">
          {envsProblem}
        </p>{/if}
    </div>
    <span class="field-label" aria-hidden="true">{text.agents}</span>
    <div class="field-cell">
      <div
        class="env-toggles"
        role="group"
        aria-label={text.agents}
        aria-describedby={agentsProblem ? 'settings-agents-error' : undefined}
      >
        {#each snapshot.catalog as entry (entry.id)}
          {@const locked = lastAgent(settings.shownAgents, entry.id)}
          <!-- Locked via aria-disabled: it keeps its focus and its reason. -->
          <label class="env-toggle" title={locked ? noAgentText() : undefined}>
            <input
              type="checkbox"
              checked={settings.shownAgents.includes(entry.id)}
              aria-disabled={locked ? 'true' : undefined}
              aria-describedby={locked
                ? `settings-agent-${entry.id}-hint`
                : undefined}
              onclick={(event) => locked && event.preventDefault()}
              onchange={(event) =>
                draft.toggleAgent(entry.id, event.currentTarget.checked)}
            /><Icon name={AGENT_ICONS[entry.id]} size={13} />{entry.label}
          </label>
          {#if locked}<span id={`settings-agent-${entry.id}-hint`} hidden>
              {noAgentText()}
            </span>{/if}
        {/each}
      </div>
      {#if agentsProblem}<p id="settings-agents-error" class="field-error">
          {agentsProblem}
        </p>{/if}
    </div>
    {#if environments.length > 1}
      <span class="field-label" aria-hidden="true">{text.environment}</span>
      <Segmented
        name="settings-default-env"
        label={text.defaultEnvironment}
        items={environments}
        value={settings.defaultEnv}
        onChange={(value) => (draft.value.defaultEnv = value)}
      />
    {/if}
    {#if agents.length > 1}
      <span class="field-label" aria-hidden="true">{text.agent}</span>
      <Segmented
        name="settings-default-agent"
        label={text.defaultAgent}
        items={agents}
        value={settings.defaultAgent}
        collapse
        onChange={(value) => (draft.value.defaultAgent = value)}
      />
    {/if}
    <span class="field-label" aria-hidden="true">{text.terminal}</span>
    <Segmented
      name="settings-terminal"
      label={text.terminal}
      items={terminals}
      value={settings.terminal}
      onChange={(value) => (draft.value.terminal = value)}
    />
  </div>
  {#if settings.terminal === 'windowsTerminal'}
    <label class="switch-row" title={text.sharedWindowHint}>
      <input
        type="checkbox"
        class="switch-input"
        title={text.sharedWindowHint}
        bind:checked={draft.value.sharedWindow}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.sharedWindow}</span>
    </label>
  {/if}
</section>
{#if draft.dockerInView}
  <section class="settings-group" aria-labelledby="docker-heading">
    <h3 id="docker-heading" class="heading-icon">
      <Icon name="docker" size={15} />Docker
    </h3>
    <div class="field-grid">
      {#each shown as entry (entry.id)}
        {@const problem = draft.problem(`docker.images.${entry.id}`)}
        <label class="label-icon" for={`docker-image-${entry.id}`}>
          <Icon name={AGENT_ICONS[entry.id]} size={13} />{entry.label}
        </label>
        <div class="field-cell">
          <input
            id={`docker-image-${entry.id}`}
            class="text-field mono"
            type="text"
            spellcheck="false"
            autocomplete="off"
            title={text.image(entry.label)}
            aria-invalid={problem ? 'true' : undefined}
            aria-describedby={problem
              ? `docker-image-${entry.id}-error`
              : undefined}
            bind:value={draft.value.docker.images[entry.id]}
          />
          {#if problem}<p
              id={`docker-image-${entry.id}-error`}
              class="field-error"
            >
              {problem}
            </p>{/if}
        </div>
      {/each}
      <span class="field-label ports-label" aria-hidden="true">
        {text.ports}
      </span>
      <PortPicker
        id="settings-ports"
        label={text.ports}
        presets={snapshot.portPresets}
        value={settings.docker.ports}
        bind:text={draft.portText}
        onChange={(next) => (draft.value.docker.ports = next)}
      />
    </div>
    <label class="switch-row" title={text.manageNodeHint}>
      <input
        type="checkbox"
        class="switch-input"
        title={text.manageNodeHint}
        bind:checked={draft.value.docker.manageNode}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.manageNode}</span>
    </label>
    <label class="switch-row" title={text.ghTokenHint}>
      <input
        type="checkbox"
        class="switch-input"
        title={text.ghTokenHint}
        bind:checked={draft.value.docker.ghToken}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.ghToken}</span>
    </label>
    <label class="switch-row" title={text.socketHint}>
      <input
        type="checkbox"
        class="switch-input"
        title={text.socketHint}
        bind:checked={draft.value.docker.socket}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.socket}</span>
    </label>
    <label class="switch-row" title={text.chromeHint}>
      <input
        type="checkbox"
        class="switch-input"
        title={text.chromeHint}
        bind:checked={draft.value.docker.chrome}
      />
      <span class="switch" aria-hidden="true"></span>
      <span>{text.chrome}</span>
    </label>
  </section>
{/if}
