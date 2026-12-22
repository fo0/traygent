import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { demoSnapshot } from './demoData';
import type { AppSettings, Snapshot } from './types';

const loaded = (change: (snapshot: Snapshot) => void = () => {}) => {
  const composer = new Composer();
  const snapshot = demoSnapshot();
  change(snapshot);
  composer.sync({ ...snapshot });
  /** A saved settings dialog. */
  const save = (edit: (settings: AppSettings) => void) => {
    const settings = structuredClone(snapshot.settings);
    edit(settings);
    snapshot.settings = settings;
    composer.sync({ ...snapshot });
  };
  return { composer, snapshot, save };
};

describe('a saved option default', () => {
  it('leaves the chosen profile, session and cloud environment alone', () => {
    const { composer, save } = loaded((snapshot) => {
      snapshot.settings.codexCloud.environments = [{ id: 'env_a', name: 'A' }];
    });
    composer.profile = 'team';
    composer.session = 'resume';
    composer.cloudEnvironment = 'env_a';
    save((settings) => (settings.agents.claude.extraArgs = '--verbose'));
    expect(composer.options.extraArgs).toBe('--verbose');
    expect(composer.session).toBe('resume');
    expect(composer.cloudEnvironment).toBe('env_a');
    expect(composer.request().profile).toBe('team');
  });

  it('replaces its own option only, never another pick for the next start', () => {
    const { composer, save } = loaded((snapshot) => {
      snapshot.settings.agents.claude.permission = 'bypass';
    });
    composer.options.permission = 'ask';
    composer.options.model = 'opus';
    save((settings) => (settings.agents.claude.extraArgs = '--verbose'));
    expect(composer.options).toMatchObject({
      permission: 'ask',
      model: 'opus',
      extraArgs: '--verbose',
    });
    save((settings) => (settings.agents.claude.permission = 'auto'));
    expect(composer.options).toMatchObject({
      permission: 'auto',
      model: 'opus',
    });
  });

  it('drops a picked thinking level the new default model lacks', () => {
    const { composer, save } = loaded((snapshot) => {
      snapshot.catalog
        .find((entry) => entry.id === 'claude')!
        .models.find((model) => model.id === 'haiku')!.efforts = ['high'];
    });
    composer.options.effort = 'max';
    save((settings) => (settings.agents.claude.model = 'haiku'));
    expect(composer.options).toMatchObject({
      model: 'haiku',
      effort: 'default',
    });
  });

  it('still resets the whole form with a hidden agent or a new default one', () => {
    for (const edit of [
      (settings: AppSettings) =>
        (settings.shownAgents = settings.shownAgents.filter(
          (id) => id !== 'claude',
        )),
      (settings: AppSettings) => (settings.defaultAgent = 'codex'),
    ]) {
      const { composer, snapshot, save } = loaded();
      composer.session = 'resume';
      composer.profile = 'team';
      composer.options.model = 'opus';
      save(edit);
      expect(composer.agent).not.toBe('claude');
      expect(composer.session).toBe('new');
      expect(composer.profile).toBe('default');
      expect(composer.options).toEqual(
        snapshot.settings.agents[composer.agent],
      );
    }
  });
});
