/*
 * What changed in the version that runs: an update installs by itself while
 * the panel is hidden (ADR-0020), so the changelog it was offered with is kept
 * for the Updates tab of the version it became. In localStorage like the
 * theme, and only on the way through an update: a first install has none.
 */
import type { UpdateInfo } from './types';
import { changelogSummary } from './updates';

export const CHANGES_KEY = 'traygent.changes.v1';
/** A found version may never be installed: the running one's stay that long. */
const KEPT = 5;

export interface VersionChanges {
  version: string;
  /** As `UpdateInfo.date`. */
  date: string | null;
  /** The bullets of `changelogSummary`, at least one. */
  changes: string[];
}
type ChangesStorage = Pick<Storage, 'getItem' | 'setItem'>;

function isChanges(value: unknown): value is VersionChanges {
  const { version, date, changes } = (value ?? {}) as Partial<VersionChanges>;
  return (
    typeof version === 'string' &&
    (date === null || typeof date === 'string') &&
    Array.isArray(changes) &&
    changes.length > 0 &&
    changes.every((change) => typeof change === 'string')
  );
}

/** Newest find last; anything missing or unreadable is none. */
function read(storage: ChangesStorage): VersionChanges[] {
  try {
    const value: unknown = JSON.parse(storage.getItem(CHANGES_KEY) ?? '[]');
    return Array.isArray(value) ? value.filter(isChanges) : [];
  } catch {
    return [];
  }
}

/** Keeps what a found update brings; notes without a bullet leave nothing. */
export function keepChanges(
  { version, date, notes }: UpdateInfo,
  storage?: ChangesStorage,
) {
  const changes = changelogSummary(notes);
  if (!changes.length) return;
  try {
    const target = storage ?? globalThis.localStorage;
    const others = read(target).filter((kept) => kept.version !== version);
    const list = [...others, { version, date, changes }].slice(-KEPT);
    target.setItem(CHANGES_KEY, JSON.stringify(list));
  } catch {
    // Without storage the tab shows the version alone, as before.
  }
}

/** What `version` brought, when this app updated to it. */
export function changesOf(version: string, storage?: ChangesStorage) {
  try {
    const list = read(storage ?? globalThis.localStorage);
    return list.find((kept) => kept.version === version);
  } catch {
    return undefined;
  }
}
