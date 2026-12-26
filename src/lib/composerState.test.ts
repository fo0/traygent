import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { demoSnapshot } from './demoData';
import type { Snapshot } from './types';

const loaded = () => {
  const composer = new Composer();
  const snapshot = demoSnapshot();
  composer.sync(snapshot);
  return { composer, snapshot };
};

describe('Composer', () => {
  it('starts from the saved defaults with an empty folder field', () => {
    const { composer, snapshot } = loaded();
    expect(composer.ready).toBe(true);
    expect(composer.agent).toBe(snapshot.settings.defaultAgent);
    expect(composer.env).toBe(snapshot.settings.defaultEnv);
    expect(composer.folder).toBe('');
    expect(composer.options).toEqual(snapshot.settings.agents.claude);
    expect(composer.session).toBe('new');
  });

  it('loads the agent’s defaults on an agent change and limits the sessions', () => {
    const { composer, snapshot } = loaded();
    composer.session = 'resume';
    composer.selectAgent('opencode');
    expect(composer.options).toEqual(snapshot.settings.agents.opencode);
    expect(composer.session).toBe('new');
    expect(composer.sessions).toEqual(['new', 'continue']);
    composer.session = 'resume';
    // A mode the agent lacks never reaches the native side.
    expect(composer.request().session).toBe('new');
  });

  it('sends the saved Docker socket with a Docker start only', () => {
    const { composer, snapshot } = loaded();
    expect(composer.request()).not.toHaveProperty('dockerSocket');
    composer.selectEnv('docker');
    expect(composer.request()).not.toHaveProperty('dockerSocket');
    composer.sync({
      ...snapshot,
      settings: {
        ...snapshot.settings,
        docker: { ...snapshot.settings.docker, socket: true },
      },
      revision: snapshot.revision + 1,
    });
    expect(composer.request().dockerSocket).toBe(true);
    composer.selectEnv('local');
    expect(composer.request()).not.toHaveProperty('dockerSocket');
  });

  it('uses a Dev Drive only when one was chosen, for one local start', () => {
    const { composer } = loaded();
    expect(composer.request()).not.toHaveProperty('devDrive');
    composer.devDrive = 'V';
    expect(composer.request().devDrive).toBe('V');
    composer.selectEnv('docker');
    expect(composer.request()).not.toHaveProperty('devDrive');
    composer.selectEnv('local');
    // The choice belongs to the project, not to the agent.
    composer.selectAgent('codex');
    expect(composer.request().devDrive).toBe('V');
    const pressed = composer.pressed();
    composer.launched(pressed);
    expect(composer.devDrive).toBe('');
    // One picked while the start ran is for the next one.
    composer.devDrive = 'W';
    composer.launched(pressed);
    expect(composer.devDrive).toBe('W');
  });

  it('follows a project that moved, and nothing else', () => {
    const composer = new Composer();
    const repo = { owner: 'fo0', name: 'shop' };
    const move = { from: 'C:\\work\\shop', to: 'V:\\Traygent\\shop', repo };
    const after = (folder: string, moved: typeof move | object = move) => {
      composer.folder = folder;
      composer.follow({ ...move, ...moved });
      return composer.folder;
    };
    expect(after('c:\\WORK\\shop')).toBe('V:\\Traygent\\shop');
    expect(after('C:\\work\\shop\\api')).toBe('V:\\Traygent\\shop\\api');
    expect(after('FO0/shop')).toBe('V:\\Traygent\\shop');
    for (const other of ['C:\\work\\shop2', 'fo0/other', ''])
      expect(after(other)).toBe(other);
    expect(after('fo0/shop', { repo: undefined })).toBe('fo0/shop');
  });

  it('changes only the next start, never the defaults', () => {
    const { composer, snapshot } = loaded();
    composer.options.model = 'opus';
    composer.cyclePermission();
    expect(composer.options.permission).toBe('bypass');
    composer.cyclePermission();
    expect(composer.options.permission).toBe('ask');
    expect(snapshot.settings.agents.claude.model).toBe('default');
    const request = composer.request();
    expect(request).toMatchObject({
      agent: 'claude',
      env: 'local',
      options: { model: 'opus', permission: 'ask' },
      session: 'new',
    });
    // The request is a plain copy, detached from the form.
    composer.options.model = 'haiku';
    expect(request.options.model).toBe('opus');
    composer.launched();
    expect(composer.options).toEqual(snapshot.settings.agents.claude);
  });

  it('keeps the user’s choices across snapshots, applying only changed defaults', () => {
    const { composer, snapshot } = loaded();
    composer.selectEnv('docker');
    composer.folder = 'D:\\Arbeit\\neu';
    composer.options.effort = 'max';
    composer.sync({ ...snapshot, detecting: true });
    expect(composer.env).toBe('docker');
    expect(composer.folder).toBe('D:\\Arbeit\\neu');
    expect(composer.options.effort).toBe('max');

    // A saved dialog: the changed defaults apply, the folder stays.
    const settings = structuredClone(snapshot.settings);
    settings.agents.claude.permission = 'bypass';
    settings.defaultEnv = 'wsl';
    const saved: Snapshot = { ...snapshot, settings };
    composer.sync(saved);
    expect(composer.env).toBe('wsl');
    expect(composer.folder).toBe('D:\\Arbeit\\neu');
    expect(composer.options.permission).toBe('bypass');
    expect(composer.options.effort).toBe('max');
  });

  it('starts in the first shown environment when the default is hidden', () => {
    const composer = new Composer();
    const snapshot = demoSnapshot();
    snapshot.settings.environments = ['docker', 'wsl'];
    composer.sync(snapshot);
    expect(composer.environments).toEqual(['docker', 'wsl']);
    expect(composer.env).toBe('docker');
  });

  it('falls back from an environment a saved dialog hid', () => {
    const { composer, snapshot } = loaded();
    composer.selectEnv('docker');
    const settings = structuredClone(snapshot.settings);
    settings.environments = ['local'];
    composer.sync({ ...snapshot, settings });
    expect(composer.environments).toEqual(['local']);
    expect(composer.env).toBe('local');
  });

  it('trims the folder it sends', () => {
    const { composer } = loaded();
    composer.folder = '  C:\\Users\\demo\\x  ';
    expect(composer.request().folder).toBe('C:\\Users\\demo\\x');
  });

  it('sends no effort the model cannot carry (OpenCode without a model)', () => {
    const { composer } = loaded();
    composer.selectAgent('opencode');
    composer.options.effort = 'high';
    expect(composer.request().options.effort).toBe('default');
    // The choice is kept for when a model is typed.
    expect(composer.options.effort).toBe('high');
    composer.options.model = 'opencode/big-pickle';
    expect(composer.request().options).toMatchObject({
      model: 'opencode/big-pickle',
      effort: 'high',
    });
  });

  it('sends ports with a Docker start only and resets them after it', () => {
    const { composer, snapshot } = loaded();
    expect(composer.ports).toEqual([]);
    composer.ports = ['127.0.0.1:3000:3000'];
    expect(composer.request().ports).toEqual([]);
    composer.selectEnv('docker');
    const request = composer.request();
    expect(request.ports).toEqual(['127.0.0.1:3000:3000']);
    // A plain copy, detached from the form.
    composer.ports.push('127.0.0.1:5173:5173');
    expect(request.ports).toEqual(['127.0.0.1:3000:3000']);
    // An agent change keeps them; a start goes back to the defaults.
    composer.selectAgent('codex');
    expect(composer.ports).toHaveLength(2);
    composer.launched();
    expect(composer.ports).toEqual(snapshot.settings.docker.ports);
  });

  it('starts from the saved default ports and follows a saved change', () => {
    const { composer, snapshot } = loaded();
    const settings = structuredClone(snapshot.settings);
    settings.docker.ports = ['127.0.0.1:8080:8080'];
    composer.sync({ ...snapshot, settings });
    expect(composer.ports).toEqual(['127.0.0.1:8080:8080']);
    // An unrelated snapshot keeps the per-start choice.
    composer.ports = [];
    composer.sync({ ...snapshot, settings, revision: 9 });
    expect(composer.ports).toEqual([]);
    const fresh = new Composer();
    fresh.sync({ ...snapshot, settings });
    expect(fresh.ports).toEqual(['127.0.0.1:8080:8080']);
    // The form holds its own copy, never the snapshot's array.
    fresh.ports.push('127.0.0.1:1:1');
    expect(settings.docker.ports).toEqual(['127.0.0.1:8080:8080']);
  });

  it('sends a repository with an empty folder, a folder as typed', () => {
    const { composer } = loaded();
    composer.folder = ' https://github.com/demo-org/kunden-portal.git ';
    expect(composer.target).toEqual({
      kind: 'repo',
      repo: { owner: 'demo-org', name: 'kunden-portal' },
    });
    const request = composer.request();
    expect(request.folder).toBe('');
    expect(request.repo).toEqual({ owner: 'demo-org', name: 'kunden-portal' });
    composer.folder = 'C:\\Users\\demo\\x';
    expect(composer.request()).not.toHaveProperty('repo');
    expect(composer.request().folder).toBe('C:\\Users\\demo\\x');
    // Search text is neither: the composer blocks the start on it.
    composer.folder = 'tray agent';
    expect(composer.target).toEqual({ kind: 'search', query: 'tray agent' });
    expect(composer.request()).not.toHaveProperty('repo');
  });

  it('opens with an empty folder even when recents exist', () => {
    const { snapshot } = loaded();
    const recent = snapshot.recents.find((item) => item.repo)!;
    // No recent seeds the field (owner request, #20): it opens empty.
    const fresh = new Composer();
    fresh.sync({ ...snapshot, recents: [recent] });
    expect(fresh.folder).toBe('');
  });

  it('starts from the native default permission before any snapshot', () => {
    expect(new Composer().options).toEqual({
      model: 'default',
      effort: 'default',
      permission: 'auto',
      extraArgs: '',
    });
  });
});
