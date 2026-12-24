<script lang="ts">
  import { untrack } from 'svelte';
  import AgentRow from './AgentRow.svelte';
  import CloudPrompt from './CloudPrompt.svelte';
  import FolderField from './FolderField.svelte';
  import Icon from './Icon.svelte';
  import OptionChips from './OptionChips.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import {
    ENVIRONMENTS,
    catalogEntry,
    dockerLine,
    envStatus,
    shimStart,
    soonText,
    startState,
  } from './agents';
  import { cloudControls, cloudStartProblem } from './cloudStart';
  import { cloudPromptProblem, promptProblem } from './cloudPrompt';
  import type { Composer } from './composerState.svelte';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import { t } from './i18n';
  import { recentFolders } from './recents';
  import { targetProblem } from './target';
  import type {
    AgentId,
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

  const PROMPT = 'composer-prompt';
  /** The line under „Starten“ that says why a press did nothing. */
  const REASON = 'composer-reason';
  let form = $state<HTMLFormElement>();
  let folderField = $state<ReturnType<typeof FolderField>>();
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
  /** The text field that reason is about; null for any other one. */
  const culprit = $derived.by(() => {
    if (!blocked) return null;
    if (blocked === targetProblem(composer.target)) return 'folder';
    return sent.cloud &&
      blocked === cloudPromptProblem(sent.agent, sent.cloud, shimLabel)
      ? 'prompt'
      : null;
  });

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
  /** The field a press was refused for, until its text or the reason changes. */
  let marked = $state<'folder' | 'prompt' | null>(null);
  $effect(() => {
    void (culprit === 'folder' ? composer.folder : composer.prompt);
    marked = null;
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
      marked = culprit;
      if (culprit === 'folder') void folderField?.land();
      if (culprit === 'prompt')
        form?.querySelector<HTMLElement>(`#${PROMPT}`)?.focus();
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
    if (!picked) return;
    composer.folder = picked;
    // Enter starts now, instead of opening the dialog again.
    void folderField?.land();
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
  <AgentRow {snapshot} {composer} {quotas} />
  <FolderField
    bind:this={folderField}
    bind:value={composer.folder}
    recents={recentFolders(snapshot.recents)}
    repos={snapshot.github.repos}
    connected={!!snapshot.github.account}
    error={marked === 'folder' ? REASON : undefined}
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
      id={PROMPT}
      bind:value={composer.prompt}
      required={prompt === 'required'}
      {shimLabel}
      describedBy={promptReason ? 'composer-prompt-reason' : REASON}
      refused={marked === 'prompt'}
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
  {#if refused && blocked}<p
      id={REASON}
      class="field-error composer-error"
      role="alert"
    >
      {blocked}
    </p>{/if}
</form>
