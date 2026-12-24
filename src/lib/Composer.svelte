<script lang="ts">
  import { tick, untrack } from 'svelte';
  import AgentRow from './AgentRow.svelte';
  import CloudPrompt from './CloudPrompt.svelte';
  import FolderField from './FolderField.svelte';
  import Icon from './Icon.svelte';
  import OptionChips from './OptionChips.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import {
    ENVIRONMENTS,
    catalogEntry,
    envHint,
    envStatus,
    shimStart,
    startState,
  } from './agents';
  import { cloudControls, cloudStartProblem } from './cloudStart';
  import { cloudPromptProblem, promptProblem } from './cloudPrompt';
  import type { Composer } from './composerState.svelte';
  import type { AgentQuotas } from './agentQuotas.svelte';
  import { handOffFocus } from './focusHandoff.svelte';
  import { t } from './i18n';
  import { same } from './jsonValues';
  import { recentFolders } from './recents';
  import { targetProblem } from './target';
  import type { AgentId, EnvId, LaunchRequest, Snapshot } from './types';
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
    onFolded,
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
    /** A start folded the fields: what stands below them moved up. */
    onFolded: () => void;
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
  const FIELDS = 'composer-fields';
  /** Everything below the agents, folded until needed (issue 232). */
  let open = $state(false);
  let toggle = $state<HTMLButtonElement>();
  let fields = $state<HTMLElement>();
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

  async function unfold() {
    open = true;
    await tick();
    void folderField?.land();
  }
  function fold() {
    open = false;
    refused = false;
    marked = null;
  }
  // A start that folds the fields takes the control with the focus away.
  handOffFocus(
    () => open,
    () => !!fields?.contains(document.activeElement),
    () => toggle,
  );

  /** Enter anywhere in the composer, the button itself, or a menu-less click. */
  function start() {
    // Nothing hidden is ever started: Enter on an agent shows it first.
    if (!open) return void unfold();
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
    const request = composer.request();
    void onLaunch(request).then((ok) => {
      if (!ok) return;
      // What was changed meanwhile is for the next start: it stays in view.
      const done =
        same(pressed, composer.pressed()) && same(request, composer.request());
      composer.launched(pressed);
      if (!done) return;
      fold();
      onFolded();
    });
  }
  /**
   * One start per press, like a „Workspaces“ row: a held Enter's repeats never
   * submit through a field. Buttons skip them anyway (`shortcuts.ts`). Folded,
   * the form has no submit button, so Enter on an agent submits it here.
   */
  function enterKey(node: HTMLFormElement) {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Enter') return;
      const folded = !open && event.target !== toggle;
      if (event.repeat || folded) event.preventDefault();
      if (!event.repeat && folded) node.requestSubmit();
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
    // Enter starts now, instead of opening the dialog again. A start that
    // settled behind the dialog folded the fields.
    void unfold();
  }
</script>

<form
  class="composer"
  bind:this={form}
  novalidate
  use:enterKey
  onsubmit={(event) => {
    event.preventDefault();
    start();
  }}
>
  <AgentRow {snapshot} {composer} {quotas} />
  <button
    type="button"
    class="composer-toggle"
    aria-expanded={open}
    aria-controls={open ? FIELDS : undefined}
    title={open ? t().composer.fields.close : t().composer.fields.open}
    bind:this={toggle}
    onclick={() => (open ? fold() : void unfold())}
  >
    <Icon name="down" size={12} />{t().dashboard.newSession}
  </button>
  {#if open}<div id={FIELDS} class="composer-fields" bind:this={fields}>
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
    </div>{/if}
</form>
