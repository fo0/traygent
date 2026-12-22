import { describe, expect, it } from 'vitest';
import { Composer } from './composerState.svelte';
import { demoSettings, demoSnapshot } from './demoData';
import { typedPorts } from './ports';
import { SettingsDraft } from './settingsDraft.svelte';

/* A port typed but not added yet (docs/SPEC.md → Ports). */
const WEB = '127.0.0.1:3000:3000';

describe('typedPorts', () => {
  it('adds a valid text, names a refused one and ignores a blank one', () => {
    expect(typedPorts([WEB], ' ')).toEqual({ list: [WEB], problem: '' });
    expect(typedPorts([WEB], '8080:80, 3000')).toEqual({
      list: [WEB, '127.0.0.1:8080:80'],
      problem: '',
    });
    expect(typedPorts([WEB], '3000:80')).toEqual({
      list: [WEB],
      problem: 'Host-Port 3000 ist doppelt belegt.',
    });
  });
});

describe('the composer’s typed port', () => {
  const docker = () => {
    const composer = new Composer();
    composer.sync(demoSnapshot());
    composer.selectEnv('docker');
    return composer;
  };

  it('holds a Docker start only while it is refused, and stays', () => {
    const composer = docker();
    composer.portText = '80:';
    expect(composer.portsProblem).toBe('Port „80:“ ist ungültig.');
    composer.takePorts();
    expect(composer.portText).toBe('80:');
    composer.selectEnv('local');
    expect(composer.portsProblem).toBe('');
    composer.selectEnv('docker');
    composer.portText = '3000';
    expect(composer.portsProblem).toBe('');
    composer.takePorts();
    expect(composer.request().ports).toEqual([WEB]);
    expect(composer.portText).toBe('');
  });

  it('survives the settle of a start when typed meanwhile', () => {
    const composer = docker();
    composer.portText = '3000';
    composer.takePorts();
    const pressed = composer.pressed();
    composer.portText = '5173';
    composer.launched(pressed);
    expect(composer.ports).toEqual([]);
    expect(composer.portText).toBe('5173');
    composer.launched();
    expect(composer.portText).toBe('');
  });
});

describe('the typed default port in Settings', () => {
  it('is a staged change „Speichern“ takes along', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.portText = '3000';
    expect(draft.dirty).toBe(true);
    expect(draft.invalid).toBe(false);
    expect(draft.current().docker.ports).toEqual([WEB]);
    draft.commit(draft.current());
    expect(draft.portText).toBe('');
    expect(draft.dirty).toBe(false);
  });

  it('blocks „Speichern“ while refused', () => {
    const draft = new SettingsDraft(demoSettings());
    draft.portText = '80:';
    expect(draft.dirty).toBe(true);
    expect(draft.problem('docker.ports')).toBe('Port „80:“ ist ungültig.');
    expect(draft.invalidIn('docker')).toBe(true);
  });

  it('never blocks from a hidden Docker section: joined or dropped', () => {
    for (const [text, ports] of [
      ['5173', [WEB, '127.0.0.1:5173:5173']],
      ['80:', [WEB]],
    ] as const) {
      const draft = new SettingsDraft(demoSettings());
      draft.value.docker.ports = [WEB];
      draft.portText = text;
      draft.toggleEnv('docker', false);
      expect(draft.invalid).toBe(false);
      expect(draft.current().docker.ports).toEqual(ports);
    }
  });
});
