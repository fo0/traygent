import { describe, expect, it } from 'vitest';
import { Typeahead, typeaheadIndex, typesText } from './typing';

/** A key press as the handlers see it. */
const keyPress = (key: string, more: object = {}) => ({
  key,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  isComposing: false,
  ...more,
});

describe('typesText', () => {
  const press = (key: string, more: object = {}) =>
    typesText(keyPress(key, more));
  it('takes every printable character, AltGr included', () => {
    for (const key of ['t', 'T', 'ä', '7', '/', '~', '-'])
      expect(press(key), key).toBe(true);
    expect(press('\\', { ctrlKey: true, altKey: true })).toBe(true);
  });
  it('leaves Space, named keys, shortcuts and a composition alone', () => {
    for (const key of [' ', 'Enter', 'ArrowDown', 'Dead', 'Process', 'F5'])
      expect(press(key), key).toBe(false);
    for (const modifier of ['ctrlKey', 'altKey', 'metaKey'])
      expect(press('l', { [modifier]: true }), modifier).toBe(false);
    expect(press('t', { isComposing: true })).toBe(false);
  });
});

describe('Typeahead', () => {
  let now = 0;
  const search = () => {
    const typeahead = new Typeahead(() => now);
    return (key: string, more: object = {}) =>
      typeahead.add(keyPress(key, more));
  };
  it('adds letters typed in a row and starts anew after a pause', () => {
    const add = search();
    expect(add('O')).toBe('O');
    now += 699;
    expect(add('r')).toBe('Or');
    now += 699;
    expect(add('d')).toBe('Ord');
    now += 700;
    expect(add('p')).toBe('p');
  });
  it('takes a Space only in the middle of a search', () => {
    const add = search();
    expect(add(' ')).toBeNull();
    expect(add('m')).toBe('m');
    expect(add(' ')).toBe('m ');
    now += 700;
    expect(add(' ')).toBeNull();
  });
  it('leaves named keys, modifiers and a composition alone', () => {
    const add = search();
    for (const key of ['Enter', 'ArrowDown', 'Shift', 'Dead', 'Process'])
      expect(add(key), key).toBeNull();
    for (const more of ['ctrlKey', 'altKey', 'metaKey', 'isComposing'])
      expect(add('t', { [more]: true }), more).toBeNull();
    // None of them became part of the search.
    expect(add('t')).toBe('t');
  });
});

describe('typeaheadIndex', () => {
  const names = ['traygent', 'repo-watch', 'Terraform-Module', 'Notizen'];
  it('one letter moves to the next entry starting with it and wraps', () => {
    expect(typeaheadIndex(names, 0, 't')).toBe(2);
    expect(typeaheadIndex(names, 2, 't')).toBe(0);
    expect(typeaheadIndex(names, 0, 'N')).toBe(3);
    // The same letter again steps on instead of searching for „tt“.
    expect(typeaheadIndex(names, 2, 'tt')).toBe(0);
  });
  it('starts at the first entry when none is current', () => {
    expect(typeaheadIndex(names, -1, 't')).toBe(0);
    expect(typeaheadIndex(names, -1, 'tr')).toBe(0);
  });
  it('a longer prefix keeps an entry that still matches', () => {
    expect(typeaheadIndex(names, 2, 'te')).toBe(2);
    expect(typeaheadIndex(names, 0, 'te')).toBe(2);
    expect(typeaheadIndex(names, 0, 'tr')).toBe(0);
  });
  it('finds nothing for an unknown prefix or an empty list', () => {
    expect(typeaheadIndex(names, 0, 'x')).toBeNull();
    expect(typeaheadIndex(names, 0, '')).toBeNull();
    expect(typeaheadIndex([], -1, 't')).toBeNull();
  });
});
