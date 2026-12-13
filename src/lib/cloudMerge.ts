/*
 * „Environments abrufen“ (ADR-0018 → Codex Cloud environments): how the
 * fetched list goes into the staged one. Nothing is removed and the default
 * stays; a known id takes the fetched name, new ids follow in server order
 * up to the cap, and what did not fit is counted, never cut silently.
 */
import { MAX_CLOUD_ENVIRONMENTS } from './codexCloud';
import type { CodexCloudEnvironment } from './types';

export interface CloudMerge {
  /** The staged list after the merge. */
  environments: CodexCloudEnvironment[];
  /** Id → the name it had before, for each entry the fetch renamed. */
  renamed: Record<string, string>;
  /** How many new ids were appended. */
  added: number;
  /** How many new ids the cap left out. */
  skipped: number;
}

export function mergeCloudEnvironments(
  staged: readonly CodexCloudEnvironment[],
  fetched: readonly CodexCloudEnvironment[],
  max = MAX_CLOUD_ENVIRONMENTS,
): CloudMerge {
  const environments = staged.map((entry) => ({ ...entry }));
  const known = new Map(environments.map((entry) => [entry.id, entry]));
  const renamed: Record<string, string> = {};
  let added = 0;
  let skipped = 0;
  for (const { id, name } of fetched) {
    const entry = known.get(id);
    if (entry) {
      if (entry.name !== name) {
        // A second answer for the same id keeps the first name as „before“.
        renamed[id] ??= entry.name;
        entry.name = name;
      }
    } else if (environments.length < max) {
      const next = { id, name };
      environments.push(next);
      known.set(id, next);
      added++;
    } else skipped++;
  }
  return { environments, renamed, added, skipped };
}

/** The warning that stays while entries were left out; empty when none were. */
export function skippedNotice(skipped: number, max = MAX_CLOUD_ENVIRONMENTS) {
  if (skipped <= 0) return '';
  return skipped === 1
    ? `1 Environment ausgelassen (höchstens ${max}).`
    : `${skipped} Environments ausgelassen (höchstens ${max}).`;
}

/** The line after a good read: what it found, or that the provider listed nothing usable. */
export function fetchedNotice(found: number, demo = false) {
  if (found <= 0) return 'Keine Environments gefunden.';
  return demo ? 'Environments abgerufen (Demo).' : 'Environments abgerufen.';
}
