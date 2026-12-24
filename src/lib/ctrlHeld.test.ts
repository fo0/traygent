import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CTRL_HELD_AFTER, watchCtrl } from './ctrlHeld';

/** The watcher on a window and page of its own, with the state it reported. */
function watch() {
  const view = new EventTarget();
  const page = new EventTarget();
  let held = false;
  const stop = watchCtrl((value) => (held = value), view, page);
  const send = (target: EventTarget, type: string, extra: object = {}) =>
    target.dispatchEvent(Object.assign(new Event(type), extra));
  return {
    held: () => held,
    down: (key: string, extra: object = {}) =>
      send(view, 'keydown', { key, ...extra }),
    up: (key: string) => send(view, 'keyup', { key }),
    onWindow: (type: string) => send(view, type),
    onPage: (type: string) => send(page, type),
    stop,
  };
}
type Watch = ReturnType<typeof watch>;

describe('watchCtrl', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it('reports Ctrl once it was down alone for the delay, repeats included', () => {
    const keys = watch();
    keys.down('Control');
    vi.advanceTimersByTime(CTRL_HELD_AFTER - 1);
    keys.down('Control', { repeat: true });
    expect(keys.held()).toBe(false);
    vi.advanceTimersByTime(1);
    expect(keys.held()).toBe(true);
    keys.down('Control', { repeat: true });
    expect(keys.held()).toBe(true);
  });

  it.each<[string, (keys: Watch) => void]>([
    ['its release', (keys) => keys.up('Control')],
    ['another key', (keys) => keys.down('2')],
    ['AltGr, which follows its Ctrl', (keys) => keys.down('AltGraph')],
    ['a press', (keys) => keys.onWindow('pointerdown')],
    ['the window losing the focus', (keys) => keys.onWindow('blur')],
    ['a hidden page', (keys) => keys.onPage('visibilitychange')],
  ])('%s ends it, before the delay and after', (_name, end) => {
    const keys = watch();
    keys.down('Control');
    end(keys);
    vi.advanceTimersByTime(CTRL_HELD_AFTER * 2);
    expect(keys.held()).toBe(false);
    keys.down('Control');
    vi.advanceTimersByTime(CTRL_HELD_AFTER);
    expect(keys.held()).toBe(true);
    end(keys);
    expect(keys.held()).toBe(false);
    // Ctrl still down repeats itself: only a new press starts it again.
    keys.down('Control', { repeat: true });
    vi.advanceTimersByTime(CTRL_HELD_AFTER);
    expect(keys.held()).toBe(false);
  });

  it('never starts beside another modifier, nor once stopped', () => {
    const keys = watch();
    for (const modifier of ['altKey', 'shiftKey', 'metaKey'])
      keys.down('Control', { [modifier]: true });
    vi.advanceTimersByTime(CTRL_HELD_AFTER);
    expect(keys.held()).toBe(false);
    keys.down('Control');
    keys.stop();
    vi.advanceTimersByTime(CTRL_HELD_AFTER);
    expect(keys.held()).toBe(false);
  });
});
