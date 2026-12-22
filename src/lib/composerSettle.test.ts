import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { demoSnapshot } from './demoData';
import type { Snapshot } from './types';

const loaded = (change: (snapshot: Snapshot) => void = () => {}) => {
  const composer = new Composer();
  const snapshot = demoSnapshot();
  change(snapshot);
  composer.sync(snapshot);
  return { composer, snapshot };
};

describe('a start that settles', () => {
  it('keeps each field changed since its press and resets the rest', () => {
    const { composer, snapshot } = loaded((value) => {
      value.settings.agents.claude.permission = 'bypass';
    });
    composer.selectEnv('docker');
    composer.options.effort = 'high';
    composer.session = 'continue';
    composer.profile = 'team';
    composer.ports = ['127.0.0.1:3000:3000'];
    const pressed = composer.pressed();
    composer.options.permission = 'ask';
    composer.profile = 'test';
    composer.ports = [...composer.ports, '127.0.0.1:5173:5173'];
    composer.prompt = 'Next task';
    composer.launched(pressed);
    expect(composer.options).toEqual({
      ...snapshot.settings.agents.claude,
      permission: 'ask',
    });
    expect(composer.session).toBe('new');
    expect(composer.profile).toBe('test');
    expect(composer.ports).toEqual([
      '127.0.0.1:3000:3000',
      '127.0.0.1:5173:5173',
    ]);
    expect(composer.prompt).toBe('Next task');
  });

  it('takes everything it sent back to the defaults', () => {
    const { composer, snapshot } = loaded();
    composer.options.model = 'opus';
    composer.options.extraArgs = '--verbose';
    composer.session = 'resume';
    composer.profile = 'team';
    composer.cloudEnvironment = 'env_a';
    composer.prompt = 'Task';
    composer.ports = ['127.0.0.1:3000:3000'];
    composer.launched(composer.pressed());
    expect(composer.options).toEqual(snapshot.settings.agents.claude);
    expect(composer.session).toBe('new');
    expect(composer.profile).toBe('default');
    expect(composer.cloudEnvironment).toBe('');
    expect(composer.prompt).toBe('');
    expect(composer.ports).toEqual(snapshot.settings.docker.ports);
  });

  it('leaves the agent’s fields alone after an agent change', () => {
    const { composer, snapshot } = loaded((value) => {
      value.settings.agents.claude.permission = 'bypass';
      value.settings.agents.codex.permission = 'bypass';
    });
    composer.options.permission = 'ask';
    const pressed = composer.pressed();
    composer.selectAgent('codex');
    // The same value as at the press, but a choice made for Codex since.
    composer.options.permission = 'ask';
    composer.launched(pressed);
    expect(composer.agent).toBe('codex');
    expect(composer.options).toEqual({
      ...snapshot.settings.agents.codex,
      permission: 'ask',
    });
    // There and back counts too: the switch reset the fields already.
    const again = composer.pressed();
    composer.selectAgent('claude');
    composer.selectAgent('codex');
    composer.options.permission = 'ask';
    composer.launched(again);
    expect(composer.options.permission).toBe('ask');
  });

  it('keeps a permission cycled back to the sent value', () => {
    const { composer } = loaded((value) => {
      value.settings.agents.claude.permission = 'bypass';
    });
    composer.cyclePermission();
    expect(composer.options.permission).toBe('ask');
    const pressed = composer.pressed();
    for (let i = 0; i < 3; i++) composer.cyclePermission();
    expect(composer.options.permission).toBe('ask');
    composer.launched(pressed);
    expect(composer.options.permission).toBe('ask');
    // Untouched since its press, the next start's goes back to the default.
    composer.launched(composer.pressed());
    expect(composer.options.permission).toBe('bypass');
  });

  it('never pairs a newer model with a default level it lacks', () => {
    const { composer, snapshot } = loaded((value) => {
      value.settings.agents.claude.effort = 'max';
      value.catalog
        .find((entry) => entry.id === 'claude')!
        .models.find((model) => model.id === 'haiku')!.efforts = ['high'];
    });
    composer.options.effort = 'high';
    const pressed = composer.pressed();
    composer.options.model = 'haiku';
    composer.launched(pressed);
    expect(composer.options).toMatchObject({
      model: 'haiku',
      effort: 'default',
    });
    expect(snapshot.settings.agents.claude.effort).toBe('max');
  });
});
