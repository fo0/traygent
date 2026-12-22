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
 * - `newest`, the id of the newest notice, is scrolled into view when it
 *   changes, since a full strip scrolls.
 */
export function noticeStrip(node: HTMLElement, newest: number | undefined) {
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
  // Runs on a scroll and on a resize, whichever the browser reports first: a
  // shrunken strip has already pulled the list down, `at` is where it stood.
  function settle() {
    const height = node.offsetHeight;
    if (height < shown) {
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

  let last = newest;
  return {
    update(next: number | undefined) {
      if (next !== undefined && (last === undefined || next > last)) {
        const notice = node.lastElementChild as HTMLElement | null;
        if (notice) node.scrollTop = notice.offsetTop;
      }
      last = next;
    },
    destroy() {
      observer.disconnect();
      content.removeEventListener('scroll', settle);
    },
  };
}
