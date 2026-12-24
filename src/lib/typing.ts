/*
 * Typed characters in lists and menus: whether a key press types one, and the
 * type-ahead of the „Workspaces“ rows (`rowStart.ts`), the menus (`menu.ts`)
 * and the dropdowns (`Dropdown.svelte`).
 */

type TypedKey = Pick<
  KeyboardEvent,
  'key' | 'ctrlKey' | 'altKey' | 'metaKey' | 'isComposing'
>;

/**
 * This key press types a character: never a Space (it presses the item), a
 * key with Ctrl, Alt or Meta, or one inside an IME composition. AltGr types,
 * also where Windows reports it as Ctrl+Alt.
 */
export function typesText(event: TypedKey) {
  return (
    event.key.length === 1 &&
    event.key !== ' ' &&
    event.ctrlKey === event.altKey &&
    !event.metaKey &&
    !event.isComposing
  );
}

/** How long typed letters keep adding to one type-ahead search. */
const TYPEAHEAD_RESET = 700;

/** The letters typed so far in one list or menu. */
export class Typeahead {
  #typed = '';
  #at = -Infinity;
  #now: () => number;

  constructor(now: () => number = Date.now) {
    this.#now = now;
  }

  /**
   * The search with this key press added, or null for a key that is no part
   * of one: a named key, one with a modifier (Shift only types capitals), or
   * a Space that begins it; in the middle of a search a Space belongs to it.
   */
  add(event: TypedKey): string | null {
    if (event.ctrlKey || event.altKey || event.metaKey || event.isComposing)
      return null;
    const now = this.#now();
    const searching = now - this.#at < TYPEAHEAD_RESET;
    if (event.key.length !== 1 || (event.key === ' ' && !searching))
      return null;
    this.#typed = (searching ? this.#typed : '') + event.key;
    this.#at = now;
    return this.#typed;
  }
}

/**
 * The entry whose name starts with the typed `query` (case-insensitive), or
 * null: the search runs from entry `current` itself, so a longer prefix keeps
 * one that still matches, and wraps at the end. One letter typed again and
 * again („t“, „tt“, …) steps through the entries starting with it instead.
 */
export function typeaheadIndex(
  names: readonly string[],
  current: number,
  query: string,
): number | null {
  const typed = query.toLocaleLowerCase('de-DE');
  if (!typed || !names.length) return null;
  const repeated = [...typed].every((char) => char === typed[0]);
  const prefix = repeated ? typed[0]! : typed;
  const from = repeated ? current + 1 : Math.max(current, 0);
  for (let step = 0; step < names.length; step++) {
    const index = (from + step) % names.length;
    if (names[index]!.toLocaleLowerCase('de-DE').startsWith(prefix))
      return index;
  }
  return null;
}
