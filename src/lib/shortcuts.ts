import { repeatKey } from './rowStart';

export type Shortcut =
  | { kind: 'refresh' }
  | { kind: 'folder' }
  | { kind: 'settings' }
  | { kind: 'undo' }
  | { kind: 'workspace'; index: number }
  | { kind: 'escape' };

type KeyPress = Pick<
  KeyboardEvent,
  'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'
>;

export interface ShortcutActions {
  /** A dialog is open; it owns the keyboard (Escape, focus trap). */
  blocked: () => boolean;
  /** Refreshes when the panel's refresh button would be enabled. */
  refresh: () => void;
  /**
   * Ctrl+L: focuses the composer's folder field, like a browser's address
   * bar; returns whether the field was there to take focus.
   */
  folder: () => boolean;
  /**
   * Ctrl+, : opens „Einstellungen“ as its gear button would; returns whether
   * the settings could open (they wait for the first snapshot).
   */
  settings: () => boolean;
  /**
   * Ctrl+Z outside a text field: runs the newest „Rückgängig“ still offered;
   * returns whether there was one.
   */
  undo: () => boolean;
  /**
   * Ctrl+1 … Ctrl+9: starts the „Workspaces“ row at `index` (0-based) as a
   * press on it would; returns whether that row exists.
   */
  workspace: (index: number) => boolean;
  /**
   * Escape on `target`; returns whether something handled it. Menus and
   * dialogs handle their own Escape before this runs.
   */
  escape: (target: EventTarget | null) => boolean;
}

/** A Latin letter by its key; other layouts fall back to the physical key. */
function isLetter(event: KeyPress, letter: string) {
  const key = event.key.toLowerCase();
  return /^[a-z]$/.test(key)
    ? key === letter
    : event.code === `Key${letter.toUpperCase()}`;
}

/** The comma by its key; non-Latin layouts fall back to the physical key. */
function isComma(event: KeyPress) {
  return /^[\x21-\x7e]$/.test(event.key)
    ? event.key === ','
    : event.code === 'Comma';
}

/** A digit 1–9 by its key; other layouts fall back to the physical key. */
function digit(event: KeyPress) {
  const match = /^[1-9]$/.test(event.key)
    ? event.key
    : /^Digit([1-9])$/.exec(event.code)?.[1];
  return match ? Number(match) : null;
}

/**
 * Ctrl+S (⌘S on a Mac keyboard), any layout: „Speichern“ of a staged dialog
 * (Einstellungen, „Bearbeiten …“). Never with Alt (AltGr types) or Shift.
 */
export function isSaveShortcut(event: KeyPress) {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    isLetter(event, 's')
  );
}

/**
 * Window handler of a staged dialog: Ctrl+S saves like „Speichern“, once per
 * press; never the webview's own save.
 */
export function saveOnShortcut(save: () => Promise<void>) {
  return (event: KeyboardEvent) => {
    if (!isSaveShortcut(event) || event.isComposing) return;
    event.preventDefault();
    if (!event.repeat) void save();
  };
}

/** Maps a key press to a panel shortcut, independent of focus and state. */
export function shortcutFor(event: KeyPress): Shortcut | null {
  const command = event.ctrlKey || event.metaKey;
  // Alt (and AltGr, reported as Ctrl+Alt on Windows) types characters.
  if (event.altKey) return null;
  if (event.key === 'F5' || (command && isLetter(event, 'r')))
    return { kind: 'refresh' };
  if (command && !event.shiftKey && isLetter(event, 'l'))
    return { kind: 'folder' };
  if (command && !event.shiftKey && isComma(event)) return { kind: 'settings' };
  if (command && !event.shiftKey && isLetter(event, 'z'))
    return { kind: 'undo' };
  const number = command && !event.shiftKey ? digit(event) : null;
  if (number) return { kind: 'workspace', index: number - 1 };
  if (!command && event.key === 'Escape') return { kind: 'escape' };
  return null;
}

/** Input types without text, so without an undo of their own. */
const NO_TEXT = ['button', 'checkbox', 'radio', 'range', 'color', 'file'];

/** A field with its own Ctrl+Z and menu: text inputs, text areas, editable content. */
export function editsText(target: EventTarget | null) {
  if (!target || !('tagName' in target)) return false;
  const node = target as HTMLElement;
  if (node.isContentEditable || node.tagName === 'TEXTAREA') return true;
  return (
    node.tagName === 'INPUT' &&
    !NO_TEXT.includes((node as HTMLInputElement).type)
  );
}

/** What Enter presses again with every key repeat. */
const isPressed = (target: EventTarget | null) =>
  !!(target as Element | null)?.closest?.('button, summary, a[href]');

/**
 * Window keydown handler for the panel shortcuts. A reload is always
 * suppressed, since it would drop open dialogs and typed input; while a dialog
 * is open nothing else runs. A held refresh key refreshes once, a held
 * workspace key starts once, and a held Enter or Space presses one button
 * once.
 */
export function createShortcuts(actions: ShortcutActions) {
  return (event: KeyboardEvent) => {
    // Another button may have the focus by now: the repeats would close the
    // dialog the key opened, answer its question or open it again.
    if (repeatKey(event) && isPressed(event.target)) event.preventDefault();
    const shortcut = shortcutFor(event);
    if (!shortcut) return;
    const handled = event.defaultPrevented;
    if (shortcut.kind === 'refresh') {
      event.preventDefault();
      // A held F5 repeats keydown; one refresh per press, not one per repeat.
      if (event.repeat) return;
    }
    // A held Ctrl+1 never starts a second session; a failed start leaves no
    // cooldown that would refuse the repeats.
    if (shortcut.kind === 'workspace' && event.repeat) {
      event.preventDefault();
      return;
    }
    // A text field keeps its own undo; a held Ctrl+Z restores one entry.
    if (shortcut.kind === 'undo' && (editsText(event.target) || event.repeat))
      return;
    if (handled || event.isComposing || actions.blocked()) return;
    if (shortcut.kind === 'refresh') actions.refresh();
    else if (shortcut.kind === 'folder') {
      if (actions.folder()) event.preventDefault();
    } else if (shortcut.kind === 'settings') {
      if (actions.settings()) event.preventDefault();
    } else if (shortcut.kind === 'undo') {
      if (actions.undo()) event.preventDefault();
    } else if (shortcut.kind === 'workspace') {
      if (actions.workspace(shortcut.index)) event.preventDefault();
    } else if (actions.escape(event.target)) event.preventDefault();
  };
}
