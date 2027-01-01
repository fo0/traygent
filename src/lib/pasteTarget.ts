/*
 * Ctrl+V anywhere in the panel: a copied folder path or GitHub repository
 * lands in the folder field without focusing it first (`App.svelte`).
 */
import { editsText } from './shortcuts';
import { classifyTarget, pastedPath } from './target';

/**
 * The folder or repository the clipboard text names, a folder as a Windows
 * path without Explorer's quotes; null for search text and for more than one
 * line, which name none.
 */
export function pastedTarget(text: string): string | null {
  const line = pastedPath(text) ?? text.trim();
  if (/[\r\n]/.test(line)) return null;
  const { kind } = classifyTarget(line);
  return kind === 'folder' || kind === 'repo' ? line : null;
}

export interface PasteActions {
  /** A dialog is open; a paste belongs to it. */
  blocked: () => boolean;
  /** Opens and focuses the folder field, its text selected; null without one. */
  field: () => HTMLInputElement | null;
}

/**
 * Window paste handler: a target replaces the folder field's text, as if
 * typed (one `input` event). A text field keeps its own paste, and any other
 * text does nothing.
 */
export function createTargetPaste(actions: PasteActions) {
  return (event: ClipboardEvent) => {
    if (event.defaultPrevented || editsText(event.target) || actions.blocked())
      return;
    const target = pastedTarget(
      event.clipboardData?.getData('text/plain') ?? '',
    );
    const field = target === null ? null : actions.field();
    if (target === null || !field) return;
    event.preventDefault();
    field.setRangeText(target, 0, field.value.length, 'end');
    field.dispatchEvent(new Event('input', { bubbles: true }));
  };
}
