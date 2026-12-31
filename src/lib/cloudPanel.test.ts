import { describe, expect, it } from 'vitest';
import { shimStart } from './agents';
import { Composer } from './composerState.svelte';
import { launchUpdateProblem } from './demoAgentUpdates';
import { demoSettings, demoSnapshot } from './demoData';
import { recentId } from './recents';
import { agentSwitchEdit, rowAgents } from './rowAgent';
import { SettingsDraft } from './settingsDraft.svelte';
import type { RecentSession, Snapshot } from './types';

const FOLDER = 'C:\\Users\\demo\\Traygent\\demo-user\\repo-watch';
const withCloud = (change: (snapshot: Snapshot) => void = () => {}) => {
  const snapshot = demoSnapshot();
  snapshot.settings.environments = ['local', 'docker', 'wsl', 'cloud'];
  snapshot.settings.codexCloud = {
    environments: [
      { id: 'env_api', name: 'API' },
      { id: 'env_web', name: 'Webshop' },
    ],
    defaultEnvironment: 'env_web',
  };
  change(snapshot);
  return snapshot;
};
const loaded = (snapshot = withCloud()) => {
  const composer = new Composer();
  composer.sync(snapshot);
  composer.folder = 'demo-user/repo-watch';
  composer.selectEnv('cloud');
  return composer;
};

describe('the composer under Cloud', () => {
  it('offers Cloud only once the settings list it, never as the start', () => {
    const plain = new Composer();
    plain.sync(demoSnapshot());
    expect(plain.environments).not.toContain('cloud');
    const composer = new Composer();
    composer.sync(withCloud());
    expect(composer.environments).toEqual(['local', 'docker', 'wsl', 'cloud']);
    expect(composer.env).toBe('local');
  });

  it('sends Claude Code’s prompt and nothing a provider decides', () => {
    const composer = loaded();
    composer.prompt = '  Fix the failing test  ';
    const request = composer.request();
    expect(request).toMatchObject({
      agent: 'claude',
      env: 'cloud',
      folder: '',
      repo: { owner: 'demo-user', name: 'repo-watch' },
      session: 'new',
      ports: [],
      cloud: { prompt: 'Fix the failing test' },
    });
    expect(request.options).toMatchObject({
      model: 'default',
      effort: 'default',
      extraArgs: '',
    });
    // „Standard“ sends no profile, as locally (`cloudClaude.test.ts`).
    expect(request).not.toHaveProperty('profile');
    expect(request).not.toHaveProperty('dockerSocket');
    expect(composer.sessions).toEqual(['new']);
  });

  it('starts Codex at the saved default environment and sends the choice', () => {
    const composer = loaded();
    composer.selectAgent('codex');
    expect(composer.sessions).toEqual(['new', 'continue', 'resume']);
    expect(composer.cloudEnvironment).toBe('env_web');
    expect(composer.request().cloud).toEqual({
      prompt: '',
      environment: 'env_web',
    });
    composer.cloudEnvironment = '';
    composer.options.model = 'gpt-6.1-sol';
    expect(composer.request().cloud).toEqual({ prompt: '' });
    expect(composer.request().options.model).toBe('gpt-6.1-sol');
    // A resumed session sends neither environment, model nor prompt.
    composer.cloudEnvironment = 'env_api';
    composer.prompt = 'Fix it';
    composer.session = 'continue';
    expect(composer.request()).toMatchObject({
      session: 'continue',
      cloud: { prompt: '' },
    });
    expect(composer.request().options.model).toBe('default');
  });

  it('goes back to the default environment and an empty prompt after a start', () => {
    const composer = loaded();
    composer.selectAgent('codex');
    composer.cloudEnvironment = 'env_api';
    composer.prompt = 'Fix it';
    composer.launched();
    expect(composer.cloudEnvironment).toBe('env_web');
    expect(composer.prompt).toBe('');
  });

  it('keeps a session mode Cloud lacks out of the request', () => {
    const composer = loaded();
    composer.selectEnv('local');
    composer.session = 'resume';
    composer.selectEnv('cloud');
    expect(composer.request().session).toBe('new');
    composer.selectAgent('antigravity');
    expect(composer.sessions).toEqual(['new', 'continue']);
    expect(composer.request().cloud).toEqual({ prompt: '' });
  });

  it('follows a saved change of the default and a removed environment', () => {
    const snapshot = withCloud();
    const composer = loaded(snapshot);
    composer.selectAgent('codex');
    composer.cloudEnvironment = 'env_api';
    const next = structuredClone(snapshot);
    next.settings.codexCloud.environments = [{ id: 'env_web', name: 'Web' }];
    composer.sync(next);
    expect(composer.cloudEnvironment).toBe('env_web');
    const none = structuredClone(next);
    none.settings.codexCloud.defaultEnvironment = '';
    composer.sync(none);
    expect(composer.cloudEnvironment).toBe('');
  });

  it('gives an explicit pick up for a changed default', () => {
    const snapshot = withCloud();
    const composer = loaded(snapshot);
    composer.selectAgent('codex');
    // The second pick is an explicit „Standard“.
    for (const [picked, changed] of [
      ['env_api', ''],
      ['', 'env_api'],
    ] as const) {
      composer.cloudEnvironment = picked;
      const next = structuredClone(snapshot);
      next.settings.codexCloud.defaultEnvironment = changed;
      composer.sync(next);
      expect(composer.cloudEnvironment).toBe(changed);
      composer.sync(snapshot);
    }
  });

  it('keeps an explicit „Standard“ across an unrelated snapshot', () => {
    const snapshot = withCloud();
    const composer = loaded(snapshot);
    composer.selectAgent('codex');
    expect(composer.cloudEnvironment).toBe('env_web');
    composer.cloudEnvironment = '';
    const next = structuredClone(snapshot);
    next.revision += 1;
    next.recents = [];
    composer.sync(next);
    expect(composer.cloudEnvironment).toBe('');
  });

  it('leaves Cloud when a saved settings dialog hides it', () => {
    const snapshot = withCloud();
    const composer = loaded(snapshot);
    const next = structuredClone(snapshot);
    next.settings.environments = ['local', 'docker', 'wsl'];
    composer.sync(next);
    expect(composer.env).toBe('local');
    expect(composer.request()).not.toHaveProperty('cloud');
  });
});

describe('the staged Codex Cloud list', () => {
  const draftWith = () => {
    const settings = demoSettings();
    settings.environments = ['local', 'docker', 'wsl', 'cloud'];
    settings.codexCloud = {
      environments: [{ id: 'env_api', name: 'API' }],
      defaultEnvironment: 'env_api',
    };
    return new SettingsDraft(settings);
  };

  it('is in view while the staged environments include Cloud', () => {
    const draft = draftWith();
    expect(draft.cloudInView).toBe(true);
    draft.toggleEnv('cloud', false);
    expect(draft.cloudInView).toBe(false);
    expect(new SettingsDraft(demoSettings()).cloudInView).toBe(false);
  });

  it('resets an invalid list when Cloud is unticked, like Docker', () => {
    const draft = draftWith();
    draft.value.codexCloud.environments.push({ id: '-bad', name: '' });
    draft.cloudRenamed = { env_api: 'Alt' };
    expect(draft.invalid).toBe(true);
    draft.toggleEnv('cloud', false);
    expect(draft.value.codexCloud).toEqual(draft.saved.codexCloud);
    expect(draft.cloudRenamed).toEqual({});
    expect(draft.invalid).toBe(false);
  });

  it('keeps valid staged entries when Cloud is unticked', () => {
    const draft = draftWith();
    draft.value.codexCloud.environments.push({ id: 'env_web', name: 'Web' });
    draft.cloudRenamed = { env_api: 'Alt' };
    draft.toggleEnv('cloud', false);
    expect(draft.value.codexCloud.environments).toHaveLength(2);
    expect(draft.cloudRenamed).toEqual({ env_api: 'Alt' });
    expect(draft.dirty).toBe(true);
  });

  it('drops the rename marks with „Speichern“', () => {
    const draft = draftWith();
    draft.cloudRenamed = { env_api: 'Alt' };
    draft.commit(draft.current());
    expect(draft.cloudRenamed).toEqual({});
  });

  it('never lets Cloud count as the environment that must stay on', () => {
    const draft = draftWith();
    draft.toggleEnv('docker', false);
    draft.toggleEnv('local', false);
    expect(draft.problem('environments')).not.toBe('');
  });
});

describe('a cloud row', () => {
  const row = (patch: Partial<RecentSession> = {}): RecentSession => ({
    id: recentId(FOLDER, 'codex', 'cloud'),
    agent: 'codex',
    env: 'cloud',
    folder: FOLDER,
    repo: { owner: 'demo-user', name: 'repo-watch' },
    options: demoSettings().agents.codex,
    ports: [],
    lastStartedAt: '2026-12-13T10:00:00.000Z',
    starts: 1,
    cloud: { prompt: 'Fix it', environment: 'env_api' },
    ...patch,
  });
  const offered = (recent: RecentSession) =>
    rowAgents(withCloud(), recent)?.items.map((item) => item.id);

  it('offers Claude Code only with a prompt, and never OpenCode', () => {
    expect(offered(row())).toEqual(['claude', 'codex', 'antigravity']);
    expect(offered(row({ cloud: { prompt: '' } }))).toEqual([
      'codex',
      'antigravity',
    ]);
    // A Claude Code row stays listed as itself.
    expect(offered(row({ agent: 'claude', cloud: { prompt: '' } }))).toEqual([
      'claude',
      'codex',
      'antigravity',
    ]);
  });

  it('keeps the prompt and drops the environment on a switch away from Codex', () => {
    const snapshot = withCloud();
    const toClaude = agentSwitchEdit(snapshot, row(), 'claude');
    expect(toClaude[0]).toBe('claude');
    expect(toClaude[1]).toBe('cloud');
    expect(toClaude[2]).toMatchObject({ effort: 'default', extraArgs: '' });
    expect(toClaude[4]).toBeUndefined();
    expect(toClaude[7]).toEqual({ prompt: 'Fix it' });
    expect(agentSwitchEdit(snapshot, row(), 'antigravity')[7]).toEqual({
      prompt: '',
    });
    // Back to Codex: „Standard“, the environment is not remembered.
    expect(
      agentSwitchEdit(snapshot, row({ agent: 'claude' }), 'codex')[7],
    ).toEqual({ prompt: 'Fix it' });
  });
});

describe('Cloud starts through the host CLI', () => {
  it('applies the npm-shim rule to a cloud start', () => {
    const snapshot = demoSnapshot();
    const codex = snapshot.agents.find(
      (status) => status.agent === 'codex' && status.env === 'local',
    )!;
    codex.path = 'C:\\Users\\demo\\AppData\\Roaming\\npm\\codex.cmd';
    expect(shimStart(snapshot, 'codex', 'cloud')).toBe(true);
    expect(shimStart(snapshot, 'codex', 'docker')).toBe(false);
  });

  it('waits for a running update of the agent', () => {
    const snapshot = demoSnapshot();
    snapshot.agentUpdates = [
      { agent: 'codex', state: 'running', at: '2026-12-13T10:00:00.000Z' },
    ];
    expect(
      launchUpdateProblem(snapshot, { agent: 'codex', env: 'cloud' }),
    ).toBe('Codex wird gerade aktualisiert.');
    expect(
      launchUpdateProblem(snapshot, { agent: 'codex', env: 'docker' }),
    ).toBe('');
  });
});
