import { describe, expect, it } from 'vitest';
import {
  MAX_CLOUD_ENVIRONMENTS,
  cloudEntryProblem,
  cloudIdValid,
  cloudNameProblem,
  codexCloudProblem,
  emptyCodexCloud,
  normalizeCodexCloud,
} from './codexCloud';
import { demoSettings } from './demoData';
import { setLang } from './i18n';
import { SettingsDraft } from './settingsDraft.svelte';
import type { CodexCloudEnvironment, CodexCloudSettings } from './types';
import { trimSpace } from './unicodeTrim';
import { settingsProblems } from './validation';

const env = (id: string, name = 'Demo'): CodexCloudEnvironment => ({
  id,
  name,
});
const cloud = (
  environments: CodexCloudEnvironment[],
  defaultEnvironment = '',
): CodexCloudSettings => ({ environments, defaultEnvironment });

// Mirrors src-tauri/src/settings/codex_cloud/tests.rs, message for message.
describe('Codex Cloud environments', () => {
  it('are empty by default, with „Standard“ chosen', () => {
    expect(emptyCodexCloud()).toEqual({
      environments: [],
      defaultEnvironment: '',
    });
    expect(demoSettings().codexCloud).toEqual(emptyCodexCloud());
    expect(codexCloudProblem(emptyCodexCloud())).toBe('');
    // Settings from before the field read as the empty list.
    expect(normalizeCodexCloud(undefined)).toEqual(emptyCodexCloud());
  });

  it('take ids of 1–64 safe characters that start with a letter or digit', () => {
    for (const id of ['a', '0', 'env_demo-1', 'Demo_ENV', 'a'.repeat(64)])
      expect(cloudIdValid(id), id).toBe(true);
    const invalid = [
      '',
      '-env',
      '_env',
      'a b',
      'a.b',
      'a/b',
      "a'b",
      'a"b',
      'a&b',
      'ä',
      'a\nb',
      'a'.repeat(65),
    ];
    for (const id of invalid) {
      expect(cloudIdValid(id), JSON.stringify(id)).toBe(false);
      expect(codexCloudProblem(cloud([env(id)])), JSON.stringify(id)).toBe(
        'Die ID eines Cloud-Environments ist ungültig.',
      );
    }
  });

  it('take names of 1–60 characters without control or format characters', () => {
    for (const name of ['Demo', '"quoted" & more', 'ä'.repeat(60)])
      expect(cloudNameProblem(name), name).toBe('');
    expect(cloudNameProblem('   ')).toBe(
      'Der Name eines Cloud-Environments fehlt.',
    );
    expect(cloudNameProblem('a'.repeat(61))).toBe(
      'Der Name eines Cloud-Environments ist zu lang (höchstens 60 Zeichen).',
    );
    // An astral character counts once, as Rust counts `chars()`.
    expect(cloudNameProblem('𝒳'.repeat(60))).toBe('');
    for (const name of ['a\tb', 'a\nb', 'a\u0085b', 'a\u200Bb', 'a\u202Eb'])
      expect(cloudNameProblem(name), JSON.stringify(name)).toBe(
        'Der Name eines Cloud-Environments enthält unzulässige Zeichen.',
      );
    expect(cloudEntryProblem(env('env-1', ''))).toBe(
      'Der Name eines Cloud-Environments fehlt.',
    );
  });

  it('keep ids unique, names free, and at most 50 entries', () => {
    expect(
      codexCloudProblem(cloud([env('env-1'), env('env-1', 'Other')])),
    ).toBe('Cloud-Environment-ID „env-1“ ist doppelt vergeben.');
    expect(codexCloudProblem(cloud([env('env-1'), env('ENV-1')]))).toBe('');
    const list = (count: number) =>
      Array.from({ length: count }, (_, index) => env(`env-${index}`));
    expect(MAX_CLOUD_ENVIRONMENTS).toBe(50);
    expect(codexCloudProblem(cloud(list(50), 'env-49'))).toBe('');
    expect(codexCloudProblem(cloud(list(51)))).toBe(
      'Höchstens 50 Cloud-Environments möglich.',
    );
  });

  it('need „Standard“ or a listed id as the default', () => {
    expect(codexCloudProblem(cloud([env('env-1')], 'env-1'))).toBe('');
    for (const chosen of ['env-2', 'ENV-1'])
      expect(codexCloudProblem(cloud([env('env-1')], chosen))).toBe(
        'Das Standard-Cloud-Environment steht nicht in der Liste.',
      );
    expect(codexCloudProblem(cloud([], 'env-1'))).toBe(
      'Das Standard-Cloud-Environment steht nicht in der Liste.',
    );
  });

  it('are checked and stored trimmed, as natively', () => {
    const typed = cloud([env('  env-1 ', '  Demo  ')], ' env-1 ');
    expect(codexCloudProblem(typed)).toBe('');
    expect(normalizeCodexCloud(typed)).toEqual(
      cloud([env('env-1', 'Demo')], 'env-1'),
    );
  });

  it('trim exactly what Rust trims: U+0085 goes, U+FEFF stays', () => {
    // JS `trim()` would do the reverse of both.
    expect(trimSpace('\u0085 env-1\u00A0\u2003')).toBe('env-1');
    expect(trimSpace('\uFEFFenv-1\uFEFF')).toBe('\uFEFFenv-1\uFEFF');
    expect(trimSpace(' \t\n ')).toBe('');
    const next = cloud([env('\u0085env-1\u0085', '\u0085Demo\u0085')], 'env-1');
    expect(codexCloudProblem(next)).toBe('');
    expect(normalizeCodexCloud(next)).toEqual(
      cloud([env('env-1', 'Demo')], 'env-1'),
    );
    // U+FEFF is no white space: it stays and is refused as a format character.
    expect(cloudEntryProblem(env('\uFEFFenv-1', 'Demo'))).toBe(
      'Die ID eines Cloud-Environments ist ungültig.',
    );
    expect(cloudNameProblem('\uFEFFDemo')).toBe(
      'Der Name eines Cloud-Environments enthält unzulässige Zeichen.',
    );
    expect(cloudNameProblem('\u0085')).toBe(
      'Der Name eines Cloud-Environments fehlt.',
    );
  });

  it('tell ids apart by case, as natively', () => {
    expect(
      codexCloudProblem(cloud([env('env-1', 'A'), env('ENV-1', 'B')], 'ENV-1')),
    ).toBe('');
  });

  it('block „Speichern“ under their own settings field', () => {
    const settings = demoSettings();
    expect(settingsProblems(settings).codexCloud).toBeUndefined();
    settings.codexCloud = cloud([env('-flag')]);
    expect(settingsProblems(settings).codexCloud).toBe(
      'Die ID eines Cloud-Environments ist ungültig.',
    );
    const draft = new SettingsDraft(demoSettings());
    expect(draft.invalid).toBe(false);
    draft.value.codexCloud = cloud([env('env-1')], 'gone');
    expect(draft.dirty).toBe(true);
    expect(draft.problem('codexCloud')).toBe(
      'Das Standard-Cloud-Environment steht nicht in der Liste.',
    );
    expect(draft.invalid).toBe(true);
  });
});

describe('cloud environment problems in English (ADR-0019)', () => {
  it('follow the app language', () => {
    setLang('en');
    expect(cloudNameProblem(' ')).toBe(
      'The name of a cloud environment is missing.',
    );
    expect(cloudNameProblem('x'.repeat(61))).toBe(
      'The name of a cloud environment is too long (at most 60 characters).',
    );
    expect(cloudEntryProblem({ id: '-a', name: 'A' })).toBe(
      'The ID of a cloud environment is invalid.',
    );
    expect(
      codexCloudProblem({ environments: [], defaultEnvironment: 'gone' }),
    ).toBe('The default cloud environment is not in the list.');
  });
});
