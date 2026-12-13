<script lang="ts">
  import CloudPrompt from './CloudPrompt.svelte';
  import Dropdown from './Dropdown.svelte';
  import { promptMode } from './cloudPrompt';
  import { ENVIRONMENT_LABEL, cloudEnvItems } from './cloudStart';
  import type { AgentId, CodexCloudSettings } from './types';

  // The cloud rows of „Bearbeiten …“ (ADR-0018), inside its field grid: the
  // prompt where the agent takes one and, for Codex, the environment. A
  // stored id the saved list no longer has stays selectable as the id itself.
  let {
    agent,
    codexCloud,
    prompt = $bindable(),
    environment = $bindable(),
    shimLabel,
    problem,
  }: {
    agent: AgentId;
    codexCloud: CodexCloudSettings | undefined;
    prompt: string;
    /** The Codex Cloud environment id, `''` for „Standard“. */
    environment: string;
    /** The agent's label when its local CLI is an npm `.cmd` shim. */
    shimLabel: string;
    /** Why the prompt or the environment is refused; shown under them. */
    problem: string;
  } = $props();
  const mode = $derived(promptMode(agent, 'cloud'));
  const codex = $derived(agent === 'codex');
</script>

{#snippet error()}{#if problem}<p id="recent-cloud-error" class="field-error">
      {problem}
    </p>{/if}{/snippet}

{#if mode !== 'none'}
  <label for="recent-prompt">Prompt</label>
  <div class="field-cell">
    <CloudPrompt
      id="recent-prompt"
      bind:value={prompt}
      required={mode === 'required'}
      {shimLabel}
      describedBy="recent-cloud-error"
    />
    {#if !codex}{@render error()}{/if}
  </div>
{/if}
{#if codex}
  <label for="recent-cloud-env">{ENVIRONMENT_LABEL}</label>
  <div class="field-cell">
    <Dropdown
      id="recent-cloud-env"
      label={ENVIRONMENT_LABEL}
      items={cloudEnvItems(codexCloud, environment)}
      value={environment}
      onChange={(id) => (environment = id)}
      variant="field"
    />
    {@render error()}
  </div>
{/if}
