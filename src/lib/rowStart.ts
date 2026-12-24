import type { StartState } from './agents';
import { focusLost, landing } from './focus';
import { t } from './i18n';

/*
 * One start per press for a „Workspaces“ row. The whole row starts its session
 * (owner request, #17), so the second click of a double-click, a held Enter
 * or Space and a late second click on the same row never start it twice; the
 * guard and the cooldown follow RepoWatch's direct favorite start.
 */

/** How long a row refuses another start after its last start succeeded. */
export const RESTART_COOLDOWN = 1500;

/**
 * Why a row's „Bearbeiten …“ and „Entfernen“ are off while a start runs: the
 * start records its row when it settles (`record_launch`), which would undo
 * the edit or bring the removed row back.
 */
export const startRunning = () => t().dashboard.row.startRunning;

/**
 * Why a row’s „Fortsetzen“ is off, `''` when it can start: whatever holds its
 * ▶ back, and a missing CLI, which only ▶ offers to install.
 */
export function startOff(state: StartState, label: string, launching: boolean) {
  if (launching) return startRunning();
  if (state.kind === 'install') return t().dashboard.row.notInstalled(label);
  return state.kind === 'blocked' ? state.reason : '';
}

/** The second and later click of a multi-click; a key press reports 0. */
export const repeatClick = (event: { detail: number }) => event.detail > 1;

/** An auto-repeated Enter or Space on the row's start. */
export const repeatKey = (event: { key: string; repeat: boolean }) =>
  event.repeat && (event.key === 'Enter' || event.key === ' ');

/** Lets one start per row through: none while it runs, none in its cooldown. */
export class RestartGate {
  /** Row id → time until which its start stays refused. */
  #until = new Map<string, number>();
  #now: () => number;

  constructor(now: () => number = Date.now) {
    this.#now = now;
  }

  /**
   * Runs `start` for the row unless its start runs or cools down; false when
   * refused. A start that did not happen (refused, failed) leaves no cooldown.
   */
  run(id: string, start: () => Promise<boolean>): boolean {
    if ((this.#until.get(id) ?? 0) > this.#now()) return false;
    this.#until.set(id, Infinity);
    const settle = (started: boolean) => {
      if (started) this.#until.set(id, this.#now() + RESTART_COOLDOWN);
      else this.#until.delete(id);
    };
    void start().then(settle, () => settle(false));
    return true;
  }
}

/**
 * The row a key moves focus to from row `current`, or null for a key the list
 * leaves alone: ↑ and ↓ step by one and stop at the ends, Home and End jump
 * to the first and last row.
 */
export function rowStep(
  key: string,
  current: number,
  count: number,
): number | null {
  if (current < 0 || current >= count) return null;
  switch (key) {
    case 'ArrowDown':
      return Math.min(current + 1, count - 1);
    case 'ArrowUp':
      return Math.max(current - 1, 0);
    case 'Home':
      return 0;
    case 'End':
      return count - 1;
    default:
      return null;
  }
}

/** How long typed letters keep adding to one type-ahead search. */
const TYPEAHEAD_RESET = 700;

/**
 * The row whose name starts with the typed `query` (case-insensitive), or
 * null: the search runs from row `current` itself, so a longer prefix keeps a
 * row that still matches, and wraps at the end. One letter typed again and
 * again („t“, „tt“, …) steps through the rows starting with it instead.
 */
export function typeaheadRow(
  names: readonly string[],
  current: number,
  query: string,
): number | null {
  const typed = query.toLocaleLowerCase('de-DE');
  if (!typed || !names.length) return null;
  const repeated = [...typed].every((char) => char === typed[0]);
  const prefix = repeated ? typed[0]! : typed;
  const from = Math.max(current, 0) + (repeated ? 1 : 0);
  for (let step = 0; step < names.length; step++) {
    const index = (from + step) % names.length;
    if (names[index]!.toLocaleLowerCase('de-DE').startsWith(prefix))
      return index;
  }
  return null;
}

export interface RowKeyOptions {
  /** Entf on the start of row `index` (0-based): removes that row. */
  onDelete?: (index: number) => Promise<void>;
}

/**
 * Svelte action for the „Workspaces“ list: on a row's start, ↑ / ↓, Home and
 * End move focus to another row's start instead of scrolling, and typed
 * letters move it to the next row whose folder name starts with them (a
 * Space in the middle of such a search belongs to it and never starts the
 * row). Entf removes the row like its „Entfernen“ — once per press, one
 * removal at a time — and focus moves on to the neighbouring row's start.
 * Keys with a modifier pass, and „⋯“ keeps its own keys (its arrow keys open
 * its menu).
 */
export function rowKeys(node: HTMLElement, options: RowKeyOptions = {}) {
  let typed = '';
  let typedAt = -Infinity;
  let actions = options;
  let removing = false;
  /** Removes row `index`; focus follows only when it went with the row. */
  const remove = (starts: HTMLElement[], index: number) => {
    const target = starts[index]!;
    const next = starts[index + 1] ?? starts[index - 1];
    removing = true;
    void actions.onDelete?.(index).finally(() => {
      removing = false;
      if (target.isConnected || !focusLost()) return;
      (next?.isConnected ? next : landing())?.focus();
    });
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.isComposing) return;
    // Shift only types capitals into the search; Shift with ↑ / ↓ still passes.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const target = event.target;
    if (!(target instanceof HTMLElement) || !target.matches('.recent-start'))
      return;
    const starts = [...node.querySelectorAll<HTMLElement>('.recent-start')];
    const current = starts.indexOf(target);
    if (event.key === 'Delete' && !event.shiftKey && actions.onDelete) {
      event.preventDefault();
      // A held Entf removes one row, never the rows that move up after it.
      if (!event.repeat && !removing) remove(starts, current);
      return;
    }
    const now = Date.now();
    const searching = now - typedAt < TYPEAHEAD_RESET;
    if (event.key.length === 1 && (event.key !== ' ' || (searching && typed))) {
      event.preventDefault();
      typed = (searching ? typed : '') + event.key;
      typedAt = now;
      const names = starts.map(
        (start) =>
          start.closest('li')?.querySelector('.recent-name')?.textContent ?? '',
      );
      const next = typeaheadRow(names, current, typed);
      if (next !== null) starts[next]?.focus();
      return;
    }
    if (event.shiftKey) return;
    const next = rowStep(event.key, current, starts.length);
    if (next === null) return;
    event.preventDefault();
    starts[next]?.focus();
  };
  node.addEventListener('keydown', onKey);
  return {
    update(next: RowKeyOptions = {}) {
      actions = next;
    },
    destroy() {
      node.removeEventListener('keydown', onKey);
    },
  };
}

/**
 * Svelte action for a „Workspaces“ row: a part that sits above the start's
 * hit area only for a tooltip of its own (`data-start-through`, the
 * permission, #119) still starts the row when clicked, with the click's own
 * guards (`repeatClick`, `menu.ts → closedPopup`) in `start`.
 */
export function startThrough(
  node: HTMLElement,
  start: (event: MouseEvent) => void,
) {
  let current = start;
  const onClick = (event: MouseEvent) => {
    const target = event.target as Element | null;
    if (target?.closest?.('[data-start-through]')) current(event);
  };
  node.addEventListener('click', onClick);
  return {
    update(next: (event: MouseEvent) => void) {
      current = next;
    },
    destroy() {
      node.removeEventListener('click', onClick);
    },
  };
}
