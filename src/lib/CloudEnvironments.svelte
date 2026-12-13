<script lang="ts">
  import { onDestroy } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import { mergeCloudEnvironments, skippedNotice } from './cloudMerge';
  import { cloudEnvItems } from './cloudStart';
  import {
    FETCH_HINT,
    FETCH_LOCKED,
    newCloudEntryProblem,
    withoutCloudEntry,
  } from './cloudSettings';
  import { emptyCodexCloud } from './codexCloud';
  import { errorMessage } from './format';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { CodexCloudEnvironment, CodexCloudSettings } from './types';
  import { trimSpace } from './unicodeTrim';

  // „Cloud-Environments“ of Codex (ADR-0018), shown while the staged
  // environments include Cloud: the saved list the composer's „Environment“
  // chip offers, its default, a manual add and remove — all staged with
  // „Speichern“. „Environments abrufen“ acts at once but only fills the
  // staged list; it is off until Cloud is saved, the consent for the read.
  let {
    draft,
    demo,
    onFetch,
  }: {
    draft: SettingsDraft;
    demo: boolean;
    /** Reads the environments; rejects with the German message. */
    onFetch: () => Promise<CodexCloudEnvironment[]>;
  } = $props();

  const cloud = $derived(draft.value.codexCloud ?? emptyCodexCloud());
  const stage = (next: CodexCloudSettings) => (draft.value.codexCloud = next);
  /** The read needs Cloud in the saved settings, not merely ticked. */
  const locked = $derived(!draft.saved.environments.includes('cloud'));
  const problem = $derived(draft.problem('codexCloud'));

  let id = $state('');
  let name = $state('');
  /** Why the typed entry was not added; cleared on every keystroke. */
  let typed = $state('');
  let busy = $state(false);
  let note = $state('');
  /** Entries the cap left out: stays until the next read (UX rule 7). */
  let warning = $state('');
  let failure = $state('');
  let alive = true;
  let timer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => {
    alive = false;
    clearTimeout(timer);
  });

  function add() {
    const entry = { id: trimSpace(id), name: trimSpace(name) };
    if (!entry.id && !entry.name) return;
    typed = newCloudEntryProblem(cloud.environments, entry);
    if (typed) return;
    stage({ ...cloud, environments: [...cloud.environments, entry] });
    id = name = '';
  }
  function remove(entry: CodexCloudEnvironment) {
    stage(withoutCloudEntry(cloud, entry.id));
    delete draft.cloudRenamed[entry.id];
  }
  /** One read per click; the answer only fills the staged list. */
  async function fetch() {
    if (busy || locked) return;
    busy = true;
    note = warning = failure = '';
    clearTimeout(timer);
    try {
      const fetched = await onFetch();
      if (!alive) return;
      const merged = mergeCloudEnvironments(cloud.environments, fetched);
      stage({ ...cloud, environments: merged.environments });
      // An entry renamed twice keeps the name it had when the dialog opened.
      draft.cloudRenamed = { ...merged.renamed, ...draft.cloudRenamed };
      warning = skippedNotice(merged.skipped);
      note = demo
        ? 'Environments abgerufen (Demo).'
        : 'Environments abgerufen.';
      timer = setTimeout(() => (note = ''), 3000);
    } catch (cause) {
      if (alive) failure = errorMessage(cause);
    } finally {
      busy = false;
    }
  }
  function addKey(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    event.stopPropagation();
    add();
  }
</script>

<section class="settings-group profiles" aria-labelledby="cloud-envs-heading">
  <!-- The immediate read sits level with the heading, not in a row of its own. -->
  <div class="profiles-head">
    <h3 id="cloud-envs-heading">Cloud-Environments</h3>
    <!-- Off via aria-disabled: it keeps its tooltip and its focus. --><button
      type="button"
      class="text-button"
      title={locked ? FETCH_LOCKED : FETCH_HINT}
      aria-disabled={locked || busy ? 'true' : undefined}
      aria-busy={busy ? 'true' : undefined}
      onclick={() => void fetch()}
    >
      <Icon name="refresh" size={13} />Environments abrufen
    </button>
  </div>
  <div class="field-grid">
    <label for="cloud-env-default">Standard-Environment</label>
    <Dropdown
      id="cloud-env-default"
      label="Standard-Environment"
      variant="field"
      items={cloudEnvItems(cloud, cloud.defaultEnvironment)}
      value={cloud.defaultEnvironment}
      onChange={(next) => stage({ ...cloud, defaultEnvironment: next })}
    />
  </div>
  {#if cloud.environments.length}<ul
      class="profile-list"
      aria-label="Cloud-Environments"
    >
      {#each cloud.environments as entry (entry.id)}
        {@const before = draft.cloudRenamed[entry.id]}
        <li>
          <div class="profile-row">
            <span class="profile-name cloud-env-name" title={entry.name}>
              {entry.name}
            </span>
            <span class="profile-account mono" title={entry.id}>
              {entry.id}
            </span>
            {#if before !== undefined}<span
                class="profile-warn"
                role="img"
                aria-label={`Umbenannt, vorher: ${before}`}
                title={`Umbenannt, vorher: ${before}`}
              >
                <Icon name="edit" size={13} />
              </span>{/if}
            <button
              type="button"
              class="icon-button small profile-remove"
              aria-label={`${entry.name} entfernen`}
              title="Entfernen"
              onclick={() => remove(entry)}
            >
              <Icon name="trash" size={14} />
            </button>
          </div>
        </li>
      {/each}
    </ul>{/if}
  <div class="port-add profile-add">
    <input
      bind:value={id}
      class="text-field mono"
      type="text"
      aria-label="ID des neuen Environments"
      placeholder="ID"
      title="ID aus den Codex-Web-Einstellungen"
      spellcheck="false"
      autocomplete="off"
      aria-invalid={typed ? 'true' : undefined}
      aria-describedby={typed || problem ? 'cloud-env-error' : undefined}
      oninput={() => (typed = '')}
      onkeydown={addKey}
    /><input
      bind:value={name}
      class="text-field"
      type="text"
      aria-label="Name des neuen Environments"
      placeholder="Name"
      spellcheck="false"
      autocomplete="off"
      aria-invalid={typed ? 'true' : undefined}
      aria-describedby={typed || problem ? 'cloud-env-error' : undefined}
      oninput={() => (typed = '')}
      onkeydown={addKey}
    /><button
      type="button"
      class="icon-button small"
      aria-label="Environment hinzufügen"
      title="Hinzufügen (Enter)"
      onclick={add}
    >
      <Icon name="plus" size={14} />
    </button>
  </div>
  {#if typed || problem}<p id="cloud-env-error" class="field-error">
      {typed || problem}
    </p>{/if}
  {#if note}<p class="install-note" role="status">
      <Icon name="check" size={13} />{note}
    </p>{/if}
  {#if warning}<div class="alert warning" role="status">
      <Icon name="warning" size={16} /><span>{warning}</span>
    </div>{/if}
  {#if failure}<div class="alert danger" role="alert">
      <Icon name="warning" size={16} /><span>{failure}</span>
    </div>{/if}
</section>
