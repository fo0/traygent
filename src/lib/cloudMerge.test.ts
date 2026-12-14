import { describe, expect, it } from 'vitest';
import {
  fetchedNotice,
  mergeCloudEnvironments,
  skippedNotice,
} from './cloudMerge';
import { MAX_CLOUD_ENVIRONMENTS } from './codexCloud';
import { setLang } from './i18n';
import {
  fetchHint,
  fetchLocked,
  newCloudEntryProblem,
  withoutCloudEntry,
} from './cloudSettings';

const env = (id: string, name = id) => ({ id, name });
const many = (count: number, prefix = 'old') =>
  Array.from({ length: count }, (_, index) => env(`${prefix}${index}`));

describe('mergeCloudEnvironments', () => {
  it('appends unknown ids in server order and removes nothing', () => {
    const staged = [env('b', 'Beta'), env('gone', 'Nur lokal')];
    const merged = mergeCloudEnvironments(staged, [
      env('z', 'Zeta'),
      env('b', 'Beta'),
      env('a', 'Alpha'),
    ]);
    expect(merged.environments).toEqual([
      env('b', 'Beta'),
      env('gone', 'Nur lokal'),
      env('z', 'Zeta'),
      env('a', 'Alpha'),
    ]);
    expect(merged).toMatchObject({ added: 2, skipped: 0, renamed: {} });
    // The staged list itself is untouched.
    expect(staged).toEqual([env('b', 'Beta'), env('gone', 'Nur lokal')]);
  });

  it('renames a known id in place and remembers the name before', () => {
    const merged = mergeCloudEnvironments(
      [env('a', 'Alt'), env('b', 'Bleibt')],
      [env('a', 'Neu'), env('b', 'Bleibt')],
    );
    expect(merged.environments).toEqual([env('a', 'Neu'), env('b', 'Bleibt')]);
    expect(merged.renamed).toEqual({ a: 'Alt' });
    expect(merged.added).toBe(0);
  });

  it('fills up to the cap and counts what it left out', () => {
    const staged = many(MAX_CLOUD_ENVIRONMENTS - 2);
    const merged = mergeCloudEnvironments(staged, [
      env('old0', 'Umbenannt'),
      ...many(5, 'new'),
    ]);
    expect(merged.environments).toHaveLength(MAX_CLOUD_ENVIRONMENTS);
    expect(merged.environments.slice(-2).map((entry) => entry.id)).toEqual([
      'new0',
      'new1',
    ]);
    expect(merged.added).toBe(2);
    expect(merged.skipped).toBe(3);
    // A rename still applies at the cap.
    expect(merged.environments[0]).toEqual(env('old0', 'Umbenannt'));
    expect(merged.renamed).toEqual({ old0: 'old0' });
  });

  it('adds nothing to a full list but still renames', () => {
    const merged = mergeCloudEnvironments(many(MAX_CLOUD_ENVIRONMENTS), [
      env('x'),
      env('old1', 'B'),
    ]);
    expect(merged.environments).toHaveLength(MAX_CLOUD_ENVIRONMENTS);
    expect(merged).toMatchObject({ added: 0, skipped: 1 });
    expect(merged.renamed).toEqual({ old1: 'old1' });
  });

  it('says how many were left out, and nothing when none were', () => {
    expect(skippedNotice(0)).toBe('');
    expect(skippedNotice(1)).toBe('1 Environment ausgelassen (höchstens 50).');
    expect(skippedNotice(3)).toBe('3 Environments ausgelassen (höchstens 50).');
  });

  it('says so when a good read found nothing (#191)', () => {
    expect(fetchedNotice(0)).toBe('Keine Environments gefunden.');
    expect(fetchedNotice(0, true)).toBe('Keine Environments gefunden.');
    expect(fetchedNotice(2)).toBe('Environments abgerufen.');
    expect(fetchedNotice(2, true)).toBe('Environments abgerufen (Demo).');
  });
});

describe('the staged list’s manual add and remove', () => {
  it('validates a typed entry like the saved list', () => {
    const list = [env('env-1', 'Eins')];
    expect(newCloudEntryProblem(list, env('env-2', 'Zwei'))).toBe('');
    expect(newCloudEntryProblem(list, env('-x', 'Zwei'))).toBe(
      'Die ID eines Cloud-Environments ist ungültig.',
    );
    expect(newCloudEntryProblem(list, env('env-2', ''))).toBe(
      'Der Name eines Cloud-Environments fehlt.',
    );
    expect(newCloudEntryProblem(list, env('env-1', 'Nochmal'))).toBe(
      'Cloud-Environment-ID „env-1“ ist doppelt vergeben.',
    );
    // Ids are case-sensitive, as natively.
    expect(newCloudEntryProblem(list, env('ENV-1', 'Gross'))).toBe('');
    expect(
      newCloudEntryProblem(many(MAX_CLOUD_ENVIRONMENTS), env('one-more')),
    ).toBe('Höchstens 50 Cloud-Environments möglich.');
  });

  it('removes an entry; a removed default falls back to „Standard“', () => {
    const cloud = {
      environments: [env('a'), env('b')],
      defaultEnvironment: 'b',
    };
    expect(withoutCloudEntry(cloud, 'a')).toEqual({
      environments: [env('b')],
      defaultEnvironment: 'b',
    });
    expect(withoutCloudEntry(cloud, 'b')).toEqual({
      environments: [env('a')],
      defaultEnvironment: '',
    });
  });

  it('spells the two tooltips of „Environments abrufen“ as the ADR does', () => {
    expect(fetchLocked()).toBe('Erst Cloud aktivieren und speichern');
    expect(fetchHint()).toBe(
      'Sendet das Zugriffstoken der Codex-CLI-Anmeldung an codex-cloud-backend.chatgpt.com (nicht offiziell dokumentierte Schnittstelle)',
    );
  });
});

describe('cloud environment notices in English (ADR-0019)', () => {
  it('follow the app language', () => {
    setLang('en');
    expect(skippedNotice(1)).toBe('1 environment left out (at most 50).');
    expect(skippedNotice(3)).toBe('3 environments left out (at most 50).');
    expect(fetchedNotice(0)).toBe('No environments found.');
    expect(fetchedNotice(2, true)).toBe('Environments fetched (demo).');
    expect(fetchLocked()).toBe('Turn on Cloud and save first');
    expect(fetchHint()).toContain('codex-cloud-backend.chatgpt.com');
    expect(newCloudEntryProblem([env('a')], env('a'))).toBe(
      'Cloud environment ID “a” is used twice.',
    );
  });
});
