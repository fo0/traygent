import { describe, expect, it } from 'vitest';
import {
  RECENT_LIMIT,
  editRecent,
  recentFolders,
  recentId,
  recordStart,
  restoreRecent,
  upsertRecent,
  withoutRecent,
} from './recents';
import type { LaunchRequest, RecentSession } from './types';

const options = {
  model: 'default',
  effort: 'default',
  permission: 'ask' as const,
  extraArgs: '',
};
function recent(folder: string, minutesAgo: number): RecentSession {
  return {
    id: recentId(folder, 'claude', 'local'),
    agent: 'claude',
    env: 'local',
    folder,
    options,
    ports: [],
    lastStartedAt: new Date(
      Date.parse('2026-11-03T12:00:00Z') - minutesAgo * 60_000,
    ).toISOString(),
    starts: 1,
  };
}
const list = [recent('C:\\a', 1), recent('C:\\b', 5), recent('C:\\c', 9)];
const ids = (items: RecentSession[]) => items.map((item) => item.folder);
/** The list after an undo that brings the entry back. */
const restored = (...given: Parameters<typeof restoreRecent>) =>
  restoreRecent(...given) as RecentSession[];

describe('recents', () => {
  it('ids one entry per lowercased folder, agent and env', () => {
    expect(recentId('C:\\Repo', 'codex', 'docker')).toBe(
      recentId('c:\\repo ', 'codex', 'docker'),
    );
    expect(recentId('C:\\Repo', 'codex', 'docker')).not.toBe(
      recentId('C:\\Repo', 'codex', 'local'),
    );
  });

  it('records a start: new, or the existing entry bumped to the top', () => {
    const request: LaunchRequest = {
      agent: 'claude',
      env: 'local',
      folder: 'C:\\c',
      options: { ...options, permission: 'bypass' },
      session: 'continue',
      ports: [],
    };
    const now = new Date('2026-11-03T12:30:00Z');
    const entry = recordStart(list, request, now);
    expect(entry).toMatchObject({
      id: list[2]!.id,
      starts: 2,
      lastStartedAt: now.toISOString(),
      options: { permission: 'bypass' },
    });
    expect(ids(upsertRecent(list, entry))).toEqual(['C:\\c', 'C:\\a', 'C:\\b']);
    expect(
      recordStart(list, { ...request, folder: 'C:\\new' }, now).starts,
    ).toBe(1);
  });

  it(`keeps at most ${RECENT_LIMIT}`, () => {
    const many = Array.from({ length: RECENT_LIMIT }, (_, i) =>
      recent(`C:\\r${i}`, i + 1),
    );
    const next = upsertRecent(many, recent('C:\\newest', 0));
    expect(next).toHaveLength(RECENT_LIMIT);
    expect(next[0]?.folder).toBe('C:\\newest');
    expect(next.at(-1)?.folder).toBe(`C:\\r${RECENT_LIMIT - 2}`);
  });

  it('undoes a removal at the entry’s place by start time', () => {
    const removed = list[1]!;
    const without = withoutRecent(list, removed.id);
    expect(ids(without)).toEqual(['C:\\a', 'C:\\c']);
    expect(ids(restored(without, removed))).toEqual(ids(list));
    // A second restore never duplicates the entry.
    expect(ids(restored(list, removed))).toEqual(ids(list));
  });

  it('keeps an entry started again since the removal, like the native core', () => {
    const removed = list[1]!;
    const restarted: RecentSession = {
      ...removed,
      lastStartedAt: '2026-11-03T12:30:00.000Z',
      starts: 2,
    };
    const current = upsertRecent(withoutRecent(list, removed.id), restarted);
    // It wins, and the undo says so instead of doing nothing.
    expect(restoreRecent(current, removed)).toBe('taken');
    // The id is recomputed from folder, agent and env, never trusted.
    const forged = { ...removed, id: 'anything' };
    expect(restoreRecent(current, forged)).toBe('taken');
    expect(
      restored(withoutRecent(list, removed.id), forged).map((r) => r.id),
    ).toEqual(list.map((r) => r.id));
  });

  it('says when another row took the place, whichever started last', () => {
    const removed = list[1]!;
    for (const lastStartedAt of [
      '2026-11-01T08:00:00.000Z',
      '2026-11-03T12:30:00.000Z',
    ])
      expect(restoreRecent([{ ...removed, lastStartedAt }], removed)).toBe(
        'taken',
      );
  });

  it('keeps the restored row in a full list: the oldest other makes room', () => {
    const full = Array.from({ length: RECENT_LIMIT }, (_, index) =>
      recent(`C:\\f${index}`, index),
    );
    const removed = recent('C:\\oldest', RECENT_LIMIT + 5);
    const next = restored(full, removed);
    expect(next).toHaveLength(RECENT_LIMIT);
    expect(next.at(-1)).toEqual(removed);
    expect(next.at(-2)?.folder).toBe(`C:\\f${RECENT_LIMIT - 2}`);
  });

  it('replaces the same start edited since with the entry as it was', () => {
    const removed = list[1]!;
    const edited = { ...removed, options: { ...options, model: 'opus' } };
    const current = [list[0]!, edited, list[2]!];
    expect(restored(current, removed)).toEqual(list);
    expect(restored(list, removed)).toEqual(list);
  });

  it('keeps the rows of the same folder in a full list', () => {
    const full = Array.from({ length: RECENT_LIMIT - 1 }, (_, index) =>
      recent(`C:\\f${index}`, index),
    );
    const claude = recent('C:\\A', RECENT_LIMIT + 5);
    const codex: RecentSession = {
      ...recent('C:\\a', RECENT_LIMIT + 6),
      id: recentId('C:\\a', 'codex', 'local'),
      agent: 'codex',
    };
    const next = restored(restored(full, claude), codex);
    expect(next).toHaveLength(RECENT_LIMIT);
    expect(next.slice(-2)).toEqual([claude, codex]);
    expect(next.at(-3)?.folder).toBe(`C:\\f${RECENT_LIMIT - 3}`);
  });

  it('refuses an entry without a readable time or start count', () => {
    expect(
      restoreRecent([], { ...list[0]!, lastStartedAt: 'yesterday' }),
    ).toBeNull();
    expect(restoreRecent([], { ...list[0]!, starts: 0 })).toBeNull();
  });

  it('lists distinct folders newest first', () => {
    const docker = { ...list[0]!, id: 'other', env: 'docker' as const };
    expect(recentFolders([list[0]!, docker, ...list.slice(1)])).toEqual([
      'C:\\a',
      'C:\\b',
      'C:\\c',
    ]);
    expect(recentFolders(list, 2)).toEqual(['C:\\a', 'C:\\b']);
  });

  it('edits options and ports in place and keeps time and count', () => {
    const list = [recent('C:\\a', 1), recent('C:\\b', 2)];
    const next = { ...options, model: ' opus ', permission: 'bypass' as const };
    const edited = editRecent(list, list[1]!.id, 'claude', 'local', next, [
      '127.0.0.1:80:80',
    ])!;
    expect(edited.map((r) => r.id)).toEqual(list.map((r) => r.id));
    expect(edited[1]).toEqual({
      ...list[1],
      options: { ...next, model: 'opus' },
      ports: ['127.0.0.1:80:80'],
    });
    expect(edited[0]).toBe(list[0]);
    expect(editRecent(list, 'unknown', 'claude', 'local', next, [])).toBeNull();
    const blank = { ...options, model: ' ', effort: '' };
    expect(
      editRecent(list, list[0]!.id, 'claude', 'local', blank, [])![0]!.options,
    ).toEqual({
      ...options,
      model: 'default',
      effort: 'default',
    });
  });

  it('records a start’s profile, never `default`', () => {
    const start: LaunchRequest = {
      agent: 'claude',
      env: 'local',
      folder: 'C:\\a',
      options,
      session: 'new',
      ports: [],
    };
    expect(recordStart([], { ...start, profile: 'team' }).profile).toBe('team');
    expect(
      recordStart([], { ...start, profile: 'default' }),
    ).not.toHaveProperty('profile');
    expect(recordStart([], start)).not.toHaveProperty('profile');
    // „Bearbeiten …“ stores the profile it is given, none for „Standard“.
    const entry = recordStart([], { ...start, profile: 'team' });
    expect(
      editRecent([entry], entry.id, 'claude', 'local', options, [], 'team')![0],
    ).toEqual(entry);
    const standard = editRecent(
      [entry],
      entry.id,
      'claude',
      'local',
      options,
      [],
    )![0]!;
    expect(standard).not.toHaveProperty('profile');
    expect(standard).toEqual({ ...entry, profile: undefined });
  });

  it('stores the Docker socket of a Docker start or edit only', () => {
    const start: LaunchRequest = {
      agent: 'codex',
      env: 'docker',
      folder: 'C:\\a',
      options,
      session: 'new',
      ports: [],
      dockerSocket: true,
    };
    const docker = recordStart([], start);
    expect(docker.dockerSocket).toBe(true);
    expect(
      recordStart([docker], { ...start, dockerSocket: false }),
    ).not.toHaveProperty('dockerSocket');
    const local = recordStart([], { ...start, env: 'local' });
    expect(local).not.toHaveProperty('dockerSocket');
    const list = [docker, local];
    const off = editRecent(
      list,
      docker.id,
      'codex',
      'docker',
      options,
      [],
      undefined,
      false,
      false,
    )!;
    expect(off[0]).not.toHaveProperty('dockerSocket');
    const on = editRecent(
      off,
      docker.id,
      'codex',
      'docker',
      options,
      [],
      undefined,
      false,
      true,
    )!;
    expect(on[0]!.dockerSocket).toBe(true);
    const ignored = editRecent(
      list,
      local.id,
      'codex',
      'local',
      options,
      [],
      undefined,
      false,
      true,
    )!;
    expect(ignored[1]).not.toHaveProperty('dockerSocket');
  });

  it('keeps the „Modell & Denken“ mode on a start, and a kept start keeps model and effort', () => {
    const start: LaunchRequest = {
      agent: 'claude',
      env: 'local',
      folder: 'C:\\a',
      options: { ...options, model: 'opus', effort: 'high' },
      session: 'new',
      ports: [],
    };
    const entry = recordStart([], start);
    expect(entry).not.toHaveProperty('keepAgentModel');
    // A request flag never sets the mode: only „Bearbeiten …“ does.
    const row = {
      ...start,
      keepAgentModel: true,
      options: { ...options, permission: 'bypass' as const },
    };
    const kept = recordStart([entry], row);
    expect(kept).not.toHaveProperty('keepAgentModel');
    expect(kept.options).toEqual({
      ...options,
      permission: 'bypass',
      model: 'opus',
      effort: 'high',
    });
    const flagged = editRecent(
      [entry],
      entry.id,
      'claude',
      'local',
      entry.options,
      [],
      undefined,
      true,
    )![0]!;
    expect(flagged.keepAgentModel).toBe(true);
    expect(recordStart([flagged], row).keepAgentModel).toBe(true);
    // A composer start keeps the mode and stores its own options.
    const composed = recordStart([flagged], {
      ...start,
      options: { ...options, model: 'sonnet' },
    });
    expect(composed.keepAgentModel).toBe(true);
    expect(composed.options.model).toBe('sonnet');
    expect(
      editRecent([flagged], entry.id, 'claude', 'local', entry.options, [])![0],
    ).not.toHaveProperty('keepAgentModel');
  });

  it('switches agent, recomputes id, and deduplicates against an existing collision before or after it', () => {
    const first = recent('C:\\a', 1);
    const second: RecentSession = {
      ...recent('C:\\a', 2),
      id: recentId('C:\\a', 'antigravity', 'local'),
      agent: 'antigravity',
    };
    const third = recent('C:\\b', 3);
    const switched = editRecent(
      [second, first, third],
      first.id,
      'antigravity',
      'local',
      options,
      [],
    )!;
    expect(switched.map((r) => [r.folder, r.agent])).toEqual([
      ['C:\\a', 'antigravity'],
      ['C:\\b', 'claude'],
    ]);
    expect(switched[0]!.id).toBe(second.id);
    expect(switched[0]!.lastStartedAt).toBe(first.lastStartedAt);
  });

  it('switches env, updates id, clears dockerSocket outside Docker, and deduplicates', () => {
    const local = recent('C:\\a', 1);
    const toDocker = editRecent(
      [local],
      local.id,
      'claude',
      'docker',
      options,
      ['127.0.0.1:3000:3000'],
      undefined,
      false,
      true,
    )!;
    expect(toDocker[0]!.id).toBe(recentId('C:\\a', 'claude', 'docker'));
    expect(toDocker[0]!.env).toBe('docker');
    expect(toDocker[0]!.dockerSocket).toBe(true);
    const backLocal = editRecent(
      toDocker,
      toDocker[0]!.id,
      'claude',
      'local',
      options,
      [],
      undefined,
      false,
      true,
    )!;
    expect(backLocal[0]!.id).toBe(local.id);
    expect(backLocal[0]!.env).toBe('local');
    expect(backLocal[0]).not.toHaveProperty('dockerSocket');
  });
});
