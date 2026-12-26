<script lang="ts">
  import DevDriveChip from './DevDriveChip.svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import ModelCombo from './ModelCombo.svelte';
  import PortsChip from './PortsChip.svelte';
  import ProfileChip from './ProfileChip.svelte';
  import {
    PERMISSION_ICONS,
    SESSION_HINTS,
    SESSION_LABELS,
    choiceTitle,
    effortChoices,
    modelChangedPatch,
    permissionChoice,
  } from './agents';
  import { toItems } from './choices';
  import {
    environmentLabel,
    cloudControls,
    cloudEnvItems,
    providerHint,
  } from './cloudStart';
  import type { Composer } from './composerState.svelte';
  import type { DevDriveActions } from './devDriveActions.svelte';
  import { t } from './i18n';
  import type { DevDriveFlow } from './modals.svelte';
  import { effortLevel } from './optionMarks';
  import type {
    AgentCatalogEntry,
    CodexCloudSettings,
    EnvId,
    PortPreset,
    SessionMode,
  } from './types';

  // Compact chips for the selected agent; each changes the next start only.
  let {
    entry,
    composer,
    presets,
    codexCloud,
    invalidModel = '',
    devDrives,
    onDevDrive,
    onEnter,
  }: {
    entry: AgentCatalogEntry;
    composer: Composer;
    /** The port checkboxes of the Docker-only „Ports“ chip. */
    presets: readonly PortPreset[];
    /** The saved Codex Cloud environments of the „Environment“ chip. */
    codexCloud: CodexCloudSettings;
    /** Why the typed model is refused; marks the chip. */
    invalidModel?: string;
    /** The „Dev Drive“ chip of a local start (ADR-0023). */
    devDrives: DevDriveActions;
    /** The Dev Drive dialog, for „Neues Dev Drive …“. */
    onDevDrive: (flow: DevDriveFlow) => Promise<string | null>;
    /** Enter on a closed dropdown starts like everywhere else in the composer. */
    onEnter: () => void;
  } = $props();
  const text = $derived(t().composer);
  const options = $derived(composer.options);
  const permission = $derived(permissionChoice(entry, options.permission));
  /** Hidden while the model cannot carry a thinking level (nothing is sent). */
  const efforts = $derived(effortChoices(entry, options.model));
  /**
   * Under Cloud (ADR-0018, issue 189) `cloudControls` names the chips: „Modell“
   * and „Denken“ for Claude Code, „Modell“ and „Environment“ for Codex on a
   * new session, and „Anbieter“ in the place of „Freigabe“ — a hidden chip
   * would read as „the default applies“. „Profil“ follows `composer.profiles`.
   */
  const cloud = $derived(
    composer.env === 'cloud'
      ? cloudControls(entry.id, composer.sentSession)
      : null,
  );
  const environments = $derived(
    cloudEnvItems(codexCloud, composer.cloudEnvironment),
  );
  const environment = $derived(
    environments.find((item) => item.id === composer.cloudEnvironment),
  );
  const sessions = $derived(composer.sessions);
  /** An agent with an extra profile in a supported environment. */
  const profiles = $derived(composer.profiles);
  const modelTitle = $derived(
    invalidModel || choiceTitle(text.model, entry.models, options.model),
  );
  const sessionTitle = (mode: SessionMode, env: EnvId) =>
    text.session.title(SESSION_HINTS[mode], env === 'docker' && mode !== 'new');
</script>

<div class="option-chips" role="group" aria-label={text.options}>
  {#if cloud && !cloud.model}<!-- No model is sent. -->{:else if entry.freeModel}
    <ModelCombo
      id={`composer-model-${entry.id}`}
      models={entry.models}
      value={options.model}
      onChange={(model) =>
        Object.assign(
          composer.options,
          modelChangedPatch(entry, model, options.effort),
        )}
      title={modelTitle}
      invalid={invalidModel}
      {onEnter}
    />
  {:else}
    <Dropdown
      id={`composer-model-${entry.id}`}
      label={text.model}
      items={toItems(entry.models, options.model)}
      value={options.model}
      onChange={(model) =>
        Object.assign(
          composer.options,
          modelChangedPatch(entry, model, options.effort),
        )}
      title={modelTitle}
      {onEnter}
    >
      {#snippet lead()}<Icon name="cpu" size={13} />{/snippet}
    </Dropdown>
  {/if}
  {#if efforts.length && (!cloud || cloud.effort)}
    <Dropdown
      id="composer-effort"
      label={text.effort}
      items={toItems(efforts, options.effort)}
      value={options.effort}
      onChange={(effort) => (composer.options.effort = effort)}
      title={choiceTitle(text.effort, efforts, options.effort)}
      {onEnter}
    >
      {#snippet lead()}<Icon
          name="signal"
          size={14}
          level={effortLevel(options.effort)}
        />{/snippet}
    </Dropdown>
  {/if}
  {#if cloud}
    <!-- Icon only, like „Freigabe“ whose place it takes; off via
         aria-disabled, so it keeps its tooltip and its focus. -->
    <button
      type="button"
      class="chip chip-button chip-icon provider-chip"
      aria-disabled="true"
      aria-label={text.provider.label}
      aria-describedby="composer-provider-hint"
      title={providerHint(entry.id)}
    >
      <Icon name="shield" size={14} />
    </button><span id="composer-provider-hint" hidden>
      {providerHint(entry.id)}
    </span>
  {:else}
    <!-- Icon only: the label lives in the accessible name and the tooltip. -->
    <button
      type="button"
      class="chip chip-button chip-icon"
      data-warn={permission.danger ? 'true' : undefined}
      aria-label={text.permissionChip.name(permission.label)}
      title={text.permissionChip.title(permission.label, permission.hint)}
      onclick={() => composer.cyclePermission()}
    >
      <Icon name={PERMISSION_ICONS[permission.id]} size={14} />
    </button>
  {/if}
  {#if sessions.length > 1}
    <Dropdown
      id="composer-session"
      label="Session"
      items={sessions.map((mode) => ({
        id: mode,
        label: SESSION_LABELS[mode],
        title: SESSION_HINTS[mode],
      }))}
      value={composer.session}
      onChange={(mode) => (composer.session = mode as SessionMode)}
      title={sessionTitle(composer.session, composer.env)}
      {onEnter}
    >
      {#snippet lead()}<Icon name="history" size={13} />{/snippet}
    </Dropdown>
  {/if}
  {#if cloud?.environment}
    <span class="cloud-env-chip">
      <Dropdown
        id="composer-cloud-env"
        label={environmentLabel()}
        items={environments}
        value={composer.cloudEnvironment}
        onChange={(id) => (composer.cloudEnvironment = id)}
        title={`${environmentLabel()}: ${environment?.label ?? composer.cloudEnvironment}`}
        {onEnter}
      >
        {#snippet lead()}<Icon name="external" size={13} />{/snippet}
      </Dropdown>
    </span>
  {/if}
  {#if profiles.length}
    <ProfileChip
      {profiles}
      value={composer.profile}
      onChange={(id) => (composer.profile = id)}
      {onEnter}
    />
  {/if}
  {#if composer.env === 'local' && devDrives.supported}
    <DevDriveChip
      items={devDrives.items(composer.devDrive)}
      value={composer.devDrive}
      onChange={(letter) => (composer.devDrive = letter)}
      onAdd={async () => {
        composer.devDrive = (await onDevDrive({})) ?? composer.devDrive;
      }}
      {onEnter}
    />
  {/if}
  {#if composer.env === 'docker'}
    <PortsChip
      {presets}
      value={composer.ports}
      bind:text={composer.portText}
      onChange={(next) => (composer.ports = next)}
      onTake={() => composer.takePorts()}
    />
  {/if}
</div>
