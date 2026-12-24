import { afterEach, describe, expect, it, vi } from 'vitest';
import { AgentQuotas } from './agentQuotas.svelte';
import { demoSnapshot } from './demoData';
import { quotaContexts, tallestMeter, tileProfiles } from './quotaContexts';
import type { AgentQuota } from './quotaTypes';

/* Several profiles of the selected agent in the quota tile (#94). */
const standard = {
  agent: 'claude',
  profile: 'default',
  env: 'local',
  identity: 'one',
} as const;
const team = { ...standard, profile: 'team', identity: 'two' };

const usage = (used: number): AgentQuota => ({
  detail: null,
  windows: { week: { used, resetAt: null } },
});

function pending() {
  let resolve!: (value: AgentQuota) => void;
  const promise = new Promise<AgentQuota>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

afterEach(() => {
  vi.useRealTimers();
});

describe('the tallest meter', () => {
  it('counts lines and bars of the shown agents whose read is on', () => {
    const data = demoSnapshot();
    const { settings } = data;
    settings.quotaReads = { claude: true, opencode: true, codex: false };
    settings.quotaBars = { claude: ['week'], opencode: ['session', 'week'] };
    expect(tallestMeter(data, ['claude', 'codex'])).toEqual({
      lines: 1,
      bars: 1,
    });
    expect(tallestMeter(data, ['claude', 'opencode', 'codex'])).toEqual({
      lines: 1,
      bars: 2,
    });
    // A second profile is a line of its own, with the same bars.
    settings.quotaProfiles = { claude: ['team'] };
    expect(tallestMeter(data, ['opencode', 'claude'])).toEqual({
      lines: 2,
      bars: 2,
    });
    expect(tallestMeter(data, ['codex'])).toBeUndefined();
  });
});

describe('tile profiles', () => {
  it('names profiles only when the agent has more than „Standard“', () => {
    const data = demoSnapshot();
    data.settings.quotaProfiles = { claude: ['team'] };
    expect(tileProfiles(data, 'claude', 'default')).toEqual([
      { id: 'default', name: 'Standard', start: true },
      { id: 'team', name: 'Team', start: false },
    ]);
    // The start profile is always shown; „Standard“ only when chosen.
    expect(tileProfiles(data, 'claude', 'team')).toEqual([
      { id: 'team', name: 'Team', start: true },
    ]);
    expect(tileProfiles(data, 'claude')).toEqual([
      { id: 'default', name: 'Standard', start: true },
    ]);
    expect(tileProfiles(data, 'codex', 'default')).toEqual([
      { id: 'default', name: '', start: true },
    ]);
    data.settings.profiles.claude = [];
    expect(tileProfiles(data, 'claude', 'default')).toEqual([
      { id: 'default', name: '', start: true },
    ]);
  });

  it('reads every shown profile of the selected agent and the default of the others', () => {
    const data = demoSnapshot();
    data.settings.quotaReads = { claude: true, opencode: true, codex: false };
    data.settings.quotaProfiles = { claude: ['default', 'team'] };
    const contexts = quotaContexts(data, 'claude', 'team', 'local');
    expect(contexts.map((c) => [c.agent, c.profile, c.lead])).toEqual([
      ['claude', 'default', false],
      ['claude', 'team', true],
      ['opencode', 'default', true],
    ]);
    // Another agent selected: Claude reads its saved default alone.
    expect(
      quotaContexts(data, 'opencode', 'default', 'local').map((c) => [
        c.agent,
        c.profile,
      ]),
    ).toEqual([
      ['claude', 'default'],
      ['opencode', 'default'],
    ]);
  });
});

describe('agent quotas per profile', () => {
  it('switches to the requested profile immediately and ignores late results for the other one', async () => {
    vi.useFakeTimers();
    const first = pending();
    const second = pending();
    const get = vi
      .fn()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard]);
    quotas.follow([team]);
    quotas.refresh(true);
    // Claude reads stagger 300 ms apart (#183): the team read waits for the stagger.
    expect(get.mock.calls).toEqual([['claude', 'default', 'local']]);
    first.resolve(usage(15));
    await first.promise;
    expect(quotas.read('claude')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(300);
    expect(get.mock.calls).toEqual([
      ['claude', 'default', 'local'],
      ['claude', 'team', 'local'],
    ]);
    second.resolve(usage(73));
    await second.promise;
    expect(quotas.read('claude')).toEqual(usage(73));
    quotas.follow([standard]);
    expect(quotas.read('claude')).toEqual(usage(15));
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('isolates late reads when Claude Standard changes config home after adding a profile', async () => {
    vi.useFakeTimers();
    const data = demoSnapshot();
    const contexts = () =>
      quotaContexts(data, 'claude', 'default', 'local').filter(
        (c) => c.agent === 'claude',
      );
    const first = pending();
    const get = vi
      .fn()
      .mockReturnValueOnce(first.promise)
      .mockResolvedValueOnce(usage(51));
    const quotas = new AgentQuotas(get, () => 0);
    data.settings.profiles.claude = [];
    quotas.follow(contexts());
    data.settings.profiles.claude = [{ id: 'team', label: 'Team' }];
    quotas.follow(contexts());
    await Promise.resolve();
    first.resolve(usage(32));
    await first.promise;
    await vi.advanceTimersByTimeAsync(300);
    expect(quotas.read('claude')).toEqual(usage(51));
  });

  it('keeps one entry per shown profile and answers read(agent) for the lead', async () => {
    const get = vi
      .fn()
      .mockImplementation(async (_agent: string, profile: string) =>
        usage(profile === 'team' ? 80 : 30),
      );
    vi.useFakeTimers();
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard, { ...team, lead: true }]);
    await Promise.resolve();
    // Claude reads stagger 300 ms apart (#183).
    expect(get).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(300);
    expect(get.mock.calls).toEqual([
      ['claude', 'default', 'local'],
      ['claude', 'team', 'local'],
    ]);
    expect(quotas.read('claude', 'default')).toEqual(usage(30));
    expect(quotas.read('claude', 'team')).toEqual(usage(80));
    expect(quotas.read('claude')).toEqual(usage(80));
    expect(quotas.updatedAt('claude', 'team')).toBeTypeOf('number');
    // Without a flag, the agent's first context leads.
    quotas.follow([standard, team]);
    expect(quotas.read('claude')).toEqual(usage(30));
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('lets a late reply update only its own profile, and only while shown', async () => {
    vi.useFakeTimers();
    const first = pending();
    const second = pending();
    const get = vi
      .fn()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard, team]);
    first.resolve(usage(12));
    await first.promise;
    await vi.advanceTimersByTimeAsync(300);
    expect(get).toHaveBeenCalledTimes(2);
    quotas.follow([standard]);
    second.resolve(usage(55));
    await second.promise;
    expect(quotas.read('claude', 'team')).toBeUndefined();
    expect(quotas.read('claude', 'default')).toEqual(usage(12));
  });

  it('reads a hidden profile neither while hidden nor when shown again soon', async () => {
    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(40));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard, team]);
    await vi.advanceTimersByTimeAsync(300);
    expect(get).toHaveBeenCalledTimes(2);
    quotas.follow([standard]);
    quotas.refresh();
    expect(quotas.read('claude', 'team')).toBeUndefined();
    // Back within the minimum interval (ADR-0014): the kept reading, no request.
    quotas.follow([standard, team]);
    expect(quotas.read('claude', 'team')).toEqual(usage(40));
    expect(get).toHaveBeenCalledTimes(2);
  });

  it('forgets every profile of an agent whose read is switched off', async () => {
    vi.useFakeTimers();
    const get = vi.fn().mockResolvedValue(usage(15));
    const quotas = new AgentQuotas(get, () => 0);
    quotas.follow([standard, team]);
    await vi.advanceTimersByTimeAsync(300);
    expect(quotas.read('claude', 'team')).toEqual(usage(15));
    quotas.follow([]);
    quotas.follow([standard, team]);
    expect(quotas.read('claude', 'default')).toBeUndefined();
    expect(quotas.read('claude', 'team')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(600);
    expect(get).toHaveBeenCalledTimes(4);
  });
});
