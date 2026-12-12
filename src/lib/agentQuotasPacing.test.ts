import { afterEach, describe, expect, it, vi } from 'vitest';
import { AgentQuotas } from './agentQuotas.svelte';
import { atTime } from './format';
import { quotaView } from './quotaDisplay';
import type { AgentQuota } from './quotaTypes';

/* Paced provider reads and 429 backoff (#100, #183). */
const MINUTE = 60_000;
const account = (profile: string) =>
  ({ agent: 'claude', profile, env: 'local', identity: profile }) as const;
const codexAccount = (profile: string) =>
  ({ agent: 'codex', profile, env: 'local', identity: profile }) as const;
const standard = account('default');

const usage = (used: number, resetAt: string | null = null): AgentQuota => ({
  detail: null,
  windows: { week: { used, resetAt } },
});
const limited = (retryAfterSecs = 0): AgentQuota => ({
  windows: {},
  detail: 'Zu viele Abfragen. Bitte später erneut versuchen.',
  retryAfterSecs,
});

async function flush() {
  for (let i = 0; i < 5; i++) await Promise.resolve();
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('paced quota reads', () => {
  it('reads three Claude profiles concurrently, staggered 300 ms apart (#183)', async () => {
    vi.useFakeTimers();
    const starts: number[] = [];
    let inFlight = 0;
    let most = 0;
    const get = vi.fn(async () => {
      starts.push(Date.now());
      most = Math.max(most, ++inFlight);
      await new Promise((done) => setTimeout(done, 1_000));
      inFlight--;
      return usage(10);
    });
    const quotas = new AgentQuotas(get, () => 0.5);
    quotas.follow(['default', 'team', 'work'].map(account));
    await vi.advanceTimersByTimeAsync(500);
    // A manual refresh mid-way does not duplicate in-flight reads; the third still follows at +300 ms.
    quotas.refresh(true);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(3);
    expect(most).toBe(3);
    const gaps = starts.slice(1).map((at, i) => at - starts[i]!);
    expect(gaps).toEqual([300, 300]);
    // Forced again: all three run concurrently, still staggered 300 ms apart.
    starts.length = 0;
    most = 0;
    quotas.refresh(true);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(6);
    expect(most).toBe(3);
    expect(starts.slice(1).map((at, i) => at - starts[i]!)).toEqual([300, 300]);
  });

  it('reads HTTP provider profiles one at a time, 1.5 s plus jitter apart (#183)', async () => {
    vi.useFakeTimers();
    const starts: number[] = [];
    let inFlight = 0;
    let most = 0;
    const get = vi.fn(async () => {
      starts.push(Date.now());
      most = Math.max(most, ++inFlight);
      await new Promise((done) => setTimeout(done, 1_000));
      inFlight--;
      return usage(10);
    });
    const quotas = new AgentQuotas(get, () => 0.5);
    quotas.follow(['default', 'team', 'work'].map(codexAccount));
    await vi.advanceTimersByTimeAsync(500);
    // A manual refresh mid-way queues behind the read in flight.
    quotas.refresh(true);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(get).toHaveBeenCalledTimes(3);
    expect(most).toBe(1);
    const gaps = starts.slice(1).map((at, i) => at - starts[i]!);
    // 1 s read, then 1.5 s gap plus 0.25 s jitter.
    expect(gaps).toEqual([2_750, 2_750]);
    // Forced again: all three, still paced serially.
    starts.length = 0;
    quotas.refresh(true);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(get).toHaveBeenCalledTimes(6);
    expect(most).toBe(1);
    expect(starts[1]! - starts[0]!).toBeGreaterThanOrEqual(1_500);
  });

  it('holds queued reads while the panel is hidden', async () => {
    vi.useFakeTimers();
    const page = { hidden: false };
    vi.stubGlobal('document', page);
    const get = vi.fn().mockResolvedValue(usage(10));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard, account('team')]);
    await flush();
    page.hidden = true;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(get).toHaveBeenCalledTimes(1);
    page.hidden = false;
    quotas.refresh();
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('starts no queued read once the observer stopped', async () => {
    vi.useFakeTimers();
    vi.stubGlobal('window', new EventTarget());
    let finish!: (value: AgentQuota) => void;
    const get = vi
      .fn()
      .mockReturnValueOnce(new Promise<AgentQuota>((done) => (finish = done)))
      .mockResolvedValue(usage(10));
    const quotas = new AgentQuotas(get, () => 0);
    const stop = quotas.observe();
    quotas.follow([standard, account('team')]);
    expect(get).toHaveBeenCalledTimes(1);
    stop();
    finish(usage(20));
    await vi.advanceTimersByTimeAsync(60_000);
    expect(get).toHaveBeenCalledTimes(1);
  });

  it('backs a limited account off 5, then 10 minutes, past a manual refresh, until a good read', async () => {
    vi.useFakeTimers();
    const t0 = Date.now();
    const get = vi
      .fn()
      .mockResolvedValueOnce(limited())
      .mockResolvedValueOnce(limited())
      .mockResolvedValueOnce(usage(20))
      .mockResolvedValue(limited());
    const quotas = new AgentQuotas(get, () => 0);
    const at = async (ms: number, calls: number) => {
      vi.setSystemTime(ms);
      quotas.refresh(true);
      await flush();
      expect(get).toHaveBeenCalledTimes(calls);
    };
    quotas.follow([standard]);
    await flush();
    expect(get).toHaveBeenCalledTimes(1);
    // The regular 15-minute read comes after the 5-minute backoff: it is named.
    expect(quotas.read('claude')?.detail).toBe(
      `Zu viele Abfragen. Nächster Versuch ${atTime(t0 + 15 * MINUTE, t0)}.`,
    );
    await at(t0 + 5 * MINUTE - 1, 1);
    await at(t0 + 5 * MINUTE, 2);
    await at(t0 + 15 * MINUTE - 1, 2);
    await at(t0 + 15 * MINUTE, 3);
    expect(quotas.read('claude')).toEqual(usage(20));
    // The good read ended the streak: the next 429 waits 5 minutes again.
    await at(t0 + 16 * MINUTE, 4);
    await at(t0 + 21 * MINUTE - 1, 4);
    await at(t0 + 21 * MINUTE, 5);
  });

  it('waits a longer Retry-After instead of the backoff, also on the regular schedule', async () => {
    vi.useFakeTimers();
    const t0 = Date.now();
    const get = vi
      .fn()
      .mockResolvedValueOnce(limited(2 * 3_600))
      .mockResolvedValue(usage(5));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard], 1);
    await flush();
    vi.setSystemTime(t0 + 120 * MINUTE - 1);
    quotas.refresh();
    quotas.refresh(true);
    expect(get).toHaveBeenCalledTimes(1);
    vi.setSystemTime(t0 + 120 * MINUTE);
    quotas.refresh();
    await flush();
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.read('claude')).toEqual(usage(5));
  });

  it('names the day of a next attempt that is not today', async () => {
    vi.useFakeTimers({ now: new Date(2026, 5, 17, 12, 0) });
    const get = vi.fn().mockResolvedValue(limited(20 * 3_600));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard]);
    await flush();
    expect(quotas.read('claude')?.detail).toBe(
      'Zu viele Abfragen. Nächster Versuch am 18.06. um 08:00.',
    );
  });

  it('keeps the last figures through 429s until their own reset, not a quarter of an hour', async () => {
    vi.useFakeTimers();
    const t0 = Date.now();
    const reset = new Date(t0 + 2 * 60 * MINUTE).toISOString();
    const good: AgentQuota = {
      detail: null,
      windows: {
        week: { used: 40, resetAt: reset },
        sonnet: { used: 0, resetAt: null },
      },
    };
    const get = vi
      .fn()
      .mockResolvedValueOnce(good)
      .mockResolvedValue(limited());
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard], 5);
    await flush();
    vi.setSystemTime(t0 + 10 * MINUTE);
    quotas.refresh();
    await flush();
    expect(quotas.read('claude')?.windows).toEqual(good.windows);
    // Past the stale limit only the window without a reset goes.
    vi.setSystemTime(t0 + 20 * MINUTE);
    quotas.refresh();
    await flush();
    expect(get).toHaveBeenCalledTimes(3);
    expect(quotas.read('claude')?.windows).toEqual({ week: good.windows.week });
    expect(quotas.updatedAt('claude')).toBe(t0);
    const reading = {
      id: 'default',
      name: '',
      start: true,
      quota: quotas.read('claude'),
      updatedAt: quotas.updatedAt('claude'),
    };
    const view = quotaView([reading], ['week'], t0 + 20 * MINUTE);
    expect(view.week.used).toBe(40);
    expect(view.hint).toMatch(
      /Zu viele Abfragen\. Nächster Versuch (am .+ )?um/,
    );
    expect(
      quotaView([reading], ['week'], t0 + 2 * 60 * MINUTE).week.used,
    ).toBeNull();
  });

  it('drops a window without a reset at the stale limit, however long the backoff', async () => {
    vi.useFakeTimers();
    const t0 = Date.now();
    const reset = new Date(t0 + 24 * 60 * MINUTE).toISOString();
    const week = { used: 40, resetAt: reset };
    const get = vi
      .fn()
      .mockResolvedValueOnce({
        detail: null,
        windows: { week, sonnet: { used: 0, resetAt: null } },
      })
      .mockResolvedValue(limited(24 * 60 * 60));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard], 5);
    await flush();
    vi.setSystemTime(t0 + 10 * MINUTE);
    quotas.refresh();
    await flush();
    expect(get).toHaveBeenCalledTimes(2);
    expect(Object.keys(quotas.read('claude')!.windows)).toEqual([
      'week',
      'sonnet',
    ]);
    // A day of Retry-After: no read, yet the window without a reset goes.
    vi.setSystemTime(t0 + 16 * MINUTE);
    quotas.refresh();
    await flush();
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.read('claude')?.windows).toEqual({ week });
    expect(quotas.read('claude')?.detail).toMatch(/^Zu viele Abfragen\./);
    expect(quotas.updatedAt('claude')).toBe(t0);
  });

  it('shows a 429 without earlier figures as its detail only', async () => {
    const get = vi.fn().mockResolvedValue(limited());
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard]);
    await flush();
    expect(quotas.read('claude')?.windows).toEqual({});
    expect(quotas.read('claude')?.retryAfterSecs).toBe(0);
    expect(quotas.updatedAt('claude')).toBeUndefined();
  });
});
