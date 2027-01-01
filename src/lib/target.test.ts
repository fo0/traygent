import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  LISTING_MAX_AGE,
  classifyTarget,
  listingStale,
  matchFolders,
  matchRepos,
  matchTargets,
  pastedPath,
  repoLabel,
  repoProblem,
  targetProblem,
  unquotedPaste,
  type Target,
} from './target';
import { setLang } from './i18n';
import type { GithubState, RepoSummary } from './types';

type Case = {
  input: string;
  kind: Target['kind'];
  owner?: string;
  name?: string;
  query?: string;
};
const { cases }: { cases: Case[] } = JSON.parse(
  readFileSync(join(process.cwd(), 'fixtures/targets.json'), 'utf8'),
);

/** The fixture's flat form of a classification. */
function flat(target: Target): Omit<Case, 'input'> {
  switch (target.kind) {
    case 'repo':
      return { kind: 'repo', ...target.repo };
    case 'search':
      return { kind: 'search', query: target.query };
    default:
      return { kind: target.kind };
  }
}

describe('classifyTarget', () => {
  it('has shared test vectors', () => expect(cases.length).toBeGreaterThan(20));

  it.each(cases.map((entry) => [JSON.stringify(entry.input), entry] as const))(
    'classifies %s as in fixtures/targets.json',
    (_, { input, ...expected }) => {
      expect(flat(classifyTarget(input))).toEqual(expected);
    },
  );

  it('keeps the trimmed folder path', () => {
    expect(classifyTarget('  C:\\dev\\app ')).toEqual({
      kind: 'folder',
      folder: 'C:\\dev\\app',
    });
  });

  it('checks owner and name lengths', () => {
    expect(classifyTarget(`${'a'.repeat(39)}/x`).kind).toBe('repo');
    expect(classifyTarget(`${'a'.repeat(40)}/x`).kind).toBe('search');
    expect(classifyTarget(`o/${'n'.repeat(100)}`).kind).toBe('repo');
    expect(classifyTarget(`o/${'n'.repeat(101)}`).kind).toBe('search');
    expect(classifyTarget('o/.git').kind).toBe('search');
    expect(classifyTarget(`${'a'.repeat(37)}_b/x`).kind).toBe('repo');
    expect(classifyTarget(`${'a'.repeat(38)}_b/x`).kind).toBe('search');
  });

  it('takes an Enterprise Managed User as owner, one underscore inside', () => {
    expect(repoProblem({ owner: 'mona_acme', name: 'tool' })).toBe('');
    for (const owner of ['_a', 'a_', 'a__b', 'a_b_c', 'a-_'])
      expect(repoProblem({ owner, name: 'tool' })).toBe(
        'Ungültiges Repository.',
      );
  });

  it('names what a start still needs', () => {
    expect(targetProblem(classifyTarget(''))).toBe('Ordner wählen');
    expect(targetProblem(classifyTarget('tray'))).toBe(
      'Ordner oder Repo wählen',
    );
    expect(targetProblem(classifyTarget('fo0/traygent'))).toBe('');
    expect(targetProblem(classifyTarget('C:\\x'))).toBe('');
    expect(repoLabel({ owner: 'fo0', name: 'traygent' })).toBe('fo0/traygent');
  });

  it('names it in English', () => {
    setLang('en');
    expect(targetProblem(classifyTarget('tray'))).toBe(
      'Choose a folder or repo',
    );
    expect(repoProblem({ owner: '_a', name: 'tool' })).toBe(
      'Invalid repository.',
    );
  });
});

const repo = (owner: string, name: string): RepoSummary => ({
  owner,
  name,
  private: false,
});

describe('unquotedPaste', () => {
  it("strips the quotes of Explorer's „Als Pfad kopieren“", () => {
    expect(unquotedPaste('"C:\\Users\\demo\\Mein Projekt"')).toBe(
      'C:\\Users\\demo\\Mein Projekt',
    );
    expect(unquotedPaste(' "\\\\server\\share\\app"\r\n')).toBe(
      '\\\\server\\share\\app',
    );
    expect(unquotedPaste('" owner/repo "')).toBe('owner/repo');
  });

  it('leaves everything else to the browser', () => {
    for (const text of [
      'C:\\dev\\app',
      '"C:\\dev\\app',
      'C:\\dev\\app"',
      '""',
      '"  "',
      '"C:\\a" "C:\\b"',
      'say "hi"',
      '',
    ])
      expect(unquotedPaste(text), text).toBeNull();
  });
});

describe('pastedPath', () => {
  it.each([
    // Git Bash, WSL and Cygwin.
    ['/c/dev/app', 'C:\\dev\\app'],
    ['/d/Mein Projekt/\n', 'D:\\Mein Projekt'],
    ['/mnt/c/Users/demo/app', 'C:\\Users\\demo\\app'],
    ['/cygdrive/e/app', 'E:\\app'],
    ['"/c/dev/Mein Projekt"', 'C:\\dev\\Mein Projekt'],
    // Links of a browser, an editor or a file manager.
    ['file:///C:/dev/Mein%20Projekt/', 'C:\\dev\\Mein Projekt'],
    ['file:///c:/', 'C:\\'],
    ['file:///c%3A/dev/app', 'C:\\dev\\app'],
    ['FILE://localhost/D:/app', 'D:\\app'],
    ['file:///mnt/c/dev/app', 'C:\\dev\\app'],
    ['file://server/share/app', '\\\\server\\share\\app'],
    [
      'file://wsl.localhost/Ubuntu/home/demo/app',
      '\\\\wsl.localhost\\Ubuntu\\home\\demo\\app',
    ],
    // Quotes alone go as before.
    ['"C:\\dev\\app"', 'C:\\dev\\app'],
  ])('reads %j as %j', (text, path) => expect(pastedPath(text)).toBe(path));

  it.each([
    'C:\\dev\\app',
    'c:/dev/app',
    '//server/share',
    'owner/repo',
    'https://github.com/acme/app',
    // No drive, or none of this PC.
    '/home/demo/app',
    '/mnt/data/app',
    '/c',
    '/c/',
    '/dev/app',
    'file:///home/demo/app',
    'file://server/',
    // No name Windows can hold, a broken escape, more than one line.
    '/c/dev/a:b',
    '/c/dev/a\\ b',
    'file:///C:/a%5Cb',
    'file:///C:/a%0Ab',
    'file:///C:/100%',
    '/c/dev/a\n/c/dev/b',
    '',
  ])('leaves %j alone', (text) => expect(pastedPath(text)).toBeNull());
});

describe('matchFolders', () => {
  const folders = [
    'C:\\Users\\demo\\Projekte\\traygent',
    'D:\\Arbeit\\kunden-portal',
    'C:\\Users\\demo\\Projekte\\agent-tools',
    'D:\\Tray\\notes',
  ];

  it('needs every word in the folder name, case-insensitive, in order', () => {
    expect(matchFolders(folders, 'TRAY')).toEqual([folders[0]]);
    expect(matchFolders(folders, 'kunden  portal')).toEqual([folders[1]]);
    // The parent path does not count: „demo“ and „Tray“ are only parents.
    expect(matchFolders(folders, 'demo')).toEqual([]);
    expect(matchFolders(folders, 'notes tray')).toEqual([]);
    expect(matchFolders(folders, 't')).toEqual(folders.slice(0, 3));
    expect(matchFolders(folders, '  ')).toEqual([]);
  });

  it('keeps at most the limit', () => {
    expect(matchFolders(folders, 'e', 2)).toEqual(folders.slice(0, 2));
  });
});

describe('matchRepos', () => {
  const repos = [
    repo('demo-user', 'traygent'),
    repo('demo-org', 'Tray-Tools'),
    repo('demo-user', 'repo-watch'),
    repo('other', 'agent-tray'),
  ];

  it('needs every word in owner/name, case-insensitive, in listing order', () => {
    expect(matchRepos(repos, 'TRAY').map(repoLabel)).toEqual([
      'demo-user/traygent',
      'demo-org/Tray-Tools',
      'other/agent-tray',
    ]);
    expect(matchRepos(repos, 'tray  demo').map(repoLabel)).toEqual([
      'demo-user/traygent',
      'demo-org/Tray-Tools',
    ]);
    expect(matchRepos(repos, 'user/repo').map(repoLabel)).toEqual([
      'demo-user/repo-watch',
    ]);
    expect(matchRepos(repos, 'nothing')).toEqual([]);
  });

  it('keeps at most the limit', () => {
    const many = Array.from({ length: 20 }, (_, i) => repo('o', `r${i}`));
    expect(matchRepos(many, 'r')).toHaveLength(8);
    expect(matchRepos(many, 'r', 3).map((r) => r.name)).toEqual([
      'r0',
      'r1',
      'r2',
    ]);
  });
});

describe('letters in order, when nothing holds the words', () => {
  const names = (list: string[], query: string) =>
    matchRepos(
      list.map((name) => repo('demo-org', name)),
      query,
    ).map((found) => found.name);

  it('finds a name by its letters, from the start of a word', () => {
    expect(names(['traygent', 'repo-watch'], 'rwatch')).toEqual(['repo-watch']);
    expect(names(['traygent', 'repo-watch'], 'TGENT')).toEqual(['traygent']);
    expect(names(['traygent', 'repo-watch'], 'wtch')).toEqual(['repo-watch']);
    for (const name of [
      'my_design',
      'my.design',
      'my design',
      'myDesign',
      'MYDesign',
      'my2Design',
    ])
      expect(names([name], 'dsgn'), name).toEqual([name]);
    // Every word on its own, in any order.
    expect(names(['repo-watch', 'repo-tools'], 'wtch rpo')).toEqual([
      'repo-watch',
    ]);
  });

  it('leaves out what does not spell it', () => {
    for (const query of [
      'rw', // too short
      'rwatch xy', // one word too short and missing
      'rwatch re', // one word too short to go by its letters
      'eatch', // starts inside a word
      'atch wrp', // no word start, wrong order
      'watchr', // the r comes before
      'rwatchh', // a letter too many
      'dowatch', // the owner does not count
      'demo rwatch',
    ])
      expect(names(['repo-watch'], query), query).toEqual([]);
    expect(names(['mydesign'], 'dsgn')).toEqual([]);
    expect(names(['MYDESIGN'], 'dsgn')).toEqual([]);
  });

  it('comes only after the words, keeps the order and the limit', () => {
    expect(names(['tidy-ray', 'tray'], 'tray')).toEqual(['tray']);
    expect(names(['tidy-ray', 'the-array'], 'tray')).toEqual([
      'tidy-ray',
      'the-array',
    ]);
    const many = Array.from({ length: 20 }, (_, i) => repo('o', `re-po${i}`));
    expect(matchRepos(many, 'rpo').map((r) => r.name)).toEqual(
      many.slice(0, 8).map((r) => r.name),
    );
  });

  it('takes the folder name alone, not its path', () => {
    const folders = ['C:\\Tools\\repo-watch', 'D:\\repo-watch\\notes'];
    expect(matchFolders(folders, 'rwatch')).toEqual([folders[0]]);
    expect(matchFolders(folders, 'tls')).toEqual([]);
    expect(matchFolders(folders, '  ')).toEqual([]);
  });

  it('never puts a repository found by letters over a folder holding the words', () => {
    const repos = [repo('demo-org', 'app-installer')];
    const folders = ['C:\\dev\\api', 'C:\\dev\\a-pipe'];
    expect(matchTargets(repos, folders, 'api')).toEqual({
      repos: [],
      folders: ['C:\\dev\\api'],
    });
    expect(matchTargets(repos, folders.slice(1), 'api')).toEqual({
      repos,
      folders: ['C:\\dev\\a-pipe'],
    });
  });
});

describe('listingStale', () => {
  const now = Date.parse('2026-11-04T12:00:00Z');
  const state = (patch: Partial<GithubState>, connected = true) => {
    const value: GithubState = {
      repos: [],
      loading: false,
      defaultCloneRoot: 'C:\\Users\\demo\\Traygent',
      ...patch,
    };
    if (connected)
      value.account = { login: 'demo-user', id: 1, source: 'token' };
    return value;
  };
  const ago = (ms: number) => new Date(now - ms).toISOString();

  it('is stale after 15 minutes or without a listing', () => {
    expect(listingStale(state({ listedAt: ago(60_000) }), now)).toBe(false);
    expect(
      listingStale(state({ listedAt: ago(LISTING_MAX_AGE + 1) }), now),
    ).toBe(true);
    expect(listingStale(state({}), now)).toBe(true);
  });

  it('never while loading or without an account', () => {
    expect(listingStale(state({ loading: true }), now)).toBe(false);
    expect(listingStale(state({}, false), now)).toBe(false);
  });
});
