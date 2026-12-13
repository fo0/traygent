import { describe, expect, it } from 'vitest';
import { editRecent, recentId, recordStart, restoreRecent } from './recents';
import type { LaunchRequest, RecentSession } from './types';

// Mirrors src-tauri/src/recents.rs → stored_cloud and service/cloud.rs → edited.
const options = {
  model: 'default',
  effort: 'default',
  permission: 'auto' as const,
  extraArgs: '',
};
const FOLDER = 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch';
const request = (patch: Partial<LaunchRequest> = {}): LaunchRequest => ({
  agent: 'codex',
  env: 'cloud',
  folder: FOLDER,
  repo: { owner: 'demo-user', name: 'repo-watch' },
  options,
  session: 'new',
  ports: [],
  cloud: { prompt: ' Fix it ', environment: ' env_api ' },
  ...patch,
});
const row = (patch: Partial<RecentSession> = {}): RecentSession => ({
  id: recentId(FOLDER, 'codex', 'cloud'),
  agent: 'codex',
  env: 'cloud',
  folder: FOLDER,
  options,
  ports: [],
  lastStartedAt: '2026-12-13T10:00:00.000Z',
  starts: 2,
  cloud: { prompt: 'Fix it', environment: 'env_api' },
  ...patch,
});
const edit = (
  list: RecentSession[],
  agent: RecentSession['agent'],
  env: RecentSession['env'],
  cloud?: RecentSession['cloud'],
) =>
  editRecent(
    list,
    list[0]!.id,
    agent,
    env,
    options,
    [],
    undefined,
    false,
    false,
    cloud,
  );

describe('a cloud start’s record', () => {
  it('stores prompt and environment trimmed, one row per folder and agent', () => {
    const recent = recordStart([], request());
    expect(recent.id).toBe(recentId(FOLDER, 'codex', 'cloud'));
    expect(recent.cloud).toEqual({ prompt: 'Fix it', environment: 'env_api' });
    expect(recent.repo).toEqual({ owner: 'demo-user', name: 'repo-watch' });
    const again = recordStart([recent], request({ cloud: { prompt: 'Next' } }));
    expect(again.starts).toBe(2);
    expect(again.cloud).toEqual({ prompt: 'Next' });
  });

  it('keeps the environment for Codex only and no prompt for Antigravity', () => {
    expect(recordStart([], request({ agent: 'claude' })).cloud).toEqual({
      prompt: 'Fix it',
    });
    expect(recordStart([], request({ agent: 'antigravity' })).cloud).toEqual({
      prompt: '',
    });
  });

  it('always has cloud on a Cloud row and never elsewhere', () => {
    const bare = request();
    delete bare.cloud;
    expect(recordStart([], bare).cloud).toEqual({ prompt: '' });
    for (const env of ['local', 'docker'] as const)
      expect(recordStart([], request({ env }))).not.toHaveProperty('cloud');
  });
});

describe('restoring a removed row', () => {
  it('keeps cloud for a Cloud row, reduced to what its agent takes', () => {
    expect(restoreRecent([], row())![0]!.cloud).toEqual({
      prompt: 'Fix it',
      environment: 'env_api',
    });
    expect(restoreRecent([], row({ agent: 'claude' }))![0]!.cloud).toEqual({
      prompt: 'Fix it',
    });
    expect(restoreRecent([], row({ agent: 'antigravity' }))![0]!.cloud).toEqual(
      { prompt: '' },
    );
  });

  it('drops cloud from any other row', () => {
    const restored = restoreRecent([], row({ env: 'local' }))!;
    expect(restored[0]).not.toHaveProperty('cloud');
    expect(restored[0]!.id).toBe(recentId(FOLDER, 'codex', 'local'));
  });
});

describe('„Bearbeiten …“ of a cloud row', () => {
  it('stores the edit’s prompt and environment', () => {
    const edited = edit([row()], 'codex', 'cloud', {
      prompt: ' Neu ',
      environment: 'env_web',
    })!;
    expect(edited[0]!.cloud).toEqual({ prompt: 'Neu', environment: 'env_web' });
    expect(edited[0]!.starts).toBe(2);
  });

  it('keeps the stored inputs without an edit, reduced for the new agent', () => {
    expect(edit([row()], 'codex', 'cloud')![0]!.cloud).toEqual({
      prompt: 'Fix it',
      environment: 'env_api',
    });
    const claude = edit([row()], 'claude', 'cloud')![0]!;
    expect(claude.cloud).toEqual({ prompt: 'Fix it' });
    expect(claude.id).toBe(recentId(FOLDER, 'claude', 'cloud'));
    expect(edit([row()], 'antigravity', 'cloud')![0]!.cloud).toEqual({
      prompt: '',
    });
  });

  it('never moves a row into or out of Cloud', () => {
    expect(edit([row()], 'codex', 'local')).toBeNull();
    expect(edit([row()], 'codex', 'docker')).toBeNull();
    expect(
      edit([row({ env: 'local' })], 'codex', 'cloud', { prompt: 'x' }),
    ).toBeNull();
  });

  it('stores no cloud on any other row, whatever the edit carries', () => {
    const local = row({ env: 'local' });
    delete local.cloud;
    const edited = edit([local], 'codex', 'local', { prompt: 'x' })!;
    expect(edited[0]).not.toHaveProperty('cloud');
  });
});
