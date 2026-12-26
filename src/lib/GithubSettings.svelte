<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import GithubConnect from './GithubConnect.svelte';
  import Icon from './Icon.svelte';
  import InlineConfirm from './InlineConfirm.svelte';
  import { dateTime, errorMessage, plural } from './format';
  import type { GithubActions } from './githubActions.svelte';
  import { t } from './i18n';
  import type { SettingsDraft } from './settingsDraft.svelte';
  import type { GithubSource, Snapshot } from './types';

  // „GitHub“: the one account and its listing (immediate actions) and the
  // clone root (staged until „Speichern“).
  let {
    snapshot,
    draft,
    actions,
    onPickFolder,
  }: {
    snapshot: Snapshot;
    draft: SettingsDraft;
    actions: GithubActions;
    /** The native folder dialog; null when cancelled, rejects in the app language. */
    onPickFolder: (initial: string | null) => Promise<string | null>;
  } = $props();
  const SOURCES: Record<GithubSource, string> = {
    token: 'Token',
    gh: 'gh CLI',
  };
  const text = $derived(t().appSettings.github);
  const github = $derived(snapshot.github);
  const account = $derived(github.account);
  const listing = $derived(github.loading || actions.refreshing);
  const problem = $derived(draft.problem('github.cloneRoot'));
  let confirming = $state(false);
  let disconnecting = $state(false);
  let error = $state('');
  let picking = $state(false);
  let pickError = $state('');
  let section = $state<HTMLElement>();
  let trigger = $state<HTMLButtonElement>();
  let alive = true;
  onDestroy(() => (alive = false));

  // Connecting or disconnecting swaps the view under the focus: it moves to
  // the new view's first control instead of dropping to the page.
  let connected = untrack(() => !!snapshot.github.account);
  $effect(() => {
    const now = !!account;
    if (now === connected) return;
    connected = now;
    confirming = false;
    error = '';
    const focused = document.activeElement;
    if (focused && focused !== document.body && !section?.contains(focused))
      return;
    void tick().then(() =>
      section?.querySelector<HTMLElement>('button, input')?.focus(),
    );
  });

  async function disconnect() {
    disconnecting = true;
    error = '';
    try {
      await actions.disconnect();
    } catch (cause) {
      if (alive) error = errorMessage(cause);
    } finally {
      if (alive) disconnecting = false;
    }
  }
  /** The confirmation closes under the focus: it returns to „Trennen“. */
  function cancelDisconnect() {
    confirming = false;
    void tick().then(() => trigger?.focus());
  }
  /** „Ordner durchsuchen“: a picked folder is staged like a typed one. */
  async function pickCloneRoot() {
    if (picking) return;
    picking = true;
    pickError = '';
    const typed = draft.value.github.cloneRoot.trim();
    try {
      const picked = await onPickFolder(
        typed || github.defaultCloneRoot || null,
      );
      // The draft belongs to the dialog: a pick lands even if this tab went.
      if (picked) draft.value.github.cloneRoot = picked;
    } catch (cause) {
      if (alive) pickError = errorMessage(cause);
    } finally {
      if (alive) picking = false;
    }
  }
  async function refresh() {
    if (listing) return;
    error = '';
    try {
      await actions.refresh();
    } catch (cause) {
      if (alive) error = errorMessage(cause);
    }
  }
</script>

<section
  class="settings-group"
  aria-labelledby="github-account-heading"
  bind:this={section}
>
  <h3 id="github-account-heading">{text.account}</h3>
  {#if account}
    <div class="github-account">
      <span class="github-login">
        <Icon name="github" size={14} /><span>
          {account.login} · {SOURCES[account.source]}
        </span>
      </span>
      <span
        class="github-count"
        title={github.listedAt
          ? text.listedAt(dateTime(github.listedAt))
          : undefined}
      >
        {listing
          ? text.loading
          : plural(github.repos.length, text.repo, text.repos)}
      </span>
      <button
        type="button"
        class="text-button"
        class:spinning={listing}
        aria-disabled={listing ? 'true' : undefined}
        aria-busy={listing ? 'true' : undefined}
        onclick={() => void refresh()}
      >
        <Icon name="refresh" size={13} />{text.refresh}
      </button>
      <button
        type="button"
        class="text-button danger-text"
        bind:this={trigger}
        aria-expanded={confirming}
        onclick={() => (confirming = true)}
      >
        {text.disconnect}
      </button>
    </div>
    {#if confirming}<InlineConfirm
        id="github-disconnect"
        title={text.disconnectTitle(account.login)}
        text={text.disconnectText}
        confirmLabel={text.disconnect}
        busyLabel={text.disconnecting}
        busy={disconnecting}
        onConfirm={() => void disconnect()}
        onCancel={cancelDisconnect}
      />{/if}
    {#if github.error}<p class="github-warning" role="alert">
        <Icon name="warning" size={13} />{github.error}
      </p>{/if}
  {:else}
    <GithubConnect {actions} />
  {/if}
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
</section>
<div class="settings-group field-grid">
  <label for="github-clone-root">{text.cloneRoot}</label>
  <div class="field-cell">
    <div class="port-add">
      <input
        id="github-clone-root"
        class="text-field mono"
        type="text"
        spellcheck="false"
        autocomplete="off"
        placeholder={github.defaultCloneRoot || t().common.standard}
        title={text.cloneRootHint}
        aria-invalid={problem ? 'true' : undefined}
        aria-describedby={[
          problem && 'github-clone-root-error',
          pickError && 'github-clone-root-pick-error',
        ]
          .filter(Boolean)
          .join(' ') || undefined}
        oninput={() => (pickError = '')}
        bind:value={draft.value.github.cloneRoot}
      /><button
        type="button"
        class="icon-button small"
        aria-label={text.browseCloneRoot}
        title={text.browse}
        aria-disabled={picking ? 'true' : undefined}
        onclick={() => void pickCloneRoot()}
      >
        <Icon name="folder" size={15} />
      </button>
    </div>
    {#if problem}<p id="github-clone-root-error" class="field-error">
        {problem}
      </p>{/if}
    {#if pickError}<p
        id="github-clone-root-pick-error"
        class="field-error"
        role="alert"
      >
        {pickError}
      </p>{/if}
  </div>
</div>
