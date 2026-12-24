import { describe, expect, it } from 'vitest';
import { typesText } from './typing';

describe('typesText', () => {
  const press = (key: string, more: object = {}) =>
    typesText({
      key,
      ctrlKey: false,
      altKey: false,
      metaKey: false,
      isComposing: false,
      ...more,
    });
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
