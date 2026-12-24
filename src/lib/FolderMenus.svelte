<script lang="ts">
  import Icon from './Icon.svelte';
  import { folderName, parentPath } from './agents';
  import { t } from './i18n';
  import { menu, openingFocus, type MenuFocus } from './menu';
  import { repoLabel } from './target';
  import type { RepoSummary } from './types';

  // The folder field's two menus with their buttons: the recent folders and
  // the account's newest repositories. The field itself opens the first one
  // through `openFolders`.
  let {
    recents,
    repos,
    connected,
    onChoose,
    onType,
    onConnect,
    onRefresh,
  }: {
    /** Distinct recent folders, newest first; none, no button. */
    recents: readonly string[];
    /** The connected account's listing, newest push first. */
    repos: readonly RepoSummary[];
    connected: boolean;
    /** A folder or `owner/name` for the field. */
    onChoose: (text: string) => void;
    /** Text typed in an open menu: focuses the field, which takes it. */
    onType: () => void;
    /** „GitHub verbinden …“: Settings → GitHub. */
    onConnect: () => void;
    /** The GitHub menu opens: a stale listing is read again. */
    onRefresh: () => void;
  } = $props();
  const text = $derived(t().composer.folder);
  /** Repositories the GitHub menu lists: the newest pushes. */
  const RECENT_REPOS = 8;
  /** The open menu: recent folders or recent repositories. */
  let open = $state<'folders' | 'repos' | null>(null);
  let initial = $state<MenuFocus>('first');
  /** The field that opened the menu and gets the focus back; else the button. */
  let opener = $state<HTMLElement>();
  let trigger = $state<HTMLButtonElement>();
  let repoTrigger = $state<HTMLButtonElement>();

  const recentRepos = $derived(repos.slice(0, RECENT_REPOS));

  function openWith(
    menu: 'folders' | 'repos',
    focus: MenuFocus,
    from?: HTMLElement,
  ) {
    // The listing may be stale: refreshed like on the field's focus.
    if (menu === 'repos' && connected) onRefresh();
    initial = focus;
    opener = from;
    open = menu;
  }
  /** ↓/↑ in the field `from`: the recent folders at their first/last item. */
  export function openFolders(focus: MenuFocus, from: HTMLElement) {
    openWith('folders', focus, from);
  }
  /** A menu button: click toggles, ↓/↑ open at the first/last item. */
  function menuButton(menu: 'folders' | 'repos') {
    return {
      onclick: () => (open === menu ? (open = null) : openWith(menu, 'first')),
      onkeydown: (event: KeyboardEvent) => {
        const focus = openingFocus(event.key);
        if (!focus) return;
        event.preventDefault();
        openWith(menu, focus);
      },
    };
  }
  function choose(text: string) {
    open = null;
    onChoose(text);
  }
  function connectFromMenu() {
    open = null;
    onConnect();
  }
</script>

{#if recents.length}<button
    bind:this={trigger}
    type="button"
    class="icon-button small"
    aria-label={text.recent}
    title={text.recent}
    aria-haspopup="menu"
    aria-expanded={open === 'folders'}
    {...menuButton('folders')}
  >
    <Icon name="down" size={14} />
  </button>{/if}<button
  bind:this={repoTrigger}
  type="button"
  class="icon-button small"
  aria-label={text.repos}
  title={text.repos}
  aria-haspopup="menu"
  aria-expanded={open === 'repos'}
  {...menuButton('repos')}
>
  <Icon name="github" size={15} />
</button>
{#if open === 'folders'}
  <div
    class="menu folder-menu"
    role="menu"
    aria-label={text.recent}
    use:menu={{
      trigger,
      opener,
      initial,
      onType,
      onClose: () => (open = null),
    }}
  >
    {#each recents as folder (folder)}
      <button
        type="button"
        role="menuitem"
        class="menu-item"
        title={folder}
        onclick={() => choose(folder)}
      >
        <Icon name="folder" size={14} /><span class="menu-text">
          <span>{folderName(folder)}</span><span class="menu-meta">
            {parentPath(folder)}
          </span>
        </span>
      </button>
    {/each}
  </div>
{/if}
{#if open === 'repos'}
  <div
    class="menu folder-menu"
    role="menu"
    aria-label={text.repos}
    use:menu={{
      trigger: repoTrigger,
      initial,
      onType,
      onClose: () => (open = null),
    }}
  >
    {#if !connected}
      <button
        type="button"
        role="menuitem"
        class="menu-item"
        onclick={connectFromMenu}
      >
        <Icon name="github" size={14} />{text.connect}
      </button>
    {:else if recentRepos.length}
      {#each recentRepos as repo (repoLabel(repo))}
        <button
          type="button"
          role="menuitem"
          class="menu-item"
          aria-label={`${repoLabel(repo)}${repo.private ? text.privateSuffix : ''}`}
          title={repo.description || undefined}
          onclick={() => choose(repoLabel(repo))}
        >
          <Icon name={repo.private ? 'lock' : 'repo'} size={14} /><span
            class="repo-label"
          >
            <span class="repo-owner">{repo.owner}/</span>{repo.name}
          </span>
        </button>
      {/each}
    {:else}
      <!-- No listing (yet): the way to the account instead of a dead row. -->
      <button
        type="button"
        role="menuitem"
        class="menu-item"
        title={text.noRepos}
        onclick={connectFromMenu}
      >
        <Icon name="github" size={14} />{text.settings}
      </button>
    {/if}
  </div>
{/if}
