<script lang="ts">
  import Icon from './Icon.svelte';
  import { folderName, parentPath } from './agents';
  import { t } from './i18n';
  import { repoLabel } from './target';
  import type { RepoSummary } from './types';

  // The folder field's listbox: matching repositories, or without an account
  // the one entry that leads to Settings → GitHub, then matching recent
  // folders. Keys stay on the field (combobox pattern); a press keeps the
  // field's focus, a click picks. Indexes run on from the repositories.
  let {
    id,
    repos,
    connect,
    folders,
    active,
    onPick,
    onHover,
  }: {
    id: string;
    repos: readonly RepoSummary[];
    /** No account: „GitHub verbinden …“ instead of repositories. */
    connect: boolean;
    /** Matching recent folders, listed after the repositories. */
    folders: readonly string[];
    active: number;
    onPick: (index: number) => void;
    onHover: (index: number) => void;
  } = $props();

  const keepFocus = (event: MouseEvent) => event.preventDefault();
  const text = $derived(t().composer.folder);
  const title = (repo: RepoSummary) =>
    [repo.private && text.private, repo.description]
      .filter(Boolean)
      .join(' · ') || undefined;
</script>

<ul
  class="menu repo-suggestions"
  role="listbox"
  {id}
  aria-label={text.suggestions}
>
  {#if connect}
    <li
      id={`${id}-0`}
      role="option"
      tabindex="-1"
      class="menu-item"
      aria-selected={active === 0}
      onmousedown={keepFocus}
      onclick={() => onPick(0)}
      onkeydown={() => {}}
    >
      <Icon name="github" size={14} />{text.connect}
    </li>
  {:else}
    {#each repos as repo, index (repoLabel(repo))}
      <li
        id={`${id}-${index}`}
        role="option"
        tabindex="-1"
        class="menu-item"
        aria-selected={active === index}
        aria-label={`${repoLabel(repo)}${repo.private ? text.privateSuffix : ''}`}
        title={title(repo)}
        onmousedown={keepFocus}
        onmousemove={() => onHover(index)}
        onclick={() => onPick(index)}
        onkeydown={() => {}}
      >
        <Icon name={repo.private ? 'lock' : 'repo'} size={14} /><span
          class="repo-label"
        >
          <span class="repo-owner">{repo.owner}/</span>{repo.name}
        </span>
      </li>
    {/each}
  {/if}
  {#each folders as folder, offset (folder)}
    {@const index = (connect ? 1 : repos.length) + offset}
    <li
      id={`${id}-${index}`}
      role="option"
      tabindex="-1"
      class="menu-item"
      aria-selected={active === index}
      aria-label={folder}
      title={folder}
      onmousedown={keepFocus}
      onmousemove={() => onHover(index)}
      onclick={() => onPick(index)}
      onkeydown={() => {}}
    >
      <Icon name="folder" size={14} /><span class="menu-text">
        <span>{folderName(folder)}</span><span class="menu-meta">
          {parentPath(folder)}
        </span>
      </span>
    </li>
  {/each}
</ul>
