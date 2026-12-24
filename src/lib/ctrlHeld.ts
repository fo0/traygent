/*
 * Ctrl held down on its own: „Workspaces“ then shows the digit of each row
 * that Ctrl+digit starts (`shortcuts.ts`) in place of its ▶.
 */
import { readable } from 'svelte/store';

/** Longer than the Ctrl of a shortcut pressed in one go. */
export const CTRL_HELD_AFTER = 300;

/**
 * Reports `true` once Ctrl alone was down for `CTRL_HELD_AFTER`, and `false`
 * at any other key or press, its release, a window that loses the focus or a
 * hidden page. AltGr on a German keyboard is such another key: Windows sends
 * Ctrl, then AltGraph. Returns the function that stops watching.
 */
export function watchCtrl(
  report: (held: boolean) => void,
  view: EventTarget = window,
  page: EventTarget = document,
) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const end = () => {
    clearTimeout(timer);
    report(false);
  };
  const onKeydown = (event: Event) => {
    const { key, repeat, altKey, shiftKey, metaKey } = event as KeyboardEvent;
    // A held Ctrl repeats itself; that neither starts nor ends anything.
    if (key === 'Control' && repeat) return;
    end();
    if (key === 'Control' && !altKey && !shiftKey && !metaKey)
      timer = setTimeout(() => report(true), CTRL_HELD_AFTER);
  };
  const onKeyup = (event: Event) => {
    if ((event as KeyboardEvent).key === 'Control') end();
  };
  // Captured: a list that stops its own Escape ends it too.
  view.addEventListener('keydown', onKeydown, true);
  view.addEventListener('keyup', onKeyup, true);
  view.addEventListener('pointerdown', end, true);
  // Not captured, or every control that loses the focus would count.
  view.addEventListener('blur', end);
  page.addEventListener('visibilitychange', end);
  return () => {
    clearTimeout(timer);
    view.removeEventListener('keydown', onKeydown, true);
    view.removeEventListener('keyup', onKeyup, true);
    view.removeEventListener('pointerdown', end, true);
    view.removeEventListener('blur', end);
    page.removeEventListener('visibilitychange', end);
  };
}

/** Whether Ctrl is held on its own (`watchCtrl`), one watcher for all readers. */
export const ctrlHeld = readable(false, (set) => watchCtrl(set));
