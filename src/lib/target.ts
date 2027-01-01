/*
 * The composer's one field for a folder or a GitHub repository
 * (docs/SPEC.md → Repositories, docs/adr/0005). The panel classifies while
 * the user types; Rust classifies again and has the last word. Shared test
 * vectors: fixtures/targets.json.
 */
import { folderName } from './agents';
import { t } from './i18n';
import type { GithubState, RepoRef, RepoSummary } from './types';
import { WINDOWS_ABSOLUTE } from './validation';

export type Target =
  | { kind: 'empty' }
  | { kind: 'folder'; folder: string }
  | { kind: 'repo'; repo: RepoRef }
  | { kind: 'search'; query: string };

/** At most this many suggestions under the field. */
const SUGGESTION_LIMIT = 8;
/** A listing older than this is read again when the field gets focus. */
export const LISTING_MAX_AGE = 15 * 60_000;

/**
 * 1–39 of `A-Za-z0-9-_`, no leading or trailing `-` or `_`, at most one `_`
 * (the `<name>_<shortcode>` login of an Enterprise Managed User).
 */
const OWNER =
  /^(?=.{1,39}$)[A-Za-z0-9](?:[A-Za-z0-9-]*(?:_[A-Za-z0-9-]*)?[A-Za-z0-9])?$/;
const NAME = /^[A-Za-z0-9._-]{1,100}$/;
const URL =
  /^(?:https?:\/\/)?(?:www\.)?github\.com\/([^/?#\s]+)\/([^/?#\s]+)(?:[/?#]\S*)?$/i;
const SSH = /^git@github\.com:([^/\s]+)\/([^/\s]+)$/i;
const BARE = /^([^/\s]+)\/([^/\s]+)$/;

/** A valid repository, the name without its `.git` suffix; null otherwise. */
export function repoRef(owner: string, rawName: string): RepoRef | null {
  const name = rawName.replace(/\.git$/, '');
  if (!OWNER.test(owner) || !NAME.test(name)) return null;
  if (name === '.' || name === '..') return null;
  return { owner, name };
}

/** Classifies the trimmed text of the folder field. */
export function classifyTarget(input: string): Target {
  const text = input.trim();
  if (!text) return { kind: 'empty' };
  if (WINDOWS_ABSOLUTE.test(text)) return { kind: 'folder', folder: text };
  const match = URL.exec(text) ?? SSH.exec(text) ?? BARE.exec(text);
  const repo = match ? repoRef(match[1]!, match[2]!) : null;
  return repo ? { kind: 'repo', repo } : { kind: 'search', query: text };
}

/**
 * Pasted text without the double quotes around it, as Explorer's „Als Pfad
 * kopieren“ (Ctrl+Shift+C) copies a path; null when there are none to strip.
 */
export function unquotedPaste(text: string): string | null {
  return /^\s*"([^"]*[^"\s][^"]*)"\s*$/.exec(text)?.[1]?.trim() ?? null;
}

/** `file://<host>/<path>`; the host is empty for a drive of this PC. */
const FILE_LINK = /^file:\/\/([\w.$-]*)\/(.*)$/i;
/** `C:/…`, as a `file://` link names a drive. */
const LINK_DRIVE = /^([a-z]):\/(.*)$/i;
/** `mnt/c/…` (WSL), `cygdrive/c/…` or `c/…` (Git Bash), behind the first `/`. */
const POSIX_DRIVE = /^(?:mnt\/|cygdrive\/)?([a-z])\/([^/].*)$/i;
/** What no Windows folder name holds; a control character neither. */
const NO_WINDOWS_NAME = /[<>:"|?*\\]|\p{Cc}/u;

function decoded(text: string) {
  try {
    return decodeURIComponent(text);
  } catch {
    return '';
  }
}
/** `rest` with Windows' separators below `root`; null when Windows has no such name. */
const below = (root: string, rest: string) =>
  NO_WINDOWS_NAME.test(rest)
    ? null
    : root + rest.replace(/\/+$/, '').replaceAll('/', '\\');
const onDrive = (match: RegExpExecArray | null) =>
  match && below(`${match[1]!.toUpperCase()}:\\`, match[2]!);

/**
 * The Windows path of a folder as Git Bash, WSL or a `file://` link write it
 * (`/c/dev/app`, `/mnt/c/dev/app`, `file:///C:/My%20App`); null for any other
 * text, a path inside Linux (`/home/…`) and a name Windows cannot hold.
 */
export function windowsPath(text: string): string | null {
  const link = FILE_LINK.exec(text);
  if (!link)
    return text.startsWith('/')
      ? onDrive(POSIX_DRIVE.exec(text.slice(1)))
      : null;
  const host = link[1]!;
  const path = decoded(link[2]!);
  if (host && host.toLowerCase() !== 'localhost')
    return path ? below(`\\\\${host}\\`, path) : null;
  return onDrive(LINK_DRIVE.exec(path) ?? POSIX_DRIVE.exec(path));
}

/**
 * What a pasted folder lands as: without Explorer's quotes and as a Windows
 * path; null when it already is what it should be.
 */
export function pastedPath(text: string): string | null {
  const unquoted = unquotedPaste(text);
  return windowsPath(unquoted ?? text.trim()) ?? unquoted;
}

/**
 * Paste handler of the folder field: a path lands as `pastedPath` reads it,
 * as if typed (one `input` event); any other paste stays the browser's.
 * Behind text already there only quotes go: `/c/app` may go on with it.
 */
export function pastePath(
  event: ClipboardEvent & { currentTarget: HTMLInputElement },
) {
  const field = event.currentTarget;
  const end = field.value.length;
  const before = field.value.slice(0, field.selectionStart ?? end).trim();
  const text = (before ? unquotedPaste : pastedPath)(
    event.clipboardData?.getData('text/plain') ?? '',
  );
  if (text === null) return;
  event.preventDefault();
  field.setRangeText(
    text,
    field.selectionStart ?? end,
    field.selectionEnd ?? end,
    'end',
  );
  field.dispatchEvent(new Event('input', { bubbles: true }));
}

/** Why the native side would refuse this repository; empty when valid. */
export function repoProblem(repo: RepoRef) {
  return repoRef(repo.owner, repo.name)?.name === repo.name
    ? ''
    : t().composer.repoInvalid;
}

/** `<clone root>\<owner>\<name>`, the folder a repository start uses. */
export function cloneFolder(root: string, repo: RepoRef) {
  return `${root.trim().replace(/[\\/]+$/, '')}\\${repo.owner}\\${repo.name}`;
}

/** `owner/name`, the field text of a repository. */
export const repoLabel = (repo: RepoRef) => `${repo.owner}/${repo.name}`;

/** Why a start cannot use this field text yet; empty when it can. */
export function targetProblem(target: Target) {
  if (target.kind === 'empty') return t().composer.start.chooseFolder;
  if (target.kind === 'search') return t().composer.start.chooseTarget;
  return '';
}

const wordsOf = (query: string) =>
  query.toLowerCase().split(/\s+/).filter(Boolean);

/** A shorter word would find too much by its letters alone. */
const MIN_LETTERS = 3;
/** Where a word of a name starts: its start, after `-_.` or a space, a hump. */
const WORD_START =
  /(?<=^|[-_. ])[^-_. ]|(?<=[\p{Ll}\d])\p{Lu}|(?<=\p{Lu})\p{Lu}(?=\p{Ll})/gu;

/**
 * Whether `name` has the letters of `word` in order, the first one at a word
 * start: „rwatch“ finds `repo-watch`. `word` is lower case.
 */
function spells(name: string, word: string) {
  if (word.length < MIN_LETTERS) return false;
  // The earliest start leaves the most letters behind it: no other one helps.
  const start = [...name.matchAll(WORD_START)].find(
    ([letter]) => letter.toLowerCase() === word[0],
  );
  if (!start) return false;
  let next = 0;
  for (const letter of name.slice(start.index).toLowerCase())
    if (letter === word[next]) next += 1;
  return next === word.length;
}

/**
 * The first `limit` items whose `text` holds every word of the query,
 * case-insensitive, in their order. When none does and `letters` allows it,
 * those whose `name` has every word's letters in order (`spells`).
 */
function matching<T>(
  items: readonly T[],
  query: string,
  { text, name = text }: { text: (item: T) => string; name?: typeof text },
  limit: number,
  letters: boolean,
): T[] {
  const words = wordsOf(query);
  const found: T[] = [];
  for (const item of items) {
    if (found.length >= limit) return found;
    const part = text(item).toLowerCase();
    if (words.every((word) => part.includes(word))) found.push(item);
  }
  if (found.length || !letters) return found;
  return items
    .filter((item) => words.every((word) => spells(name(item), word)))
    .slice(0, limit);
}

/**
 * The listing's repositories whose `owner/name` holds every word of the
 * query, else whose name spells it, in listing order (newest push first).
 */
export const matchRepos = (
  repos: readonly RepoSummary[],
  query: string,
  limit = SUGGESTION_LIMIT,
  letters = true,
) =>
  matching(
    repos,
    query,
    { text: repoLabel, name: (repo) => repo.name },
    limit,
    letters,
  );

/** At most this many recent folders under the repository suggestions. */
const FOLDER_SUGGESTION_LIMIT = 3;

/**
 * The recent folders whose folder name (the last segment, rule 3) holds
 * every word of the query, else spells it, in their order (newest first).
 */
export const matchFolders = (
  folders: readonly string[],
  query: string,
  limit = FOLDER_SUGGESTION_LIMIT,
  letters = true,
) =>
  query.trim()
    ? matching(folders, query, { text: folderName }, limit, letters)
    : [];

/**
 * What search text suggests: repositories, then recent folders. A folder that
 * holds the words never stands under repositories that only spell them (Enter
 * picks the first), nor the other way round.
 */
export function matchTargets(
  repos: readonly RepoSummary[],
  folders: readonly string[],
  query: string,
) {
  const pick = (letters: boolean) => ({
    repos: matchRepos(repos, query, undefined, letters),
    folders: matchFolders(folders, query, undefined, letters),
  });
  const held = pick(false);
  return held.repos.length || held.folders.length ? held : pick(true);
}

/** A connected account whose listing is older than 15 minutes and not loading. */
export function listingStale(github: GithubState, now = Date.now()) {
  if (!github.account || github.loading) return false;
  const listed = github.listedAt ? Date.parse(github.listedAt) : NaN;
  return Number.isNaN(listed) || now - listed > LISTING_MAX_AGE;
}
