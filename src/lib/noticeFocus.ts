import { landing, usable } from './focus';

/** What had the focus before it moved into the notice strip. */
let before: HTMLElement | null = null;

/**
 * Remembers it for `focusAfterNotice`; the strip calls this on `focusin`.
 * Focus that came from nowhere forgets what an earlier notice remembered.
 */
export function rememberFocus(strip: HTMLElement, event: FocusEvent) {
  const from = event.relatedTarget;
  if (!(from instanceof HTMLElement)) before = null;
  else if (!strip.contains(from)) before = from;
}

/** The first control of the notice next to this one, after it first. */
export function neighbourNotice(node: HTMLElement) {
  for (const sibling of [node.nextElementSibling, node.previousElementSibling])
    if (sibling?.matches('.notice-banner'))
      return sibling.querySelector<HTMLElement>('button');
  return null;
}

/** Usable and not scrolled out of the content, whole or in part. */
function inView(target: HTMLElement | null) {
  if (!usable(target)) return false;
  const area = target!.closest('.content')?.getBoundingClientRect();
  if (!area) return true;
  const rect = target!.getBoundingClientRect();
  return rect.top >= area.top && rect.bottom <= area.bottom;
}

/**
 * Where focus goes when the notice holding it closes: the neighbour found
 * while it was still listed, if it is still there; else back to where it came
 * from, or to the page's landing when that is gone. Focus never lands out of
 * view, nor does the list jump to show it: the footer's button, the next
 * control after the strip, takes it then.
 */
export function focusAfterNotice(neighbour: HTMLElement | null) {
  if (neighbour?.isConnected) {
    // Moving on inside the strip: where the focus came from stays known.
    const from = before;
    neighbour.focus();
    before = from;
    return;
  }
  const back = before?.isConnected ? before : landing();
  const footer = document.querySelector<HTMLElement>('.app-footer button');
  const next = [back, footer].find(inView);
  if (next) next.focus({ preventScroll: true });
  else landing()?.focus();
}
