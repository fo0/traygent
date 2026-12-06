import { describe, expect, it } from 'vitest';
import { demoSettings } from './demoData';
import { SettingsDraft } from './settingsDraft.svelte';

describe('SettingsDraft shown agents', () => {
  it('stages a hidden agent; the default follows it', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.toggleAgent('claude', false);
    expect(draft.current()).toMatchObject({
      shownAgents: ['opencode', 'codex', 'antigravity'],
      defaultAgent: 'opencode',
    });
    expect(draft.dirty).toBe(true);
    expect(draft.invalid).toBe(false);
    draft.toggleAgent('claude', true);
    expect(draft.current().shownAgents).toEqual([
      'claude',
      'opencode',
      'codex',
      'antigravity',
    ]);
  });

  it('marks the Umgebung group when the list is invalid', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.value.shownAgents = [];
    expect(draft.problem('shownAgents')).toBe(
      'Mindestens ein Agent muss aktiv sein.',
    );
    expect(draft.invalidIn('shownAgents')).toBe(true);
    expect(draft.invalidIn('agents')).toBe(false);
  });

  it('unticking an agent resets only its invalid fields', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    const codex = draft.value.agents.codex;
    codex.model = 'two words';
    codex.extraArgs = '--name "x"';
    codex.effort = 'high';
    draft.value.docker.images.codex = '';
    draft.value.docker.images.claude = '';
    draft.value.profileShare.codex = { dirs: ['..'], files: [] };
    expect(draft.problem('agents.codex.share.dirs')).not.toBe('');
    expect(draft.problem('agents.codex.model')).not.toBe('');
    expect(draft.problem('agents.codex.extraArgs')).not.toBe('');
    draft.toggleAgent('codex', false);
    // Nothing hidden blocks „Speichern“; the valid edit stays staged.
    expect(draft.problems).toEqual({ 'docker.images.claude': 'Image fehlt.' });
    expect(draft.current().agents.codex).toEqual({
      ...saved.agents.codex,
      effort: 'high',
    });
    expect(draft.current().docker.images.codex).toBe(saved.docker.images.codex);
    expect(draft.current().profileShare.codex).toEqual(
      saved.profileShare.codex,
    );
  });

  it('unticking Claude Code resets its invalid profiles with the chosen one', () => {
    const saved = demoSettings();
    const draft = new SettingsDraft(saved);
    draft.value.agentProfile.claude = 'gone';
    expect(draft.problem('agents.claude.profiles')).not.toBe('');
    draft.toggleAgent('claude', false);
    expect(draft.invalid).toBe(false);
    expect(draft.current().agentProfile.claude).toBe(saved.agentProfile.claude);
    expect(draft.current().profiles.claude).toEqual(saved.profiles.claude);
  });
});
