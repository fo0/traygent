import { describe, expect, it } from 'vitest';
import { cloudEntryProblem } from './codexCloud';
import { createDemoBridge } from './demo';
import { demoCloudEnvironments } from './demoCloud';
import { demoSettings, demoSnapshot } from './demoData';
import { demoQuota } from './demoQuota';
import { editEnvChoices } from './recentEdit';
import type { LaunchRequest, Snapshot } from './types';

const withCloud = (): Snapshot => {
  const snapshot = demoSnapshot();
  snapshot.settings.environments = ['local', 'docker', 'wsl', 'cloud'];
  return snapshot;
};

describe('demo „Environments abrufen“', () => {
  it('answers three valid, distinct, synthetic environments', () => {
    const list = demoCloudEnvironments({ environments: ['local', 'cloud'] });
    expect(list).toHaveLength(3);
    expect(new Set(list.map((entry) => entry.id)).size).toBe(3);
    for (const entry of list) {
      expect(cloudEntryProblem(entry), entry.id).toBe('');
      expect(entry.id + entry.name).toMatch(/demo/i);
    }
    // A fresh copy per read: the caller may edit what it got.
    list[0]!.name = 'changed';
    expect(
      demoCloudEnvironments({ environments: ['cloud'] })[0]!.name,
    ).not.toBe('changed');
  });

  it('is refused until Cloud is saved as shown, and stores nothing', async () => {
    const bridge = createDemoBridge(0, 0);
    await expect(bridge.codexCloudEnvironments()).rejects.toThrow(
      'Erst Cloud aktivieren und speichern.',
    );
    const settings = demoSettings();
    settings.environments = ['local', 'cloud'];
    const saved = await bridge.saveSettings(settings);
    const list = await bridge.codexCloudEnvironments();
    expect(list).toHaveLength(3);
    const after = await bridge.snapshot();
    expect(after.revision).toBe(saved.revision);
    expect(after.settings.codexCloud.environments).toEqual([]);
  });
});

describe('demo bridge under Cloud', () => {
  it('saves the Codex Cloud list trimmed and refuses an invalid one', async () => {
    const bridge = createDemoBridge(0, 0);
    const settings = demoSettings();
    settings.environments = ['cloud', 'local'];
    settings.codexCloud = {
      environments: [{ id: ' env_demo_api ', name: ' Demo-API ' }],
      defaultEnvironment: 'env_demo_api',
    };
    const saved = await bridge.saveSettings(settings);
    expect(saved.settings.environments).toEqual(['local', 'cloud']);
    expect(saved.settings.codexCloud).toEqual({
      environments: [{ id: 'env_demo_api', name: 'Demo-API' }],
      defaultEnvironment: 'env_demo_api',
    });
    settings.defaultEnv = 'cloud';
    await expect(bridge.saveSettings(settings)).rejects.toThrow(
      'Cloud kann nicht die Standard-Umgebung sein.',
    );
    settings.defaultEnv = 'local';
    settings.codexCloud.defaultEnvironment = 'gone';
    await expect(bridge.saveSettings(settings)).rejects.toThrow(
      'Das Standard-Cloud-Environment steht nicht in der Liste.',
    );
  });

  const start = (patch: Partial<LaunchRequest> = {}): LaunchRequest => ({
    agent: 'codex',
    env: 'cloud',
    folder: '',
    repo: { owner: 'demo-user', name: 'repo-watch' },
    options: demoSettings().agents.codex,
    session: 'new',
    ports: [],
    cloud: { prompt: ' Fix the failing test ', environment: 'env_demo_api' },
    ...patch,
  });

  /** The same start from a plain folder: no repository form. */
  const inFolder = (folder: string, patch: Partial<LaunchRequest> = {}) => {
    const request = { ...start(patch), folder };
    delete request.repo;
    return request;
  };

  it('starts a cloud session and records its row', async () => {
    const bridge = createDemoBridge(0, 0);
    const { recent, snapshot } = await bridge.launchSession(start());
    expect(recent).toMatchObject({
      agent: 'codex',
      env: 'cloud',
      folder: 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch',
      repo: { owner: 'demo-user', name: 'repo-watch' },
      ports: [],
      starts: 1,
      cloud: { prompt: 'Fix the failing test', environment: 'env_demo_api' },
    });
    // Nothing but the model is sent, so nothing else is stored.
    expect(recent.options).toMatchObject({ effort: 'default', extraArgs: '' });
    expect(recent).not.toHaveProperty('profile');
    expect(recent).not.toHaveProperty('dockerSocket');
    expect(snapshot.recents[0]).toEqual(recent);
    // A restart of the row bumps it: one row per folder, agent and Cloud.
    const again = await bridge.launchSession(
      start({ folder: recent.folder, cloud: { prompt: 'Next' } }),
    );
    expect(again.recent.id).toBe(recent.id);
    expect(again.recent.starts).toBe(2);
    expect(again.recent.cloud).toEqual({ prompt: 'Next' });
  });

  it('takes a plain demo folder as a clone of the demo account’s repository', async () => {
    const bridge = createDemoBridge(0, 0);
    const { recent } = await bridge.launchSession(
      inFolder('C:\\Users\\demo\\Projekte\\neu', {
        agent: 'claude',
        options: demoSettings().agents.claude,
        cloud: { prompt: 'Fix the failing test' },
      }),
    );
    expect(recent.repo).toEqual({ owner: 'demo-user', name: 'neu' });
    expect(recent.cloud).toEqual({ prompt: 'Fix the failing test' });
  });

  it('refuses a cloud start in the native words', async () => {
    const bridge = createDemoBridge(0, 0);
    const refused = (patch: Partial<LaunchRequest>, message: string) =>
      expect(bridge.launchSession(start(patch)), message).rejects.toThrow(
        message,
      );
    await refused({ agent: 'claude', cloud: { prompt: '' } }, 'Prompt fehlt');
    await refused(
      { cloud: { prompt: 'sag "hallo"' } },
      'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
    );
    await refused(
      { cloud: { prompt: '', environment: '-x' } },
      'Die ID des Cloud-Environments ist ungültig.',
    );
    await expect(
      bridge.launchSession(inFolder('\\\\server\\share\\repo')),
    ).rejects.toThrow('Cloud braucht einen lokalen Ordner.');
    await expect(bridge.launchSession(inFolder('C:\\'))).rejects.toThrow(
      'Cloud braucht ein GitHub-Repository.',
    );
    await refused(
      { agent: 'opencode' },
      'OpenCode kann in dieser Umgebung nicht starten.',
    );
    expect(
      (await bridge.snapshot()).recents.some((r) => r.env === 'cloud'),
    ).toBe(false);
  });

  it('edits a cloud row and never moves a row into or out of Cloud', async () => {
    const bridge = createDemoBridge(0, 0);
    const { recent, snapshot } = await bridge.launchSession(start());
    const edit = (
      id: string,
      agent: LaunchRequest['agent'],
      env: LaunchRequest['env'],
      cloud?: LaunchRequest['cloud'],
    ) =>
      bridge.updateRecent(
        id,
        agent,
        env,
        recent.options,
        [],
        undefined,
        false,
        false,
        cloud,
      );
    const edited = await edit(recent.id, 'codex', 'cloud', {
      prompt: 'Neu',
      environment: 'env_demo_docs',
    });
    expect(edited.recents[0]!.cloud).toEqual({
      prompt: 'Neu',
      environment: 'env_demo_docs',
    });
    await expect(edit(recent.id, 'codex', 'local')).rejects.toThrow(
      'Ein Cloud-Workspace kann die Umgebung nicht wechseln.',
    );
    const local = snapshot.recents.find((item) => item.env === 'local')!;
    await expect(
      edit(local.id, local.agent, 'cloud', { prompt: 'x' }),
    ).rejects.toThrow(
      'Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.',
    );
    // Claude Code needs a prompt; without an edit the row keeps its own.
    await expect(
      edit(recent.id, 'claude', 'cloud', { prompt: '' }),
    ).rejects.toThrow('Prompt fehlt');
    const switched = await edit(recent.id, 'claude', 'cloud');
    expect(switched.recents[0]).toMatchObject({
      agent: 'claude',
      cloud: { prompt: 'Neu' },
    });
  });

  // #189: a cloud session runs on the host CLI's account.
  it('reads the local quota for a cloud session', () => {
    const snapshot = withCloud();
    const claude = demoQuota('claude', 'default', 'cloud', snapshot, 0);
    expect(Object.keys(claude.windows)).not.toHaveLength(0);
    for (const agent of ['claude', 'codex', 'antigravity'] as const)
      expect(demoQuota(agent, 'default', 'cloud', snapshot, 0)).toEqual(
        demoQuota(agent, 'default', 'local', snapshot, 0),
      );
    expect(demoQuota('claude', 'default', 'wsl', snapshot, 0).windows).toEqual(
      {},
    );
  });

  it('never offers Cloud in a row’s environment switch', () => {
    const snapshot = withCloud();
    expect(
      editEnvChoices(snapshot, 'claude', 'local').map((item) => item.id),
    ).toEqual(['local', 'docker']);
    // A cloud row has no switch at all.
    expect(editEnvChoices(snapshot, 'claude', 'cloud')).toEqual([]);
  });

  it('refuses a prompt by the native character lists', async () => {
    const bridge = createDemoBridge(0, 0);
    const refused = (
      points: number[],
      wrap: (c: string) => string,
      message: string,
    ) =>
      Promise.all(
        points.map((point) =>
          expect(
            bridge.launchSession(
              start({ cloud: { prompt: wrap(String.fromCodePoint(point)) } }),
            ),
            point.toString(16),
          ).rejects.toThrow(message),
        ),
      );
    await refused(
      [0x0a, 0x85, 0x2028, 0x2029],
      (c) => `a${c}b`,
      'Der Prompt darf keine Zeilenumbrüche oder Steuerzeichen enthalten.',
    );
    await refused(
      [0x22, 0x201c, 0x201d, 0x201e, 0xff02, 0x02ba, 0x030e],
      (c) => `a${c}b`,
      'Der Prompt darf keine doppelten Anführungszeichen enthalten.',
    );
    await refused(
      [0x2d, 0x2010, 0x2011, 0x2212],
      (c) => ` ${c}x`,
      'Der Prompt darf nicht mit „-“ beginnen.',
    );
  });
});
