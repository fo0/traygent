import { describe, expect, it } from 'vitest';
import {
  cloudControls,
  cloudEnvItems,
  cloudEnvLabel,
  cloudOptions,
  cloudSessions,
  cloudStart,
  cloudStartProblem,
  defaultCloudEnv,
  providerHint,
  storedCloud,
} from './cloudStart';
import type { CodexCloudSettings, LaunchOptions } from './types';

const ALL = ['new', 'continue', 'resume'] as const;
const saved: CodexCloudSettings = {
  environments: [
    { id: 'env_api', name: 'API' },
    { id: 'env_web', name: 'Webshop' },
  ],
  defaultEnvironment: 'env_web',
};

describe('the chips under Cloud', () => {
  it('offers each agent its own session modes', () => {
    expect(cloudSessions('claude', ALL)).toEqual(['new']);
    expect(cloudSessions('codex', ALL)).toEqual(['new', 'continue', 'resume']);
    expect(cloudSessions('antigravity', ALL)).toEqual(['new', 'continue']);
    expect(cloudSessions('opencode', ALL)).toEqual(['new']);
    // Never a mode the catalog entry does not list.
    expect(cloudSessions('codex', ['new', 'continue'])).toEqual([
      'new',
      'continue',
    ]);
    expect(cloudSessions('antigravity', [])).toEqual(['new']);
  });

  it('shows Modell and Environment for Codex on a new session only', () => {
    expect(cloudControls('codex', 'new')).toEqual({
      model: true,
      environment: true,
      prompt: 'optional',
    });
    for (const session of ['continue', 'resume'] as const)
      expect(cloudControls('codex', session)).toEqual({
        model: false,
        environment: false,
        prompt: 'none',
      });
    expect(cloudControls('claude', 'new')).toEqual({
      model: false,
      environment: false,
      prompt: 'required',
    });
    expect(cloudControls('antigravity', 'new')).toEqual({
      model: false,
      environment: false,
      prompt: 'none',
    });
  });

  it('names who decides approvals, Antigravity with its own text', () => {
    expect(providerHint('claude')).toBe('Freigaben legt der Anbieter fest');
    expect(providerHint('codex')).toBe('Freigaben legt der Anbieter fest');
    expect(providerHint('antigravity')).toBe(
      'Remote-Agent läuft ohne Rückfragen (always-proceed)',
    );
  });
});

describe('the „Environment“ choices', () => {
  it('lists „Standard“ and the saved environments by name', () => {
    expect(cloudEnvItems(saved)).toEqual([
      { id: '', label: 'Standard' },
      { id: 'env_api', label: 'API', title: 'env_api' },
      { id: 'env_web', label: 'Webshop', title: 'env_web' },
    ]);
    expect(cloudEnvItems(undefined)).toEqual([{ id: '', label: 'Standard' }]);
  });

  it('shows a duplicate name or „Standard“ as name (id)', () => {
    const cloud = {
      environments: [
        { id: 'a1', name: 'Shop' },
        { id: 'b2', name: 'shop ' },
        { id: 'c3', name: 'STANDARD' },
        { id: 'd4', name: 'Docs' },
      ],
    };
    expect(cloudEnvItems(cloud).map((item) => item.label)).toEqual([
      'Standard',
      'Shop (a1)',
      'shop  (b2)',
      'STANDARD (c3)',
      'Docs',
    ]);
    expect(cloudEnvLabel(cloud, 'c3')).toBe('STANDARD (c3)');
  });

  it('keeps a stored id the list no longer has, as the id itself', () => {
    expect(cloudEnvItems(saved, 'env_gone').at(-1)).toEqual({
      id: 'env_gone',
      label: 'env_gone',
    });
    expect(cloudEnvLabel(saved, 'env_gone')).toBe('env_gone');
    expect(cloudEnvLabel(saved, 'env_api')).toBe('API');
    expect(cloudEnvLabel(saved, undefined)).toBe('Standard');
  });

  it('starts at the saved default while the list has it', () => {
    expect(defaultCloudEnv(saved)).toBe('env_web');
    expect(defaultCloudEnv({ ...saved, defaultEnvironment: 'gone' })).toBe('');
    expect(defaultCloudEnv(undefined)).toBe('');
  });
});

describe('what a cloud start sends', () => {
  it('sends the trimmed prompt and, for Codex, the environment', () => {
    expect(cloudStart('claude', 'new', '  Fix it  ', 'env_api')).toEqual({
      prompt: 'Fix it',
    });
    expect(cloudStart('codex', 'new', 'Fix it', ' env_api ')).toEqual({
      prompt: 'Fix it',
      environment: 'env_api',
    });
    // „Standard“ sends no `--env`.
    expect(cloudStart('codex', 'new', '', '')).toEqual({ prompt: '' });
    expect(cloudStart('antigravity', 'new', 'ignored', 'env_api')).toEqual({
      prompt: '',
    });
  });

  it('sends neither on a resumed Codex session', () => {
    for (const session of ['continue', 'resume'] as const)
      expect(cloudStart('codex', session, 'Fix it', 'env_api')).toEqual({
        prompt: '',
      });
  });

  it('carries the model for Codex on a new session and nothing else', () => {
    const options: LaunchOptions = {
      model: 'gpt-6.1-sol',
      effort: 'high',
      permission: 'bypass',
      extraArgs: '--verbose',
    };
    expect(cloudOptions('codex', 'new', options)).toEqual({
      model: 'gpt-6.1-sol',
      effort: 'default',
      permission: 'bypass',
      extraArgs: '',
    });
    expect(cloudOptions('codex', 'continue', options).model).toBe('default');
    expect(cloudOptions('claude', 'new', options).model).toBe('default');
  });

  it('checks prompt, environment id and Codex model', () => {
    expect(cloudStartProblem('claude', { prompt: '' }, 'default')).toBe(
      'Prompt fehlt',
    );
    expect(
      cloudStartProblem(
        'codex',
        { prompt: '', environment: '-bad' },
        'default',
      ),
    ).toBe('Die ID des Cloud-Environments ist ungültig.');
    expect(cloudStartProblem('codex', { prompt: '' }, '-m')).toBe(
      'Ungültiges Modell.',
    );
    // Only Codex sends a model.
    expect(cloudStartProblem('claude', { prompt: 'x' }, '-m')).toBe('');
    expect(
      cloudStartProblem(
        'codex',
        { prompt: 'ok', environment: 'env_api' },
        'gpt-6.1-sol',
      ),
    ).toBe('');
    expect(
      cloudStartProblem('codex', { prompt: 'a & b' }, 'default', 'Codex'),
    ).toMatch(/^Der Prompt für Codex darf bei einer npm-Installation/);
  });
});

describe('storedCloud', () => {
  it('keeps cloud for a Cloud row only', () => {
    const cloud = { prompt: 'Fix it', environment: 'env_api' };
    expect(storedCloud('codex', 'local', cloud)).toBeUndefined();
    expect(storedCloud('codex', 'docker', cloud)).toBeUndefined();
    expect(storedCloud('codex', 'cloud', cloud)).toEqual(cloud);
    // A Cloud row always has it.
    expect(storedCloud('codex', 'cloud', undefined)).toEqual({ prompt: '' });
  });

  it('keeps the environment for Codex only and no prompt for Antigravity', () => {
    const cloud = { prompt: ' Fix it ', environment: ' env_api ' };
    expect(storedCloud('claude', 'cloud', cloud)).toEqual({ prompt: 'Fix it' });
    expect(storedCloud('antigravity', 'cloud', cloud)).toEqual({ prompt: '' });
    expect(storedCloud('codex', 'cloud', cloud)).toEqual({
      prompt: 'Fix it',
      environment: 'env_api',
    });
    expect(
      storedCloud('codex', 'cloud', { prompt: '', environment: '  ' }),
    ).toEqual({ prompt: '' });
  });
});
