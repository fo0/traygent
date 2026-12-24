/*
 * Focus that would fall to <body> when the control holding it leaves the
 * page: a „Workspaces“ row's „Profil wechseln“ goes once a removed profile
 * is fixed and no extra profile is left (#119), and the row's ▶ takes it. Or
 * when its row moves: a started row goes to the top (issue 230).
 */
import { untrack } from 'svelte';
import { focusLost } from './focus';

/**
 * Creates the component's effects (call it during component init): when
 * `present` turns false while `held` was true right before, `target` gets
 * the focus.
 */
export function handOffFocus(
  present: () => boolean,
  held: () => boolean,
  target: () => HTMLElement | undefined,
) {
  let had = false;
  // Before the DOM update: the control and its focus are still there.
  $effect.pre(() => {
    present();
    had = untrack(held);
  });
  $effect(() => {
    if (present() || !had) return;
    had = false;
    target()?.focus();
  });
}

/**
 * Creates the component's effects for „Workspaces“ (call it during component
 * init): moving a row's node drops its focus, so after `rows` changed the
 * same control takes it back, in the same row wherever that is now, or its
 * „⋯“ when the move closed the row's open menu. A control that is gone (a
 * removed or re-keyed row) and focus placed elsewhere are left alone. After a
 * key the row scrolls into view; a press never scrolls the list.
 */
export function keepRowFocus(
  list: () => HTMLElement | undefined,
  rows: () => unknown,
) {
  let held: HTMLElement | null = null;
  let pressed = false;
  $effect(() => {
    const node = list();
    const press = () => (pressed = true);
    const key = () => (pressed = false);
    node?.addEventListener('pointerdown', press, true);
    node?.addEventListener('keydown', key, true);
    return () => {
      node?.removeEventListener('pointerdown', press, true);
      node?.removeEventListener('keydown', key, true);
    };
  });
  // Before the DOM update, as above.
  $effect.pre(() => {
    rows();
    const active = document.activeElement as HTMLElement | null;
    held = untrack(list)?.contains(active) ? active : null;
  });
  $effect(() => {
    rows();
    if (!held?.isConnected || !focusLost()) return;
    const target = held.closest('[role="menu"]')
      ? held.closest('li')?.querySelector<HTMLElement>('.recent-more')
      : held;
    target?.focus({ preventScroll: pressed });
  });
}
