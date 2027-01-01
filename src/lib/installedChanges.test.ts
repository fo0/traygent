import { describe, expect, it } from 'vitest';
import { CHANGES_KEY, changesOf, keepChanges } from './installedChanges';

/** An in-memory stand-in for localStorage. */
function memory(initial?: string) {
  const data = new Map<string, string>();
  if (initial !== undefined) data.set(CHANGES_KEY, initial);
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
  };
}
const DATE = '2026-11-01T09:05:00Z';
const found = (version: string, notes = `* change of ${version}`) => ({
  version,
  notes,
  date: DATE,
});

describe('the changes of the running version', () => {
  it('are the ones its update was offered with', () => {
    const storage = memory();
    keepChanges(
      found('2', "## What's Changed\n* feat: a by @x in https://x/1\n* fix: b"),
      storage,
    );
    expect(changesOf('2', storage)).toEqual({
      version: '2',
      date: DATE,
      changes: ['feat: a', 'fix: b'],
    });
    expect(changesOf('1', storage)).toBeUndefined();
  });

  it('outlive finds that were not installed, the newest five at most', () => {
    const storage = memory();
    for (const version of ['1', '2', '3', '4', '5'])
      keepChanges(found(version), storage);
    // Every check finds the same version again.
    keepChanges(found('5'), storage);
    expect(changesOf('1', storage)?.changes).toEqual(['change of 1']);
    keepChanges(found('6'), storage);
    expect(changesOf('1', storage)).toBeUndefined();
    expect(changesOf('6', storage)).toBeDefined();
  });

  it('notes without a bullet leave nothing', () => {
    const storage = memory();
    keepChanges(found('2', 'No additional release notes.'), storage);
    expect(storage.getItem(CHANGES_KEY)).toBeNull();
  });

  it('skips what it cannot read and recovers with the next find', () => {
    for (const broken of [
      '{',
      'null',
      '{"version":"2"}',
      '[null,3,{"version":"2","date":null,"changes":[]}]',
      '[{"version":"2","date":4,"changes":["x"]}]',
      '[{"version":"2","date":null,"changes":[1]}]',
    ]) {
      const storage = memory(broken);
      expect(changesOf('2', storage), broken).toBeUndefined();
      keepChanges(found('2'), storage);
      expect(changesOf('2', storage), broken).toBeDefined();
    }
  });

  it('a storage that refuses breaks neither the check nor the tab', () => {
    const refuse = () => {
      throw new Error('denied');
    };
    const storage = { getItem: refuse, setItem: refuse };
    expect(() => keepChanges(found('2'), storage)).not.toThrow();
    expect(changesOf('2', storage)).toBeUndefined();
  });
});
