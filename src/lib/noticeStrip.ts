import { rememberFocus } from './noticeFocus';

/** Free space kept under a control scrolled up from behind the strip. */
const EDGE = 4;

/**
 * Svelte action for the notice strip under the scrolling `.content` before it.
 * The strip takes its height from the bottom of that area, so no row moves
 * when it grows; this keeps the rest of the promise:
 * - the control with focus is never left behind a strip that just grew;
 * - a strip that shrinks while the list stands at its end leaves the room it
 *   had (`--strip-room`, the content's bottom padding), else the rows would
 *   drop under the pointer; scrolling up uses that room up again;
 * - a new notice, warning or error is scrolled into view, since a full strip
 *   scrolls;
 * - focus that moved into the strip finds its way back (`noticeFocus.ts`).
 */
export function noticeStrip(node: HTMLElement) {
  const content = node.previousElementSibling as HTMLElement;
  let shown = node.offsetHeight;
  let at = content.scrollTop;
  let room = 0;

  /** The room below the list that `top` needs, as things stand. */
  const needed = (top: number) =>
    Math.max(0, room + top + content.clientHeight - content.scrollHeight);
  function setRoom(next: number) {
    if (next === room) return;
    room = next;
    content.style.setProperty('--strip-room', `${room}px`);
  }
  /** Scrolls on by what the grown strip cut off the focused control. */
  function uncover(grown: number) {
    const active = document.activeElement;
    if (!active || !content.contains(active)) return;
    const bottom = content.getBoundingClientRect().bottom;
    const rect = active.getBoundingClientRect();
    if (rect.bottom > bottom && rect.top < bottom + grown)
      content.scrollTop += Math.ceil(rect.bottom - bottom) + EDGE;
  }
  /**
   * A shrunken strip pulled the list down from `at` to its new end. A list
   * that stands anywhere else was scrolled, or still scrolls smoothly.
   */
  const clamped = () =>
    content.scrollTop < at &&
    content.scrollTop >= content.scrollHeight - content.clientHeight - 1;
  // Runs on a scroll and on a resize, whichever the browser reports first.
  function settle() {
    const height = node.offsetHeight;
    if (height < shown && clamped()) {
      setRoom(needed(at));
      content.scrollTop = at;
    } else {
      if (height > shown) uncover(height - shown);
      setRoom(Math.min(room, needed(content.scrollTop)));
    }
    shown = height;
    at = content.scrollTop;
  }
  const observer = new ResizeObserver(settle);
  observer.observe(node);
  content.addEventListener('scroll', settle);

  /** Scrolls the strip as far as `notice` needs, its first line first. */
  function reveal(notice: HTMLElement) {
    const end = notice.offsetTop + notice.offsetHeight + EDGE;
    if (end > node.scrollTop + node.clientHeight)
      node.scrollTop = end - node.clientHeight;
    if (notice.offsetTop - EDGE < node.scrollTop)
      node.scrollTop = notice.offsetTop - EDGE;
  }
  // What came with one update, the newest first and the most serious last, so
  // that one is sure to be in view. A changed text counts as new.
  const added = new MutationObserver((records) => {
    const fresh = new Set<HTMLElement>();
    for (const { type, target, addedNodes } of records)
      for (const item of type === 'childList' ? addedNodes : [target]) {
        const element = item instanceof Element ? item : item.parentElement;
        const notice = element?.closest<HTMLElement>('.alert');
        if (notice?.isConnected) fresh.add(notice);
      }
    const subtle = (notice: HTMLElement) =>
      Number(notice.classList.contains('subtle'));
    [...fresh]
      .reverse()
      .sort((a, b) => subtle(b) - subtle(a))
      .forEach(reveal);
  });
  added.observe(node, { childList: true, characterData: true, subtree: true });

  const onFocus = (event: FocusEvent) => rememberFocus(node, event);
  node.addEventListener('focusin', onFocus);
  return {
    destroy() {
      observer.disconnect();
      added.disconnect();
      node.removeEventListener('focusin', onFocus);
      content.removeEventListener('scroll', settle);
    },
  };
}
