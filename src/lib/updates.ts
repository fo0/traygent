/** Panel-side update flow; the IPC payloads live in types.ts. */
import { shortDate } from './format';

export type UpdatePhase =
  | 'idle'
  | 'checking'
  | 'current'
  | 'available'
  | 'downloading'
  | 'verifying'
  | 'installing';

/** Which check found the known update: the schedule's or a click. */
export type FoundBy = 'background' | 'manual';

/**
 * Whether the panel asks the shell to install the known update by itself
 * (ADR-0020). Only a background find with the setting on, while nothing
 * else runs, and not for the version this session already declined or
 * failed; a manual „Nach Updates suchen“ keeps the offer. Idleness is the
 * shell's call (`updates/auto.rs → idle`).
 */
export function autoInstallDue(state: {
  on: boolean;
  version: string | null;
  foundBy: FoundBy | null;
  phase: UpdatePhase;
  declined: string | null;
}): boolean {
  return (
    state.on &&
    state.version !== null &&
    state.foundBy === 'background' &&
    state.phase === 'available' &&
    state.declined !== state.version
  );
}

/** A release's date in the app language, or an empty string when unknown or malformed. */
export function releaseDate(value: string | null): string {
  const date = value ? new Date(value) : null;
  return date && Number.isFinite(date.getTime()) ? shortDate(date) : '';
}

const MAX_BULLETS = 5;
const MAX_BULLET_CHARS = 120;
const BULLET = /^\s*[*-]\s+(.+)$/;
/** GitHub's generated suffix: ` by @user in https://…/pull/12`. */
const AUTHOR_SUFFIX =
  /\s+(?:by\s+@[\w.-]+(?:\[bot\])?\s+)?in\s+https?:\/\/\S+\s*$/i;

/** Markdown inline syntax as plain text: links keep their label, code and emphasis marks go. */
function plain(text: string): string {
  return text
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/`([^`]*)`/g, '$1')
    .replace(/(\*\*|\*|~~)(\S(?:.*?\S)?)\1/g, '$2')
    .replace(/\s+/g, ' ')
    .trim();
}

/**
 * Up to five short plain-text bullets from GitHub's generated release notes:
 * list items only, without author and pull-request suffix; headings,
 * „Full Changelog“ lines and the „New Contributors“ section are skipped.
 */
export function changelogSummary(notes: string): string[] {
  const bullets: string[] = [];
  let contributors = false;
  for (const line of notes.split(/\r?\n/)) {
    if (/^\s*#{1,6}\s/.test(line)) {
      contributors = /new contributors/i.test(line);
      continue;
    }
    const item = BULLET.exec(line)?.[1];
    if (!item || contributors || /full changelog/i.test(item)) continue;
    const text = plain(item.replace(AUTHOR_SUFFIX, ''));
    if (!text) continue;
    bullets.push(
      text.length > MAX_BULLET_CHARS
        ? `${text.slice(0, MAX_BULLET_CHARS - 1).trimEnd()}…`
        : text,
    );
    if (bullets.length === MAX_BULLETS) break;
  }
  return bullets;
}
