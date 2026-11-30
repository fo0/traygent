/*
 * Focus that would fall to <body> when the control holding it leaves the
 * page: a „Workspaces“ row's „Profil wechseln“ goes once a removed profile
 * is fixed and no extra profile is left (#119), and the row's ▶ takes it.
 */
import { untrack } from 'svelte';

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
