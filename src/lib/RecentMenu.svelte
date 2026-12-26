<script module lang="ts">
  /** Where a context menu opens (`contextMenu`). */
  export type MenuPlace = { x: number } | { opener: HTMLElement };

  /**
   * A context menu asked for by its key or Shift+F10, not at a pointer:
   * Chromium reports those as a mouse without a button, a long press as touch.
   */
  const byKey = (event: MouseEvent) =>
    event.button !== 2 &&
    !['touch', 'pen'].includes((event as PointerEvent).pointerType);

  /**
   * Svelte action for the row: a right-click, the context-menu key and
   * Shift+F10 on it run `open` with where the menu goes — `x` at the pointer,
   * or `opener`, the control that had the focus when a key asked. In a popup
   * of the row that is open they do nothing. Listens to `contextmenu` alone:
   * Windows sends it on mouse-up, after the press closed an open menu, Linux
   * on mouse-down, and the keys send it as well.
   */
  export function contextMenu(
    node: HTMLElement,
    open: (at: MenuPlace) => void,
  ) {
    let current = open;
    const onMenu = (event: MouseEvent) => {
      event.preventDefault();
      const target = event.target as HTMLElement;
      if (target.closest('[role="menu"], [role="listbox"]')) return;
      current(byKey(event) ? { opener: target } : { x: event.clientX });
    };
    node.addEventListener('contextmenu', onMenu);
    return {
      update(next: (at: MenuPlace) => void) {
        current = next;
      },
      destroy() {
        node.removeEventListener('contextmenu', onMenu);
      },
    };
  }
</script>

<script lang="ts">
  import type { Action } from 'svelte/action';
  import Icon from './Icon.svelte';
  import type { MoveGoal } from './devDrive';
  import { landing } from './focus';
  import { t } from './i18n';
  import { menu, openingFocus, type MenuFocus } from './menu';
  import { startRunning } from './rowStart';

  // „⋯“ of a „Workspaces“ row and its menu, also opened by a right-click or
  // the context-menu key anywhere on the row (`contextMenu`). Both sit above
  // the start's hit area (26-recent-rows.css).
  let {
    name,
    launching,
    continueOff,
    onContinue,
    onEdit,
    moveTo,
    onMove,
    onOpenFolder,
    onCopyFolder,
    onRemove,
  }: {
    /** The row's folder name. */
    name: string;
    /** A start runs; what changes the row waits for it. */
    launching: boolean;
    /** Why „Fortsetzen“ is off, `''` when it is on. */
    continueOff: string;
    /** „Fortsetzen“: the folder's last session; absent where none can be. */
    onContinue?: ((event: MouseEvent) => void) | undefined;
    onEdit: () => void;
    /** What „… verschieben …“ names; without one it does not show. */
    moveTo: MoveGoal | undefined;
    onMove: () => void;
    onOpenFolder: () => void;
    onCopyFolder: () => void;
    onRemove: () => Promise<void>;
  } = $props();
  const text = $derived(t().dashboard.row);

  let open = $state(false);
  let initial = $state<MenuFocus>('first');
  /** Where a right-click or key asked for it; null under „⋯“. */
  let at = $state.raw<MenuPlace | null>(null);
  let trigger = $state<HTMLButtonElement>();
  let list = $state<HTMLElement>();
  /** The control a key opened it from: focus goes back there, else to „⋯“. */
  const opener = $derived(at && 'opener' in at ? at.opener : undefined);

  function show(focus: MenuFocus, place: MenuPlace | null = null) {
    at = place;
    initial = focus;
    // A right-click on „⋯“ moves the open menu; the press took its focus.
    if (open) list?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    open = true;
  }
  /** Opens the menu where a right-click or the context-menu key asked. */
  export function openAt(place: MenuPlace) {
    show('first', place);
  }

  /**
   * Directly under the row, or above it when it would run past the bottom of
   * the list; its left edge at the pointer as far as the row's width allows.
   * Runs before `menu` focuses an item, so nothing scrolls first.
   */
  const place: Action<HTMLElement, MenuPlace | null> = (node, first) => {
    const put = (where: MenuPlace | null) => {
      const bottom = node.closest('.content')?.getBoundingClientRect().bottom;
      node.classList.remove('up');
      if (bottom !== undefined && node.getBoundingClientRect().bottom > bottom)
        node.classList.add('up');
      const row = node.closest('li')?.getBoundingClientRect().left ?? 0;
      const pointer = where && 'x' in where;
      node.style.right = pointer ? 'auto' : '';
      node.style.left = pointer
        ? `min(${where.x - row}px, 100% - ${node.offsetWidth}px)`
        : '';
    };
    put(first);
    return { update: put };
  };

  function choose(action: () => void) {
    open = false;
    (opener?.isConnected ? opener : trigger)?.focus();
    action();
  }
  /** Focus moves to the neighbouring row first; the removed row is gone. */
  async function remove() {
    if (launching) return;
    // Focus leaves the menu first, so closing it never drops focus.
    trigger?.focus();
    open = false;
    const row = trigger?.closest('li');
    const next = (
      row?.nextElementSibling ?? row?.previousElementSibling
    )?.querySelector<HTMLElement>('.recent-more');
    await onRemove();
    (next?.isConnected ? next : landing())?.focus();
  }
</script>

<button
  bind:this={trigger}
  type="button"
  class="icon-button small recent-more"
  aria-label={text.actionsFor(name)}
  title={text.actions}
  aria-haspopup="menu"
  aria-expanded={open}
  onclick={() => (open ? (open = false) : show('first'))}
  onkeydown={(event) => {
    const focus = openingFocus(event.key);
    if (!focus) return;
    event.preventDefault();
    show(focus);
  }}
>
  <Icon name="more" size={16} />
</button>
{#if open}
  <div
    bind:this={list}
    class="menu row-menu"
    role="menu"
    aria-label={text.actionsFor(name)}
    use:place={at}
    use:menu={{ trigger, opener, initial, onClose: () => (open = false) }}
  >
    {#if onContinue}
      <button
        type="button"
        role="menuitem"
        class="menu-item"
        aria-disabled={continueOff ? 'true' : undefined}
        title={continueOff || `${text.continueTitle} (${text.shiftClick})`}
        onclick={(event) => !continueOff && choose(() => onContinue(event))}
      >
        <Icon name="history" size={14} />{text.continue}
      </button>
    {/if}
    <button
      type="button"
      role="menuitem"
      class="menu-item"
      aria-disabled={launching ? 'true' : undefined}
      title={launching ? startRunning() : undefined}
      onclick={() => !launching && choose(onEdit)}
    >
      <Icon name="edit" size={14} />{text.edit}
    </button>
    {#if moveTo}
      <button
        type="button"
        role="menuitem"
        class="menu-item"
        aria-disabled={launching ? 'true' : undefined}
        title={launching ? startRunning() : undefined}
        onclick={() => !launching && choose(onMove)}
      >
        <Icon name="drive" size={14} />{moveTo === 'wsl'
          ? t().devDrive.wsl.menu
          : t().devDrive.menu}
      </button>
    {/if}
    <button
      type="button"
      role="menuitem"
      class="menu-item"
      onclick={() => choose(onOpenFolder)}
    >
      <Icon name="external" size={14} />{text.openFolder}
    </button>
    <button
      type="button"
      role="menuitem"
      class="menu-item"
      onclick={() => choose(onCopyFolder)}
    >
      <Icon name="copy" size={14} />{text.copyPath}
    </button>
    <button
      type="button"
      role="menuitem"
      class="menu-item danger"
      aria-disabled={launching ? 'true' : undefined}
      title={launching ? startRunning() : undefined}
      onclick={() => void remove()}
    >
      <Icon name="trash" size={14} />{text.remove}
    </button>
  </div>
{/if}
