import { editsText } from './shortcuts';

/** Whether the press is on text the user selected, e.g. to copy a path. */
function onSelection(target: EventTarget | null) {
  const selection = getSelection();
  return (
    !!selection &&
    !selection.isCollapsed &&
    target instanceof Node &&
    selection.containsNode(target, true)
  );
}

/**
 * The webview's own menu („Refresh“, „Save as“, „Print“) belongs to a web
 * page: its „Refresh“ would drop open dialogs and typed text, which is why the
 * reload keys are caught as well (`shortcuts.ts`). A text field and selected
 * text keep it for cut, copy and paste; what opened a menu of its own already
 * stopped it. The browser demo keeps the browser's.
 */
export function blockBrowserMenu(event: MouseEvent) {
  if (event.defaultPrevented) return;
  if (editsText(event.target) || onSelection(event.target)) return;
  event.preventDefault();
}
