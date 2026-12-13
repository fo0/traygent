import { afterEach, describe, expect, it, vi } from 'vitest';
import { AgentQuotas } from './agentQuotas.svelte';
import { MINUTE } from './clock';
import type { QuotaContext } from './quotaContexts';
import type { AgentQuota } from './quotaTypes';
import type { AgentId, EnvId } from './types';

// The cache across environment and agent switches: one entry per account
// source (`quotaSource.ts`), kept while it is not shown, so a quick switch
// reads nothing and a later one shows the last figures while one read runs.
const context = (
  env: EnvId,
  agent: AgentId = 'claude',
  profile = 'default',
  identity = 'one',
): QuotaContext => ({ agent, env, profile, identity });

const usage = (used: number): AgentQuota => ({
  detail: null,
  windows: { week: { used, resetAt: null } },
});
const refused: AgentQuota = {
  windows: {},
  detail: 'Für WSL ist keine Kontingentabfrage verfügbar.',
};
/** Lets the reads that are in flight settle. */
const settle = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('the quota cache across switches', () => {
  it('reads once per source on local → docker → cloud → local', async () => {
    vi.useFakeTimers();
    const get = vi.fn(async (_agent: AgentId, _profile: string, env: EnvId) =>
      usage(env === 'docker' ? 70 : 30),
    );
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    await settle();
    expect(quotas.read('claude')).toEqual(usage(30));
    quotas.follow([context('docker')]);
    // Docker is its own source: nothing of Lokal's shows while it loads.
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(quotas.read('claude')).toEqual(usage(70));
    // Cloud is Lokal's account: its figures at once, no read.
    quotas.follow([context('cloud')]);
    expect(quotas.read('claude')).toEqual(usage(30));
    quotas.follow([context('local')]);
    expect(quotas.read('claude')).toEqual(usage(30));
    quotas.follow([context('docker')]);
    expect(quotas.read('claude')).toEqual(usage(70));
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get.mock.calls.map((call) => call[2])).toEqual(['local', 'docker']);
  });

  it('asks for the source environment, also when Cloud is shown first', async () => {
    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(30));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('cloud', 'claude', 'team')]);
    await settle();
    expect(get).toHaveBeenCalledExactlyOnceWith('claude', 'team', 'local');
    quotas.follow([context('local', 'claude', 'team')]);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(1);
  });

  it('starts one read when two environments of one source follow at once', async () => {
    vi.useFakeTimers();
    let done: (quota: AgentQuota) => void = () => {};
    const get = vi.fn(
      () => new Promise<AgentQuota>((resolve) => (done = resolve)),
    );
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    quotas.follow([context('cloud')]);
    quotas.refresh();
    quotas.follow([context('local')]);
    expect(get).toHaveBeenCalledTimes(1);
    done(usage(30));
    await settle();
    expect(quotas.read('claude')).toEqual(usage(30));
    quotas.follow([context('cloud')]);
    expect(quotas.read('claude')).toEqual(usage(30));
    expect(get).toHaveBeenCalledTimes(1);
  });

  it('reads nothing on an agent switch away and back', async () => {
    vi.useFakeTimers();
    const get = vi.fn(async (agent: AgentId, profile: string) =>
      usage(agent === 'claude' ? (profile === 'team' ? 55 : 30) : 80),
    );
    const quotas = new AgentQuotas(get, () => 0);
    // Claude Code selected: both its profiles; Codex its default.
    const claude = [
      { ...context('local'), lead: true },
      context('local', 'claude', 'team'),
      context('local', 'codex'),
    ];
    const codex = [context('local'), context('local', 'codex')];
    quotas.follow(claude);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(3);
    quotas.follow(codex);
    // The minute clock ticks while the other agent is selected.
    vi.setSystemTime(Date.now() + 5 * MINUTE);
    quotas.refresh();
    quotas.follow(claude);
    expect(quotas.read('claude', 'team')).toEqual(usage(55));
    expect(quotas.read('claude')).toEqual(usage(30));
    expect(quotas.read('codex')).toEqual(usage(80));
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(3);
  });

  it('shows the cached figures while the one refresh after the interval runs', async () => {
    vi.useFakeTimers();
    const start = Date.now();
    let done: (quota: AgentQuota) => void = () => {};
    let local = 0;
    const get = vi.fn((_agent: AgentId, _profile: string, env: EnvId) => {
      if (env === 'docker') return Promise.resolve(usage(70));
      if (local++ === 0) return Promise.resolve(usage(30));
      return new Promise<AgentQuota>((resolve) => (done = resolve));
    });
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')], 15);
    await settle();
    quotas.follow([context('docker')], 15);
    await vi.advanceTimersByTimeAsync(2_000);
    // Past Lokal's interval; Docker, shown meanwhile, refreshed on its own.
    vi.setSystemTime(start + 20 * MINUTE);
    quotas.refresh();
    await vi.advanceTimersByTimeAsync(2_000);
    const before = get.mock.calls.length;
    quotas.follow([context('cloud')], 15);
    expect(quotas.read('claude')).toEqual(usage(30));
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(before + 1);
    expect(get.mock.lastCall).toEqual(['claude', 'default', 'local']);
    // The figures stay, and it stays one read, however often the switch repeats.
    quotas.follow([context('local')], 15);
    quotas.refresh();
    quotas.follow([context('cloud')], 15);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(quotas.read('claude')).toEqual(usage(30));
    expect(get).toHaveBeenCalledTimes(before + 1);
    done(usage(45));
    await settle();
    expect(quotas.read('claude')).toEqual(usage(45));
  });

  it('keeps figures of a missed read no longer than a failed read would', async () => {
    vi.useFakeTimers();
    const start = Date.now();
    const failed = {
      windows: {},
      detail: 'Der Anbieter ist nicht erreichbar.',
    };
    const get = vi
      .fn()
      .mockResolvedValueOnce(usage(30))
      .mockResolvedValueOnce(usage(70))
      .mockResolvedValue(failed);
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')], 15);
    await settle();
    quotas.follow([context('docker')], 15);
    await vi.advanceTimersByTimeAsync(2_000);
    // Back 10 minutes after Lokal's read fell due: the refresh fails.
    vi.setSystemTime(start + 25 * MINUTE);
    quotas.follow([context('local')], 15);
    expect(quotas.read('claude')).toEqual(usage(30));
    await settle();
    expect(quotas.read('claude')).toEqual({
      ...usage(30),
      detail: failed.detail,
    });
    // A quarter of an hour after the missed read, not after the failed one.
    vi.setSystemTime(start + 30 * MINUTE);
    quotas.refresh();
    expect(quotas.read('claude')?.windows).toEqual({});
  });

  it('forgets an unselected entry once its figures would be stale', async () => {
    vi.useFakeTimers();
    const start = Date.now();
    const get = vi.fn().mockResolvedValue(usage(30));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')], 15);
    await settle();
    quotas.follow([context('docker')], 15);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(2);
    // Interval plus stale limit later Lokal's entry is gone: no old figures.
    vi.setSystemTime(start + 31 * MINUTE);
    quotas.refresh();
    await vi.advanceTimersByTimeAsync(2_000);
    const before = get.mock.calls.length;
    quotas.follow([context('local')], 15);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(before + 1);
  });

  it('still forces a read on a manual refresh', async () => {
    vi.useFakeTimers();
    const get = vi
      .fn()
      .mockResolvedValueOnce(usage(30))
      .mockResolvedValue(usage(31));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    await settle();
    quotas.follow([context('cloud')]);
    vi.setSystemTime(Date.now() + MINUTE);
    quotas.refresh(true);
    // The last figures stay while the forced read runs.
    expect(quotas.read('claude')).toEqual(usage(30));
    await settle();
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.read('claude')).toEqual(usage(31));
  });

  it('reads afresh for another sign-in and shows none of the old figures', async () => {
    vi.useFakeTimers();
    const get = vi
      .fn()
      .mockResolvedValueOnce(usage(30))
      .mockResolvedValue(usage(5));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    await settle();
    quotas.follow([context('cloud', 'claude', 'default', 'two')]);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(2);
    expect(quotas.read('claude')).toEqual(usage(5));
  });

  it('shows an environment’s own reason, never another environment’s figures', async () => {
    vi.useFakeTimers();
    const get = vi.fn(async (_agent: AgentId, _profile: string, env: EnvId) =>
      env === 'wsl' ? refused : usage(30),
    );
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    await settle();
    quotas.follow([context('wsl')]);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(quotas.read('claude')).toEqual(refused);
    quotas.follow([context('local')]);
    expect(quotas.read('claude')).toEqual(usage(30));
    quotas.follow([context('wsl')]);
    expect(quotas.read('claude')).toEqual(refused);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('keeps nothing for an agent whose read is switched off', async () => {
    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(30));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([context('local')]);
    await settle();
    quotas.follow([]);
    quotas.follow([context('cloud')]);
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(get).toHaveBeenCalledTimes(2);
  });
});
