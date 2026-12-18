import { beforeEach, describe, expect, it, vi } from 'vitest';

const call = vi.fn();
vi.mock('./ipc', () => ({ call: (...args: unknown[]) => call(...args) }));
const { dismissPanel } = await import('./dismiss');

beforeEach(() => call.mockReset());

describe('dismissPanel', () => {
  it('hides the native panel through the shell command', () => {
    call.mockResolvedValue(undefined);
    expect(dismissPanel(true)).toBe(true);
    expect(call).toHaveBeenCalledExactlyOnceWith('hide_panel');
  });

  it('leaves the key alone in the browser demo', () => {
    expect(dismissPanel(false)).toBe(false);
    expect(call).not.toHaveBeenCalled();
  });

  it('swallows a failed hide: the shell has logged it', async () => {
    const hide = vi.fn(() => Promise.reject(new Error('no window')));
    expect(dismissPanel(true, hide)).toBe(true);
    await Promise.resolve();
    expect(hide).toHaveBeenCalledOnce();
  });
});
