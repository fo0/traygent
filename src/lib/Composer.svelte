<script lang="ts">
  import { untrack } from 'svelte';
  import CloudPrompt from './CloudPrompt.svelte';
  import FolderField from './FolderField.svelte';
  import Icon from './Icon.svelte';
  import OptionChips from './OptionChips.svelte';
  import QuotaTile from './QuotaTile.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import {
    ENVIRONMENTS,
    STATE_LABELS,
    agentStatus,
    catalogEntry,
    dockerLine,
    envStatus,
    shimStart,
    soonText,
    startState,
  } from './agents';
  import { cloudControls, cloudStartProblem } from './cloudStart';
  import { promptProblem } from './cloudPrompt';
  import type { Composer } from './composerState.svelte';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import { t } from './i18n';
  import { tileProfiles } from './quotaContexts';
  import { quotaView } from './quotaDisplay';
  import {
    configuredQuotaBars,
    hasQuota,
    quotaReadOn,
    quotaRefreshMinutes,
  } from './quotaTypes';
  import { recentFolders } from './recents';
  import { targetProblem } from './target';
  import type {
    AgentId,
    AgentStatus,
    EnvId,
    EnvStatus,
    LaunchRequest,
    Snapshot,
  } from './types';
  import {
    launchPortsProblem,
    modelProblem,
    optionsProblem,
  } from './validation';

  let {
    snapshot,
    composer,
    quotas,
    launching,
    onLaunch,
    onInstall,
    onPickFolder,
    onConnectGithub,
    onFieldFocus,
  }: {
    snapshot: Snapshot;
    composer: Composer;
    quotas: AgentQuotas;
    launching: boolean;
    /** Resolves true when the terminal opened. */
    onLaunch: (request: LaunchRequest) => Promise<boolean>;
    /** Opens Einstellungen → Agenten at the missing agent. */
    onInstall: (agent: AgentId) => void;
    onPickFolder: (initial: string | null) => Promise<string | null>;
    /** „GitHub verbinden …“: Settings → GitHub. */
    onConnectGithub: () => void;
    /** The folder field got focus: a stale listing is read again. */
    onFieldFocus: () => void;
  } = $props();

  let form = $state<HTMLFormElement>();
  const entry = $derived(catalogEntry(snapshot, composer.agent));
  const target = $derived(startState(snapshot, composer));
  const invalidModel = $derived(
    modelProblem(composer.options.model, composer.agent),
  );
  const shim = $derived(shimStart(snapshot, composer.agent, composer.env));
  /** The „Prompt“ field under Cloud: required, optional or none (hidden). */
  const prompt = $derived(
    composer.env === 'cloud'
      ? cloudControls(composer.agent, composer.sentSession).prompt
      : 'none',
  );
  /** The agent's label when a cloud prompt passes an npm `.cmd` shim. */
  const shimLabel = $derived(shim ? (entry?.label ?? composer.agent) : '');
  /** Why the prompt field is invalid, for assistive tech only. */
  const promptReason = $derived(promptProblem(composer.prompt, shimLabel));
  /** What the start sends; under Cloud prompt, environment, model, effort. */
  const sent = $derived(composer.request());
  const inputs = $derived(
    sent.cloud
      ? cloudStartProblem(sent.agent, sent.cloud, sent.options.model, shimLabel)
      : optionsProblem(composer, shim) ||
          composer.portsProblem ||
          launchPortsProblem(sent),
  );
  /** Why „Starten“ cannot run now; empty when it can. */
  const blocked = $derived(
    target.kind === 'blocked'
      ? target.reason
      : targetProblem(composer.target) || inputs,
  );

  function agentHint(label: string, status: AgentStatus | undefined) {
    const state = STATE_LABELS[status?.state ?? 'unknown'];
    const version = status?.version ? ` ${status.version}` : '';
    const detail = status?.detail ? ` · ${status.detail}` : '';
    return `${label}${version} · ${state}${detail}`;
  }
  /** The shown agents; the row stays with one, its tile carries the quota. */
  const agents = $derived(
    snapshot.catalog
      .filter((item) => composer.agents.includes(item.id))
      .map((item) => {
        const status = agentStatus(snapshot, item.id, composer.env);
        const active = item.id === composer.agent;
        // The selected agent shows every chosen profile (#94), the others their default.
        const readings = tileProfiles(
          snapshot,
          item.id,
          active ? composer.profile : undefined,
        ).map((profile) => ({
          ...profile,
          quota: quotas.read(item.id, profile.id),
          updatedAt: quotas.updatedAt(item.id, profile.id),
        }));
        const view = quotaView(
          readings,
          active ? configuredQuotaBars(snapshot.settings, item.id) : ['week'],
          quotas.now,
          quotaReadOn(snapshot.settings, item.id),
          quotaRefreshMinutes(snapshot.settings),
        );
        return {
          id: item.id,
          label: item.label,
          dot: status?.state ?? ('unknown' as const),
          active,
          view,
          // An agent without a quota source names no quota state.
          hint: [agentHint(item.label, status), hasQuota(item.id) && view.hint]
            .filter(Boolean)
            .join('\n'),
        };
      }),
  );
  /** Only WSL is „bald“; a Docker that is down stays selectable and says why. */
  function envHint(env: EnvId, status: EnvStatus | undefined) {
    if (env === 'wsl') return soonText();
    if (env !== 'docker') return undefined;
    const line = dockerLine(status).text;
    return status?.detail ? `${line} · ${status.detail}` : line;
  }
  /** The shown environments; a single one needs no row. */
  const environments = $derived<Segment<EnvId>[]>(
    ENVIRONMENTS.filter((env) => composer.environments.includes(env.id)).map(
      (env) => ({
        id: env.id,
        label: env.label,
        icon: env.icon,
        disabled: env.id === 'wsl',
        hint: envHint(env.id, envStatus(snapshot, env.id)),
      }),
    ),
  );
  const text = $derived(t().composer.start);
  const startTitle = $derived(
    target.kind === 'install'
      ? text.notInstalled(entry?.label ?? composer.agent)
      : blocked || text.title,
  );

  /** A press while blocked: the reason shows below until nothing blocks. */
  let refused = $state(false);
  $effect(() => {
    if (!blocked) refused = false;
  });
  // The typed port's reason waits for the next press, as in its own field.
  $effect(() => {
    if (composer.portText && untrack(() => blocked === composer.portsProblem))
      refused = false;
  });

  /** Enter anywhere in the composer, the button itself, or a menu-less click. */
  function start() {
    if (target.kind === 'install') return onInstall(composer.agent);
    if (launching) return;
    if (blocked) {
      refused = true;
      return;
    }
    composer.takePorts();
    const pressed = composer.pressed();
    void onLaunch(composer.request()).then(
      (ok) => ok && composer.launched(pressed),
    );
  }
  /**
   * One start per press, like a „Workspaces“ row (`rowStart.ts → repeatKey`):
   * a held Enter's repeats never submit, neither as a field's implicit submit
   * nor as „Starten“ (the chips skip them in their `onEnter`). A button of its
   * own (e.g. „Freigabe“) keeps them.
   */
  function heldEnter(node: HTMLFormElement) {
    const onKey = (event: KeyboardEvent) => {
      const { target } = event;
      const own =
        target instanceof HTMLButtonElement && target.type === 'button';
      if (event.repeat && event.key === 'Enter' && !own) event.preventDefault();
    };
    node.addEventListener('keydown', onKey);
    return { destroy: () => node.removeEventListener('keydown', onKey) };
  }
  async function browse() {
    const field = composer.target;
    const picked = await onPickFolder(
      field.kind === 'folder' ? field.folder : null,
    );
    if (picked) composer.folder = picked;
  }
</script>

<form
  class="composer"
  bind:this={form}
  novalidate
  use:heldEnter
  onsubmit={(event) => {
    event.preventDefault();
    start();
  }}
>
  <Segmented
    name="composer-agent"
    label="Agent"
    items={agents}
    value={composer.agent}
    onChange={(id) => composer.selectAgent(id)}
    landing
    prominent
    collapse
  >
    {#snippet children(item)}
      <QuotaTile
        agent={item.id}
        label={item.label}
        dot={item.dot}
        active={item.active}
        view={item.view}
        hint={item.hint}
      />
    {/snippet}
  </Segmented>
  <FolderField
    bind:value={composer.folder}
    recents={recentFolders(snapshot.recents)}
    repos={snapshot.github.repos}
    connected={!!snapshot.github.account}
    onBrowse={() => void browse()}
    onConnect={onConnectGithub}
    onFocus={onFieldFocus}
  />
  {#if environments.length > 1}<Segmented
      name="composer-env"
      label={t().composer.environment}
      items={environments}
      value={composer.env}
      onChange={(id) => composer.selectEnv(id)}
    />{/if}
  {#if prompt !== 'none'}<CloudPrompt
      bind:value={composer.prompt}
      required={prompt === 'required'}
      {shimLabel}
      describedBy="composer-prompt-reason"
    />{#if promptReason}<span id="composer-prompt-reason" class="sr-only">
        {promptReason}
      </span>{/if}{/if}
  <div class="composer-actions">
    {#if entry}<OptionChips
        {entry}
        {composer}
        presets={snapshot.portPresets}
        codexCloud={snapshot.settings.codexCloud}
        {invalidModel}
        onEnter={() => form?.requestSubmit()}
      />{/if}
    <!-- Off via aria-disabled: it keeps its tooltip and its focus. -->
    <button
      type="submit"
      class="primary-button composer-start"
      aria-disabled={(target.kind !== 'install' && !!blocked) || launching
        ? 'true'
        : undefined}
      aria-keyshortcuts="Enter"
      title={startTitle}
    >
      {#if target.kind === 'install'}{text.install}{:else}<Icon
          name="play"
          size={12}
        />{launching ? text.running : text.action}{/if}
    </button>
  </div>
  {#if refused && blocked}<p class="field-error composer-error" role="alert">
      {blocked}
    </p>{/if}
</form>
