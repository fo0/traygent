<script lang="ts">
  import { tick } from 'svelte';
  import FolderMenus from './FolderMenus.svelte';
  import Icon from './Icon.svelte';
  import RepoSuggestions from './RepoSuggestions.svelte';
  import { t } from './i18n';
  import { openingFocus, pressClosedPopup } from './menu';
  import { classifyTarget, matchTargets, pastePath, repoLabel } from './target';
  import type { RepoSummary } from './types';

  // The composer's target: a folder (typed, picked in the native dialog or
  // chosen from the recent folders) or a GitHub repository (pasted, typed as
  // owner/name or picked from the suggestions of search text).
  let {
    value = $bindable(),
    recents,
    repos,
    connected,
    error,
    onBrowse,
    onConnect,
    onFocus,
  }: {
    value: string;
    /** Distinct recent folders, newest first. */
    recents: readonly string[];
    /** The connected account's listing, newest push first. */
    repos: readonly RepoSummary[];
    connected: boolean;
    /** Id of the line that says why a start refused this text; marks the field. */
    error?: string | undefined;
    onBrowse: () => void;
    /** „GitHub verbinden …“: Settings → GitHub. */
    onConnect: () => void;
    /** The field got focus, e.g. to refresh a stale listing. */
    onFocus: () => void;
  } = $props();
  const LIST = 'folder-suggestions';
  const text = $derived(t().composer.folder);
  let menus = $state<ReturnType<typeof FolderMenus>>();
  let input = $state<HTMLInputElement>();
  /** Suggestions wanted: typing opens them, Escape, a pick and blur close them. */
  let suggest = $state(false);
  let active = $state(0);

  const target = $derived(classifyTarget(value));
  const found = $derived(
    target.kind === 'search'
      ? matchTargets(connected ? repos : [], recents, target.query)
      : { repos: [], folders: [] },
  );
  const matches = $derived(found.repos);
  /** Search text without an account offers „GitHub verbinden …“. */
  const connect = $derived(target.kind === 'search' && !connected);
  /** Recent folders whose name matches, after the repositories. */
  const folderMatches = $derived(found.folders);
  const head = $derived(connect ? 1 : matches.length);
  const count = $derived(head + folderMatches.length);
  const expanded = $derived(suggest && count > 0);
  const current = $derived(Math.min(active, count - 1));

  /** Focus into the field with the caret at the end, the suggestions closed. */
  export async function land() {
    if (!input || document.activeElement === input) return;
    input.focus();
    // The text may have changed right before: the caret goes behind the new one.
    await tick();
    input?.setSelectionRange(input.value.length, input.value.length);
  }
  /**
   * Text typed in a menu goes on behind the field's. No wait here, unlike
   * `land`: the browser enters the character right after the key's handlers.
   */
  function typeOn() {
    input?.focus();
    input?.setSelectionRange(input.value.length, input.value.length);
  }
  function choose(text: string) {
    value = text;
    void land();
  }
  /**
   * The option the keys moved onto, scrolled into view: in a low window the
   * list runs past the visible part of the panel. The pointer scrolls nothing:
   * the option would move away below it.
   */
  async function reveal() {
    await tick();
    document
      .getElementById(`${LIST}-${current}`)
      ?.scrollIntoView({ block: 'nearest' });
  }
  function pick(index: number) {
    suggest = false;
    if (index >= head) {
      const folder = folderMatches[index - head];
      if (folder) value = folder;
      return;
    }
    if (connect) return onConnect();
    const repo = matches[index];
    if (repo) value = repoLabel(repo);
  }
  /**
   * Combobox keys; Enter on an open list picks instead of starting. Escape
   * closes an open list first and clears the field on the next press (the
   * combobox pattern's optional clear), so a new target needs no Ctrl+A.
   * Without suggestions ↓/↑ open the recent folders; with a modifier they
   * stay the browser's (Shift selects).
   */
  function keydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    const opening = openingFocus(event.key);
    const step = opening === 'first' ? 1 : opening === 'last' ? -1 : 0;
    const plain = !event.shiftKey && !event.ctrlKey && !event.metaKey;
    if (step && count > 0) {
      event.preventDefault();
      if (!expanded) {
        suggest = true;
        active = step > 0 ? 0 : count - 1;
      } else active = (current + step + count) % count;
      void reveal();
    } else if (opening && plain && !event.isComposing && recents.length) {
      event.preventDefault();
      menus?.openFolders(opening, event.currentTarget);
    } else if (event.key === 'Enter' && expanded) {
      event.preventDefault();
      pick(current);
    } else if (event.key === 'Escape' && expanded) {
      event.preventDefault();
      event.stopPropagation();
      suggest = false;
    } else if (event.key === 'Escape' && value && !event.isComposing) {
      event.preventDefault();
      value = '';
    }
  }
</script>

<div class="folder-field">
  {#if target.kind === 'repo'}<span
      class="folder-kind"
      role="img"
      aria-label={text.repo(repoLabel(target.repo))}
      title={text.repo(repoLabel(target.repo))}
    >
      <Icon name="github" size={14} />
    </span>{/if}
  <input
    bind:this={input}
    bind:value
    class="folder-input"
    type="text"
    role="combobox"
    aria-label={text.name}
    aria-autocomplete="list"
    aria-expanded={expanded}
    aria-controls={expanded ? LIST : undefined}
    aria-activedescendant={expanded ? `${LIST}-${current}` : undefined}
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={error}
    placeholder={text.placeholder}
    title={value || text.shortcut(text.hint)}
    aria-keyshortcuts="Control+L"
    spellcheck="false"
    autocomplete="off"
    oninput={() => {
      suggest = true;
      active = 0;
    }}
    onkeydown={keydown}
    onpaste={pastePath}
    onfocus={() => onFocus()}
    onblur={() => {
      // A press elsewhere that closes the suggestions does nothing else.
      if (expanded) pressClosedPopup();
      suggest = false;
    }}
  />
  <FolderMenus
    bind:this={menus}
    {recents}
    {repos}
    {connected}
    onChoose={choose}
    onType={typeOn}
    {onConnect}
    onRefresh={onFocus}
  />
  <button
    type="button"
    class="icon-button small"
    aria-label={text.browse}
    title={text.browse}
    onclick={() => onBrowse()}
  >
    <Icon name="folder" size={15} />
  </button>
  {#if expanded}
    <RepoSuggestions
      id={LIST}
      repos={matches}
      {connect}
      folders={folderMatches}
      active={current}
      onPick={pick}
      onHover={(index) => (active = index)}
    />
  {/if}
</div>
