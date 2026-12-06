import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { demoSettings, demoSnapshot } from './demoData';
import { quotaContexts } from './quotaContexts';
import {
  agentsProblem,
  lastAgent,
  listedAgents,
  normalizeAgents,
  shownAgent,
  shownAgents,
  toggleAgent,
} from './shownAgents';
import { settingsProblems } from './validation';

describe('shown agents', () => {
  it('keeps each agent once in catalog order; none or no list shows all', () => {
    expect(normalizeAgents(['codex', 'claude', 'codex'])).toEqual([
      'claude',
      'codex',
    ]);
    const all = ['claude', 'opencode', 'codex', 'antigravity'];
    expect(shownAgents(undefined)).toEqual(all);
    expect(shownAgents([])).toEqual(all);
    expect(shownAgents(['codex'])).toEqual(['codex']);
    // Antigravity comes last (`AgentId::ALL`).
    expect(normalizeAgents(['antigravity', 'claude'])).toEqual([
      'claude',
      'antigravity',
    ]);
  });

  it('falls back to the default agent, else to the first shown', () => {
    const settings = demoSettings();
    settings.shownAgents = ['opencode', 'codex'];
    settings.defaultAgent = 'codex';
    expect(shownAgent('opencode', settings)).toBe('opencode');
    expect(shownAgent('claude', settings)).toBe('codex');
    settings.defaultAgent = 'claude';
    expect(shownAgent('claude', settings)).toBe('opencode');
    expect(shownAgent('codex', undefined)).toBe('codex');
  });

  it('stages a toggle; a hidden default moves to the first shown agent', () => {
    const settings = demoSettings();
    settings.shownAgents = ['claude', 'opencode', 'codex'];
    toggleAgent(settings, 'claude', false);
    expect(settings.shownAgents).toEqual(['opencode', 'codex']);
    expect(settings.defaultAgent).toBe('opencode');
    toggleAgent(settings, 'opencode', false);
    expect(settings.defaultAgent).toBe('codex');
    expect(lastAgent(settings.shownAgents, 'codex')).toBe(true);
    expect(lastAgent(settings.shownAgents, 'claude')).toBe(false);
    toggleAgent(settings, 'claude', true);
    expect(settings.shownAgents).toEqual(['claude', 'codex']);
    expect(settings.defaultAgent).toBe('codex');
    expect(lastAgent(settings.shownAgents, 'codex')).toBe(false);
  });

  it('mirrors the native rules under the „shownAgents“ field', () => {
    const settings = demoSettings();
    expect(agentsProblem(settings)).toBe('');
    expect(agentsProblem({ ...settings, shownAgents: [] })).toBe(
      'Mindestens ein Agent muss aktiv sein.',
    );
    expect(agentsProblem({ ...settings, shownAgents: ['codex'] })).toBe(
      'Der Standard-Agent ist ausgeblendet.',
    );
    expect(settingsProblems({ ...settings, shownAgents: [] })).toEqual({
      shownAgents: 'Mindestens ein Agent muss aktiv sein.',
    });
  });

  it('lists a hidden agent in „Agenten“ only when the dialog opened at it', () => {
    expect(listedAgents(['claude', 'codex'], 'opencode')).toEqual([
      'claude',
      'opencode',
      'codex',
    ]);
    expect(listedAgents(['claude', 'codex'], null)).toEqual([
      'claude',
      'codex',
    ]);
  });

  it('reads no quota for a hidden agent', () => {
    const data = demoSnapshot();
    data.settings.quotaReads = { claude: true, opencode: true, codex: true };
    const agents = () =>
      quotaContexts(data, 'claude', 'default', 'local').map((c) => c.agent);
    expect(agents()).toContain('opencode');
    data.settings.shownAgents = ['claude', 'codex'];
    expect(agents()).not.toContain('opencode');
    expect(agents()).toContain('codex');
  });
});

describe('Composer with hidden agents', () => {
  it('offers only the shown agents and starts on a shown one', () => {
    const snapshot = demoSnapshot();
    snapshot.settings.shownAgents = ['opencode', 'codex'];
    const composer = new Composer();
    composer.sync(snapshot);
    expect(composer.agents).toEqual(['opencode', 'codex']);
    expect(composer.agent).toBe('opencode');
    expect(composer.options).toEqual(snapshot.settings.agents.opencode);
  });

  it('switches to the default agent when a saved dialog hides the selected one', () => {
    const snapshot = demoSnapshot();
    const composer = new Composer();
    composer.sync(snapshot);
    composer.selectAgent('opencode');
    composer.options.model = 'opencode/other';
    composer.session = 'continue';
    const settings = structuredClone(snapshot.settings);
    settings.shownAgents = ['claude', 'codex'];
    composer.sync({ ...snapshot, settings, revision: snapshot.revision + 1 });
    expect(composer.agents).toEqual(['claude', 'codex']);
    expect(composer.agent).toBe('claude');
    expect(composer.options).toEqual(settings.agents.claude);
    expect(composer.session).toBe('new');
    expect(composer.profile).toBe('default');
  });

  it('adopts a recent of a hidden agent with the shown fallback’s defaults', () => {
    const snapshot = demoSnapshot();
    const recent = snapshot.recents.find(
      (item) => item.agent === 'claude' && item.env === 'docker',
    )!;
    snapshot.settings.shownAgents = ['opencode', 'codex'];
    snapshot.settings.defaultAgent = 'codex';
    const composer = new Composer();
    composer.sync(snapshot);
    composer.adopt(recent);
    expect(recent.agent).toBe('claude');
    expect(composer.request()).toEqual({
      agent: 'codex',
      env: 'docker',
      folder: recent.folder,
      options: snapshot.settings.agents.codex,
      session: 'new',
      ports: recent.ports,
    });
  });
});
