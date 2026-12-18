import { describe, expect, it } from 'vitest';
import { Presses, menuIndex, openingFocus } from './menu';

/** One step: key, focused item (-1 for none), item count, expected index. */
type Move = [key: string, current: number, count: number, next: number | null];

describe('menuIndex', () => {
  it.each<[string, Move[]]>([
    [
      'moves down and up one item and wraps at both ends',
      [
        ['ArrowDown', 0, 4, 1],
        ['ArrowDown', 3, 4, 0],
        ['ArrowUp', 2, 4, 1],
        ['ArrowUp', 0, 4, 3],
      ],
    ],
    [
      'enters the list from either end while no item has focus',
      [
        ['ArrowDown', -1, 4, 0],
        ['ArrowUp', -1, 4, 3],
      ],
    ],
    [
      'jumps to the first and last item with Home/End and PageUp/PageDown',
      [
        ['Home', 2, 4, 0],
        ['PageUp', 2, 4, 0],
        ['End', 1, 4, 3],
        ['PageDown', 1, 4, 3],
      ],
    ],
    [
      'leaves other keys and empty menus alone',
      [
        ['Enter', 1, 4, null],
        ['a', 1, 4, null],
        ['ArrowLeft', 1, 4, null],
        ['ArrowDown', -1, 0, null],
      ],
    ],
  ])('%s', (_name, moves) => {
    for (const [key, current, count, next] of moves)
      expect(menuIndex(key, current, count), `${key} at ${current}`).toBe(next);
  });
});

describe('openingFocus', () => {
  it('opens on the first item with ArrowDown and on the last with ArrowUp', () => {
    expect(openingFocus('ArrowDown')).toBe('first');
    expect(openingFocus('ArrowUp')).toBe('last');
  });
  it('leaves Enter and Space to the button click', () => {
    expect(openingFocus('Enter')).toBeNull();
    expect(openingFocus(' ')).toBeNull();
  });
});

describe('Presses', () => {
  const click = { detail: 1 };
  it('the click of a press that closed a popup does nothing else', () => {
    const presses = new Presses();
    presses.press(10);
    presses.close(10);
    expect(presses.closedBy(click)).toBe(true);
  });
  it('the next press acts again', () => {
    const presses = new Presses();
    presses.close(10);
    presses.press(20);
    expect(presses.closedBy(click)).toBe(false);
  });
  it('a popup closed after the tracker saw the press still counts', () => {
    const presses = new Presses();
    presses.close(10);
    // The document's own listener runs for the same press afterwards.
    presses.press(10);
    expect(presses.closedBy(click)).toBe(true);
  });
  it('without a time, the press under way closed the popup (a blur)', () => {
    const presses = new Presses();
    presses.press(30);
    presses.close();
    expect(presses.closedBy(click)).toBe(true);
  });
  it('a click from the keyboard (detail 0) is never refused', () => {
    const presses = new Presses();
    presses.close(10);
    expect(presses.closedBy({ detail: 0 })).toBe(false);
  });
  it('a press that closed nothing acts', () => {
    const presses = new Presses();
    presses.press(10);
    expect(presses.closedBy(click)).toBe(false);
  });
});
