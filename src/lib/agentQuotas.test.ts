import { afterEach, describe, expect, it, vi } from 'vitest';
import { demoSnapshot } from './demoData';
import { AgentQuotas } from './agentQuotas.svelte';
import { setLang } from './i18n';
import { quotaContexts } from './quotaContexts';
import { quotaView } from './quotaDisplay';
import type { AgentQuota } from './quotaTypes';

const standard = {
  agent: 'claude',
  profile: 'default',
  env: 'local',
  identity: 'one',
} as const;

const usage = (used: number, resetAt: string | null = null): AgentQuota => ({
  detail: null,
  windows: { week: { used, resetAt } },
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('agent quotas', () => {
  // Until #83 a failed read wiped the last reading; now it keeps the windows and
  // only their own reset removes the percentage.
  it('refreshes at a reported reset and removes the expired percentage when that read fails', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const value = usage(15, new Date(now + 60_000).toISOString());
    const get = vi
      .fn()
      .mockResolvedValueOnce(value)
      .mockRejectedValue(new Error());
    const quotas = new AgentQuotas(get);
    quotas.follow([standard]);
    await Promise.resolve();
    expect(quotas.read('claude')).toEqual(value);
    vi.setSystemTime(now + 59_999);
    quotas.refresh();
    expect(get).toHaveBeenCalledTimes(1);
    vi.setSystemTime(now + 60_000);
    quotas.refresh();
    await Promise.resolve();
    expect(get).toHaveBeenCalledTimes(2);
    const view = quotaView(
      [{ id: 'default', name: '', start: true, quota: quotas.read('claude') }],
      ['week'],
      quotas.now,
    );
    expect(view.week.used).toBeNull();
    expect(view.hint).toMatch(/Woche · Zeitfenster abgelaufen/);
  });

  it('keeps the last good reading through failed reads and retries on the normal schedule', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const good = usage(40, new Date(now + 86_400_000).toISOString());
    const failed: AgentQuota = {
      windows: {},
      detail: 'Der Anbieter ist nicht erreichbar.',
    };
    const get = vi
      .fn()
      .mockResolvedValueOnce(good)
      .mockResolvedValueOnce(failed)
      .mockRejectedValueOnce(new Error())
      .mockResolvedValueOnce(usage(55));
    const quotas = new AgentQuotas(get);
    quotas.follow([standard], 5);
    await Promise.resolve();
    vi.setSystemTime(now + 300_000);
    quotas.refresh();
    await Promise.resolve();
    expect(quotas.read('claude')).toEqual({
      windows: good.windows,
      detail: failed.detail,
    });
    vi.setSystemTime(now + 599_999);
    quotas.refresh();
    expect(get).toHaveBeenCalledTimes(2);
    vi.setSystemTime(now + 600_000);
    quotas.refresh();
    await Promise.resolve();
    expect(quotas.read('claude')?.windows).toEqual(good.windows);
    expect(quotas.read('claude')?.detail).toBe(
      'Kontingent konnte nicht geladen werden.',
    );
    vi.setSystemTime(now + 900_000);
    quotas.refresh();
    await Promise.resolve();
    expect(quotas.read('claude')).toEqual(usage(55));
  });

  it('drops the last good reading once reads have failed for a quarter of an hour', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const good = usage(40, new Date(now + 86_400_000).toISOString());
    const get = vi
      .fn()
      .mockResolvedValueOnce(good)
      .mockRejectedValue(new Error());
    const quotas = new AgentQuotas(get);
    quotas.follow([standard], 5);
    await Promise.resolve();
    // Counted from the first failed read (minute 5), not the good one (BUG-09).
    for (const minutes of [5, 10, 15]) {
      vi.setSystemTime(now + minutes * 60_000);
      quotas.refresh();
      await Promise.resolve();
      expect(quotas.read('claude')?.windows).toEqual(good.windows);
    }
    vi.setSystemTime(now + 20 * 60_000);
    quotas.refresh();
    await Promise.resolve();
    expect(quotas.read('claude')?.windows).toEqual({});
  });

  it('keeps the last reading after a failed read at the default interval (BUG-09)', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const get = vi
      .fn()
      .mockResolvedValueOnce(usage(40))
      .mockResolvedValue({ windows: {}, detail: 'Netzwerkfehler.' });
    const quotas = new AgentQuotas(get);
    quotas.follow([standard], 15);
    await Promise.resolve();
    vi.setSystemTime(now + 15 * 60_000);
    quotas.refresh();
    await Promise.resolve();
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.read('claude')).toEqual({
      windows: usage(40).windows,
      detail: 'Netzwerkfehler.',
    });
    expect(quotas.updatedAt('claude')).toBe(now);
    // The next failure, a quarter of an hour after the first, ends it.
    vi.setSystemTime(now + 30 * 60_000);
    quotas.refresh();
    await Promise.resolve();
    expect(get).toHaveBeenCalledTimes(3);
    expect(quotas.read('claude')).toEqual({
      windows: {},
      detail: 'Netzwerkfehler.',
    });
  });

  it('expires a failed manual refresh before a long polling interval elapses', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const get = vi
      .fn()
      .mockResolvedValueOnce(usage(25))
      .mockRejectedValue(new Error());
    const quotas = new AgentQuotas(get);
    vi.stubGlobal('window', new EventTarget());
    const stop = quotas.observe();
    quotas.follow([standard], 60);
    await Promise.resolve();
    await vi.advanceTimersByTimeAsync(3 * 60_000);
    quotas.refresh(true);
    await Promise.resolve();
    expect(quotas.read('claude')?.windows).toEqual(usage(25).windows);
    // Kept a quarter of an hour from the failed read at minute 3 (BUG-09).
    await vi.advanceTimersByTimeAsync(15 * 60_000 - 1);
    expect(quotas.read('claude')?.windows).toEqual(usage(25).windows);
    await vi.advanceTimersByTimeAsync(1);
    expect(quotas.read('claude')?.windows).toEqual({});
    expect(quotas.updatedAt('claude')).toBe(now);
    expect(get).toHaveBeenCalledTimes(2);
    stop();
  });

  it('reschedules cached readings from the last attempt when the saved interval changes', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const get = vi.fn().mockResolvedValue(usage(40));
    const quotas = new AgentQuotas(get);
    quotas.follow([standard], 5);
    await Promise.resolve();
    expect(quotas.updatedAt('claude')).toBe(now);

    vi.setSystemTime(now + 5 * 60_000);
    quotas.follow([standard], 15);
    expect(get).toHaveBeenCalledTimes(1);
    get.mockRejectedValueOnce(new Error());
    quotas.follow([standard], 2);
    await Promise.resolve();
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.updatedAt('claude')).toBe(now);

    vi.setSystemTime(now + 7 * 60_000);
    quotas.refresh();
    await Promise.resolve();
    expect(quotas.updatedAt('claude')).toBe(Date.now());
    quotas.follow([]);
    expect(quotas.updatedAt('claude')).toBeUndefined();
  });

  it('shows a first read that fails as unavailable', async () => {
    const get = vi.fn().mockRejectedValue(new Error());
    const quotas = new AgentQuotas(get);
    quotas.follow([standard]);
    await Promise.resolve();
    await Promise.resolve();
    expect(quotas.read('claude')).toEqual({
      windows: {},
      detail: 'Kontingent konnte nicht geladen werden.',
    });
  });

  it('asks nothing for an agent whose read is off and forgets its cached reading', async () => {
    const data = demoSnapshot();
    data.settings.quotaReads = { claude: true, opencode: false, codex: false };
    expect(
      quotaContexts(data, 'claude', 'default', 'local').map((c) => c.agent),
    ).toEqual(['claude']);
    delete data.settings.quotaReads;
    expect(
      quotaContexts(data, 'claude', 'default', 'local').map((c) => c.agent),
    ).toEqual(['opencode']);

    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(15));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard]);
    await Promise.resolve();
    expect(quotas.read('claude')).toEqual(usage(15));
    quotas.follow([]);
    expect(quotas.read('claude')).toBeUndefined();
    quotas.follow([standard]);
    expect(quotas.read('claude')).toBeUndefined();
    // Reads afresh, a CLI stagger after the last read (#183).
    await vi.advanceTimersByTimeAsync(300);
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('waits half a minute before the next read when the reported reset is moments away', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const get = vi
      .fn()
      .mockImplementation(async () =>
        usage(99, new Date(Date.now() + 1_000).toISOString()),
      );
    const quotas = new AgentQuotas(get);
    quotas.follow([standard]);
    await Promise.resolve();
    vi.setSystemTime(now + 29_999);
    quotas.refresh();
    expect(get).toHaveBeenCalledTimes(1);
    vi.setSystemTime(now + 30_000);
    quotas.refresh();
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('updates the display at a reset that falls inside the minimum interval without reading', async () => {
    vi.useFakeTimers();
    const now = Date.now();
    const get = vi
      .fn()
      .mockResolvedValue(usage(100, new Date(now + 10_000).toISOString()));
    const quotas = new AgentQuotas(get);
    vi.stubGlobal('window', new EventTarget());
    const stop = quotas.observe();
    quotas.follow([standard]);
    await Promise.resolve();
    await Promise.resolve();
    vi.advanceTimersByTime(10_000);
    expect(quotas.now).toBe(now + 10_000);
    expect(get).toHaveBeenCalledTimes(1);
    stop();
  });

  it('discards the previous account display while a replacement sign-in or environment is loading', async () => {
    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(15));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard]);
    await Promise.resolve();
    quotas.follow([{ ...standard, identity: 'new sign-in' }]);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(300);
    quotas.follow([{ ...standard, env: 'docker' }]);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(300);
    expect(get).toHaveBeenCalledTimes(3);
  });
});

describe('agent quotas in English', () => {
  it('says a failed read is unavailable in English', async () => {
    setLang('en');
    const get = vi.fn().mockRejectedValue(new Error());
    const quotas = new AgentQuotas(get);
    quotas.follow([standard]);
    await Promise.resolve();
    await Promise.resolve();
    expect(quotas.read('claude')?.detail).toBe('Quota could not be loaded.');
  });
});
