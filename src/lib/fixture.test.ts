import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { startState } from './agents';
import { codexCloudProblem, emptyCodexCloud } from './codexCloud';
import { Composer } from './composerState.svelte';
import { demoCatalog } from './demoData';
import { envsProblem } from './environments';
import { setLang } from './i18n';
import { portListProblem } from './ports';
import type { Snapshot } from './types';

/*
 * The golden fixture a Rust test writes (fixtures/snapshot.default.json) must
 * satisfy `Snapshot` in src/lib/types.ts. JSON carries no types, so each
 * object is checked against the contract's required and optional keys and
 * every union against its values. It is the snapshot of a fresh install on
 * an English system — the production default (ADR-0019) — so its texts are
 * compared with the English demo catalog and English panel texts.
 */
const fixture: Record<string, unknown> = JSON.parse(
  readFileSync(join(process.cwd(), 'fixtures/snapshot.default.json'), 'utf8'),
);

const AGENTS = ['claude', 'opencode', 'codex', 'antigravity'];
const ENVS = ['local', 'docker', 'wsl', 'cloud'];
/** A fresh install offers every environment but Cloud (ADR-0018). */
const DEFAULT_ENVS = ['local', 'docker', 'wsl'];
const PERMISSIONS = ['ask', 'auto', 'bypass'];
const SESSIONS = ['new', 'continue', 'resume'];
const STATES = ['ready', 'missing', 'stopped', 'unavailable', 'unknown'];
const TERMINALS = ['windowsTerminal', 'console'];

type Shape = { required: string[]; optional?: string[] };
function expectShape(value: unknown, shape: Shape, where: string) {
  expect(value, where).toBeTypeOf('object');
  const keys = Object.keys(value as object);
  for (const key of shape.required)
    expect(keys, `${where}.${key}`).toContain(key);
  const known = [...shape.required, ...(shape.optional ?? [])];
  expect(
    keys.filter((key) => !known.includes(key)),
    `${where}: keys outside the contract`,
  ).toEqual([]);
}
const OPTIONS: Shape = {
  required: ['model', 'effort', 'permission', 'extraArgs'],
};
const CHOICE: Shape = {
  required: ['id', 'label'],
  optional: ['hint', 'efforts'],
};

describe('golden snapshot fixture', () => {
  it('has exactly the Snapshot keys and is never demo', () => {
    expectShape(
      fixture,
      {
        required: [
          'demo',
          'language',
          'settings',
          'catalog',
          'portPresets',
          'agents',
          'environments',
          'recents',
          'github',
          'detecting',
          'agentUpdates',
          'agentUpdatesRunning',
          'profiles',
          'revision',
        ],
        optional: ['notice', 'checkedAt'],
      },
      'snapshot',
    );
    expect(fixture.demo).toBe(false);
    // Written on an English system, the production default (ADR-0019).
    expect(fixture.language).toBe('en');
    expect(fixture.detecting).toBeTypeOf('boolean');
    expect(Number.isSafeInteger(fixture.revision), 'revision').toBe(true);
    expect(fixture.revision as number).toBeGreaterThanOrEqual(0);
    if ('notice' in fixture) expect(fixture.notice).toBeTypeOf('string');
    expect(Array.isArray(fixture.recents)).toBe(true);
    // No agent update ran before the app started.
    expect(fixture.agentUpdates).toEqual([]);
    expect(fixture.agentUpdatesRunning).toBe(false);
  });

  it('carries valid settings', () => {
    const settings = (fixture as unknown as Snapshot).settings;
    expectShape(
      settings,
      {
        required: [
          'defaultAgent',
          'defaultEnv',
          'environments',
          'shownAgents',
          'terminal',
          'sharedWindow',
          'agents',
          'docker',
          'quotaBars',
          'quotaHideEmpty',
          'quotaReads',
          'quotaRefreshMinutes',
          'quotaProfiles',
          'github',
          'codexCloud',
          'agentUpdates',
          'autoInstallUpdates',
          'profiles',
          'agentProfile',
          'profileShare',
          'logLevel',
          'language',
        ],
      },
      'settings',
    );
    expect(settings.language).toBe('system');
    expect(settings.quotaRefreshMinutes).toBe(15);
    expect(settings.shownAgents).toEqual(AGENTS);
    // A fresh install has no extra profile and starts every agent with its own.
    for (const agent of AGENTS) {
      const id = agent as keyof typeof settings.profiles;
      expect(settings.quotaBars?.[id]).toEqual(['week']);
      expect(settings.quotaHideEmpty?.[id], `quotaHideEmpty.${agent}`).toEqual(
        [],
      );
      expect(settings.quotaReads?.[id], `quotaReads.${agent}`).toBe(
        agent === 'opencode',
      );
      // The tile shows the start profile alone.
      expect(settings.quotaProfiles?.[id], `quotaProfiles.${agent}`).toEqual(
        [],
      );
      expect(settings.profiles[id], `settings.profiles.${agent}`).toEqual([]);
      expect(settings.agentProfile[id], `agentProfile.${agent}`).toBe(
        'default',
      );
      // Nothing shared beyond the built-in lists.
      expect(settings.profileShare[id], `profileShare.${agent}`).toEqual({
        dirs: [],
        files: [],
      });
    }
    // Agent CLIs update automatically only after the user opted in.
    expect(settings.agentUpdates).toBe(false);
    // Traygent itself updates automatically unless the user turns it off (ADR-0020).
    expect(settings.autoInstallUpdates).toBe(true);
    // The log starts at „Info“, so sign-ins run hidden (#109).
    expect(settings.logLevel).toBe('info');
    expectShape(settings.github, { required: ['cloneRoot'] }, 'github');
    expect(settings.github.cloneRoot).toBeTypeOf('string');
    expect(AGENTS).toContain(settings.defaultAgent);
    expect(ENVS).toContain(settings.defaultEnv);
    // In order, without Cloud: a fresh install offers what it always did.
    expect(settings.environments).toEqual(DEFAULT_ENVS);
    expect(settings.defaultEnv).not.toBe('cloud');
    expect(envsProblem(settings), 'environments').toBe('');
    // No Codex Cloud environment is saved; „Standard“ is the default.
    expectShape(
      settings.codexCloud,
      { required: ['environments', 'defaultEnvironment'] },
      'codexCloud',
    );
    expect(settings.codexCloud).toEqual(emptyCodexCloud());
    expect(codexCloudProblem(settings.codexCloud), 'codexCloud').toBe('');
    expect(TERMINALS).toContain(settings.terminal);
    // A fresh install opens a window per session, as before.
    expect(settings.sharedWindow).toBe(false);
    expect(Object.keys(settings.agents).sort()).toEqual([...AGENTS].sort());
    for (const agent of AGENTS) {
      const options = settings.agents[agent as keyof typeof settings.agents];
      expectShape(options, OPTIONS, `settings.agents.${agent}`);
      expect(PERMISSIONS).toContain(options.permission);
    }
    expectShape(
      settings.docker,
      {
        required: [
          'images',
          'ghToken',
          'ports',
          'socket',
          'manageNode',
          'chrome',
        ],
      },
      'docker',
    );
    // mise supplies the Linux Node unless switched off.
    expect(settings.docker.manageNode).toBe(true);
    // Chrome with the user's sign-ins stays out of reach unless switched on.
    expect(settings.docker.chrome).toBe(false);
    expect(portListProblem(settings.docker.ports), 'docker.ports').toBe('');
    expect(Object.keys(settings.docker.images).sort()).toEqual(
      [...AGENTS].sort(),
    );
  });

  it('lists a renderable catalog entry per agent', () => {
    const catalog = (fixture as unknown as Snapshot).catalog;
    const demo = demoCatalog('en');
    expect(catalog.map((entry) => entry.id)).toEqual(AGENTS);
    for (const entry of catalog) {
      expectShape(
        entry,
        {
          required: [
            'id',
            'label',
            'models',
            'freeModel',
            'efforts',
            'permissions',
            'sessions',
            'environments',
            'install',
            'profiles',
          ],
        },
        entry.id,
      );
      expect(entry.profiles, `${entry.id}: profiles`).toBe(
        entry.id === 'claude',
      );
      expect(entry.models[0]?.id, `${entry.id}: first model`).toBe('default');
      if (entry.id === 'codex') {
        expect(demo.find((item) => item.id === 'codex')?.models).toEqual(
          entry.models,
        );
      }
      // The demo's Antigravity entry is the native one, field by field.
      if (entry.id === 'antigravity')
        expect(demo.find((item) => item.id === 'antigravity')).toEqual(entry);
      for (const choice of [...entry.models, ...entry.efforts])
        expectShape(choice, CHOICE, `${entry.id} choice`);
      expect(entry.permissions.map((p) => p.id)).toEqual(PERMISSIONS);
      for (const permission of entry.permissions)
        expectShape(
          permission,
          { required: ['id', 'label', 'hint', 'danger'] },
          `${entry.id} permission`,
        );
      expect(entry.sessions).toContain('new');
      for (const mode of entry.sessions) expect(SESSIONS).toContain(mode);
      // Cloud for every agent whose CLI has a cloud start, as in the demo.
      expect(entry.environments, `${entry.id}: environments`).toEqual(
        entry.id === 'opencode'
          ? ['local', 'docker']
          : ['local', 'docker', 'cloud'],
      );
      expect(demo.find((item) => item.id === entry.id)?.environments).toEqual(
        entry.environments,
      );
      expectShape(
        entry.install,
        { required: ['command', 'docsUrl'], optional: ['update', 'requires'] },
        `${entry.id} install`,
      );
    }
  });

  it('offers the port presets of docs/SPEC.md → Ports', () => {
    const presets = (fixture as unknown as Snapshot).portPresets;
    for (const preset of presets)
      expectShape(preset, { required: ['port', 'label'] }, 'port preset');
    expect(presets.map((preset) => preset.port)).toEqual([
      3000, 5173, 4200, 8000, 8080, 5000, 4321, 6006,
    ]);
    expect(presets.every((preset) => preset.label.length > 0)).toBe(true);
  });

  it('starts without a GitHub account and an empty listing', () => {
    const github = (fixture as unknown as Snapshot).github;
    expectShape(
      github,
      {
        required: ['repos', 'loading', 'defaultCloneRoot'],
        optional: ['account', 'error', 'listedAt'],
      },
      'github',
    );
    expect(github.account).toBeUndefined();
    expect(github.repos).toEqual([]);
    expect(github.loading).toBeTypeOf('boolean');
    expect(github.defaultCloneRoot).toBeTypeOf('string');
  });

  it('probes every agent locally and in Docker, and every environment', () => {
    const snapshot = fixture as unknown as Snapshot;
    for (const status of snapshot.agents) {
      expectShape(
        status,
        {
          required: ['agent', 'env', 'state'],
          optional: ['version', 'path', 'detail'],
        },
        'agent status',
      );
      expect(STATES).toContain(status.state);
    }
    const pairs = snapshot.agents.map((s) => `${s.agent}:${s.env}`).sort();
    expect(pairs).toEqual(
      AGENTS.flatMap((agent) => [`${agent}:docker`, `${agent}:local`]).sort(),
    );
    // Cloud has no probe of its own: its readiness is the local CLI's.
    expect(snapshot.environments.map((env) => env.env)).toEqual(DEFAULT_ENVS);
    for (const env of snapshot.environments) {
      expectShape(
        env,
        { required: ['env', 'state'], optional: ['version', 'detail'] },
        'environment',
      );
      expect(STATES).toContain(env.state);
    }
  });

  it('lists „Standard“ (“Default”) alone for every agent with profiles', () => {
    const snapshot = fixture as unknown as Snapshot;
    const agents = snapshot.catalog.filter((entry) => entry.profiles);
    expect(snapshot.profiles.map((p) => `${p.agent}:${p.id}`)).toEqual(
      agents.map((entry) => `${entry.id}:default`),
    );
    for (const status of snapshot.profiles) {
      expectShape(
        status,
        {
          required: ['agent', 'id', 'label', 'dir', 'signedIn'],
          optional: [
            'icon',
            'account',
            'organization',
            'plan',
            'syncedAt',
            'syncError',
          ],
        },
        'profile status',
      );
      expect(status.label).toBe('Default');
      expect(status.signedIn).toBeTypeOf('boolean');
    }
  });

  it('drives the composer like the demo does', () => {
    setLang('en');
    const snapshot = fixture as unknown as Snapshot;
    const composer = new Composer();
    composer.sync(snapshot);
    expect(composer.agent).toBe(snapshot.settings.defaultAgent);
    expect(composer.options).toEqual(
      snapshot.settings.agents[snapshot.settings.defaultAgent],
    );
    expect(startState(snapshot, { ...composer.request(), folder: '' })).toEqual(
      { kind: 'blocked', reason: 'Choose a folder' },
    );
  });
});
