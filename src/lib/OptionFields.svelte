<script lang="ts">
  import type { Snippet } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import ModelCombo from './ModelCombo.svelte';
  import Segmented, { type Segment } from './Segmented.svelte';
  import {
    choiceTitle,
    effortChoices,
    effortDisabledReason,
    effortNeedsModel,
    modelChangedPatch,
  } from './agents';
  import { toItems } from './choices';
  import { t } from './i18n';
  import type { AgentCatalogEntry, LaunchOptions, PermissionId } from './types';

  // One agent's options as form fields: Einstellungen → Agenten → Standards
  // and „Bearbeiten …“ of a „Workspaces“ row.
  let {
    entry,
    options,
    onChange,
    prefix,
    modelProblem = '',
    argsProblem = '',
    modelOff = '',
    parts = 'all',
    lead,
    children,
  }: {
    entry: AgentCatalogEntry;
    options: LaunchOptions;
    /** One changed field; the owner of `options` applies it. */
    onChange: (patch: Partial<LaunchOptions>) => void;
    /** Prefix of the element ids; unique per form on the page. */
    prefix: string;
    modelProblem?: string;
    argsProblem?: string;
    /**
     * Set, model and thinking are off with their values kept and this text as
     * their tooltip, e.g. a workspace that keeps the agent's own model (#43).
     */
    modelOff?: string;
    /**
     * Which option rows show: all, model and thinking, the model alone, or
     * none — a cloud row (ADR-0018) sends what `cloudControls` names.
     */
    parts?: 'all' | 'thinking' | 'model' | 'none';
    /** Rows before the model, e.g. a workspace's „Modell & Denken“ mode. */
    lead?: Snippet;
    /** Further rows of the same grid, e.g. the ports of a Docker session. */
    children?: Snippet;
  } = $props();
  const text = $derived(t().composer);
  const id = $derived(entry.id);
  const efforts = $derived(effortChoices(entry, options.model));
  /** Kept as stored, but off: without a model or when model has fixed effort. */
  const effortOff = $derived(effortNeedsModel(entry, options.model));
  const effortTitle = $derived(
    modelOff ||
      (effortOff
        ? effortDisabledReason(entry, options.model)
        : choiceTitle(text.effort, efforts, options.effort)),
  );
  const modelTitle = $derived(
    modelOff || choiceTitle(text.model, entry.models, options.model),
  );
  const permissions = $derived<Segment<PermissionId>[]>(
    entry.permissions.map((choice) => ({
      id: choice.id,
      label: choice.label,
      hint: choice.hint || undefined,
      warn: choice.danger,
    })),
  );
</script>

<div class="field-grid">
  {@render lead?.()}
  {#if parts !== 'none'}
    <label for={`${prefix}-model`}>{text.model}</label>
    <div class="field-cell" title={modelOff || undefined}>
      {#if entry.freeModel}
        <ModelCombo
          id={`${prefix}-model`}
          models={entry.models}
          value={options.model}
          onChange={(model) =>
            onChange(modelChangedPatch(entry, model, options.effort))}
          title={modelTitle}
          invalid={modelProblem}
          describedBy={modelProblem ? `${prefix}-model-error` : undefined}
          variant="field"
          disabled={!!modelOff}
        />
      {:else}
        <Dropdown
          id={`${prefix}-model`}
          label={text.model}
          items={toItems(entry.models, options.model)}
          value={options.model}
          onChange={(model) =>
            onChange(modelChangedPatch(entry, model, options.effort))}
          title={modelTitle}
          disabled={!!modelOff}
          variant="field"
        />
      {/if}
      {#if modelProblem}<p id={`${prefix}-model-error`} class="field-error">
          {modelProblem}
        </p>{/if}
    </div>
  {/if}
  {#if parts === 'all' || parts === 'thinking'}
    {#if entry.efforts.length}
      <label for={`${prefix}-effort`}>{text.effort}</label>
      <!-- A disabled control shows no tooltip everywhere: its cell carries it too. -->
      <div class="field-cell" title={effortTitle}>
        <Dropdown
          id={`${prefix}-effort`}
          label={text.effort}
          items={toItems(
            efforts.length ? efforts : entry.efforts,
            options.effort,
          )}
          value={options.effort}
          onChange={(effort) => onChange({ effort })}
          title={effortTitle}
          disabled={effortOff || !!modelOff}
          variant="field"
        />
      </div>
    {/if}
  {/if}
  {#if parts === 'all'}
    <span class="field-label" aria-hidden="true">{text.permission}</span>
    <Segmented
      name={`${prefix}-permission-${id}`}
      label={text.permission}
      items={permissions}
      value={options.permission}
      onChange={(value) => onChange({ permission: value })}
    />
    <label for={`${prefix}-args`}>{text.args.label}</label>
    <div class="field-cell">
      <input
        id={`${prefix}-args`}
        class="text-field mono"
        type="text"
        placeholder={text.args.none}
        spellcheck="false"
        autocomplete="off"
        title={text.args.hint}
        aria-invalid={argsProblem ? 'true' : undefined}
        aria-describedby={argsProblem ? `${prefix}-args-error` : undefined}
        value={options.extraArgs}
        oninput={(event) => onChange({ extraArgs: event.currentTarget.value })}
      />
      {#if argsProblem}<p id={`${prefix}-args-error`} class="field-error">
          {argsProblem}
        </p>{/if}
    </div>
  {/if}
  {@render children?.()}
</div>
