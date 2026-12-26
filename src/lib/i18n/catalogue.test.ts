import { describe, expect, it } from 'vitest';
import { de } from './de';
import { en } from './en';

/*
 * Catalogue parity (ADR-0019). `pnpm check` already fails on a missing or
 * extra German key in a filled area; this also covers an area still typed
 * `{}`, the kind of every entry, the arity of a text with values and empty
 * strings.
 */
type Entry = string | ((...values: never[]) => string) | Tree;
interface Tree {
  [key: string]: Entry;
}

/** Every leaf as `path → kind`; a function carries its parameter count. */
function shape(tree: Tree, path = ''): Map<string, string> {
  const leaves = new Map<string, string>();
  for (const [key, entry] of Object.entries(tree)) {
    const at = path ? `${path}.${key}` : key;
    if (typeof entry === 'string') leaves.set(at, 'text');
    else if (typeof entry === 'function') leaves.set(at, `fn/${entry.length}`);
    else for (const [leaf, kind] of shape(entry, at)) leaves.set(leaf, kind);
  }
  return leaves;
}

function texts(tree: Tree, path = ''): [string, string][] {
  return Object.entries(tree).flatMap(([key, entry]): [string, string][] => {
    const at = path ? `${path}.${key}` : key;
    if (typeof entry === 'string') return [[at, entry]];
    return typeof entry === 'function' ? [] : texts(entry, at);
  });
}

describe('message catalogues', () => {
  it('have the same keys, kinds and arities in English and German', () => {
    expect([...shape(de)].sort()).toEqual([...shape(en)].sort());
  });

  it('register every area in both languages', () => {
    expect(Object.keys(de)).toEqual(Object.keys(en));
    expect(Object.keys(en)).toEqual([
      'common',
      'composer',
      'dashboard',
      'agentSettings',
      'appSettings',
      'devDrive',
      'demo',
    ]);
  });

  it('hold no empty text and no straight double quote', () => {
    for (const [language, tree] of Object.entries({ en, de }))
      for (const [at, text] of texts(tree)) {
        expect(text.trim(), `${language}.${at}`).not.toBe('');
        // Typographic quotes only: „…“ in German, “…” in English.
        expect(text, `${language}.${at}`).not.toContain('"');
      }
  });
});
