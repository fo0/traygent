<script lang="ts">
  import { onDestroy } from 'svelte';
  import Dropdown from './Dropdown.svelte';
  import Icon from './Icon.svelte';
  import {
    fetchedNotice,
    mergeCloudEnvironments,
    skippedNotice,
  } from './cloudMerge';
  import { cloudEnvItems } from './cloudStart';
  import {
    fetchHint,
    fetchLocked,
    newCloudEntryProblem,
    withoutCloudEntry,
  } from './cloudSettings';
  import { emptyCodexCloud } from './codexCloud';
  import { errorMessage } from './format';
  import { t } from './i18n';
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
    /** Reads the environments; rejects with the message in the app language. */
    onFetch: () => Promise<CodexCloudEnvironment[]>;
  } = $props();

  const text = $derived(t().agentSettings.cloud);
  const shared = $derived(t().agentSettings);
  const cloud = $derived(draft.value.codexCloud ?? emptyCodexCloud());
  const stage = (next: CodexCloudSettings) => (draft.value.codexCloud = next);
  /** The read needs Cloud in the saved settings, not merely ticked. */
  const locked = $derived(!draft.saved.environments.includes('cloud'));
  const problem = $derived(draft.problem('codexCloud'));

  let id = $state('');
  let name = $state('');
  let idField = $state<HTMLInputElement>();
  let list = $state<HTMLUListElement>();
  /** Why the typed entry was not added; cleared on every keystroke. */
  let typed = $state('');
  let busy = $state(false);
  /** What the last good read found; its note goes away after 3 s. */
  let found = $state<number | null>(null);
  /** Entries the cap left out: stays until the next read (UX rule 7). */
  let skipped = $state(0);
  // Built when shown, so both follow a language switch.
  const note = $derived(found === null ? '' : fetchedNotice(found, demo));
  const warning = $derived(skippedNotice(skipped));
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
    // The next entry starts at its ID, also after Enter in „Name“ or „+“.
    idField?.focus();
  }
  /** Focus moves to the next row's remove, else the previous, else „ID“. */
  function remove(entry: CodexCloudEnvironment, index: number) {
    const buttons = list?.querySelectorAll<HTMLElement>('.profile-remove');
    (buttons?.[index + 1] ?? buttons?.[index - 1] ?? idField)?.focus();
    stage(withoutCloudEntry(cloud, entry.id));
    delete draft.cloudRenamed[entry.id];
  }
  /** One read per click; the answer only fills the staged list. */
  async function fetch() {
    if (busy || locked) return;
    busy = true;
    found = null;
    skipped = 0;
    failure = '';
    clearTimeout(timer);
    try {
      const fetched = await onFetch();
      if (!alive) return;
      const merged = mergeCloudEnvironments(cloud.environments, fetched);
      stage({ ...cloud, environments: merged.environments });
      // An entry renamed twice keeps the name it had when the dialog opened.
      draft.cloudRenamed = { ...merged.renamed, ...draft.cloudRenamed };
      skipped = merged.skipped;
      found = fetched.length;
      timer = setTimeout(() => (found = null), 3000);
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
    <h3 id="cloud-envs-heading">{text.heading}</h3>
    <!-- Off via aria-disabled: it keeps its tooltip and its focus. --><button
      type="button"
      class="text-button"
      class:spinning={busy}
      title={locked ? fetchLocked() : fetchHint()}
      aria-disabled={locked || busy ? 'true' : undefined}
      aria-busy={busy ? 'true' : undefined}
      onclick={() => void fetch()}
    >
      <Icon name="refresh" size={13} />{text.fetch}
    </button>
  </div>
  <div class="field-grid">
    <label for="cloud-env-default">{text.defaultEnvironment}</label>
    <Dropdown
      id="cloud-env-default"
      label={text.defaultEnvironment}
      variant="field"
      items={cloudEnvItems(cloud, cloud.defaultEnvironment)}
      value={cloud.defaultEnvironment}
      onChange={(next) => stage({ ...cloud, defaultEnvironment: next })}
    />
  </div>
  {#if cloud.environments.length}<ul
      class="profile-list"
      aria-label={text.heading}
      bind:this={list}
    >
      {#each cloud.environments as entry, index (entry.id)}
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
                aria-label={text.renamed(before)}
                title={text.renamed(before)}
              >
                <Icon name="edit" size={13} />
              </span>{/if}
            <button
              type="button"
              class="icon-button small profile-remove"
              aria-label={shared.removeNamed(entry.name)}
              title={shared.remove}
              onclick={() => remove(entry, index)}
            >
              <Icon name="trash" size={14} />
            </button>
          </div>
        </li>
      {/each}
    </ul>{/if}
  <div class="port-add profile-add">
    <input
      bind:this={idField}
      bind:value={id}
      class="text-field mono"
      type="text"
      aria-label={text.idLabel}
      placeholder={text.idPlaceholder}
      title={text.idHint}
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
      aria-label={text.nameLabel}
      placeholder={text.namePlaceholder}
      spellcheck="false"
      autocomplete="off"
      aria-invalid={typed ? 'true' : undefined}
      aria-describedby={typed || problem ? 'cloud-env-error' : undefined}
      oninput={() => (typed = '')}
      onkeydown={addKey}
    /><button
      type="button"
      class="icon-button small"
      aria-label={text.add}
      title={shared.addEnter}
      onclick={add}
    >
      <Icon name="plus" size={14} />
    </button>
  </div>
  {#if typed || problem}<p
      id="cloud-env-error"
      class="field-error"
      role="alert"
    >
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
