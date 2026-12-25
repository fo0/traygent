import { describe, expect, it, vi } from 'vitest';
import { demoSnapshot } from './demoData';
import { REDETECT_AFTER, Redetection, redetectOnShow } from './redetect';
import type { AgentStatus, EnvStatus, ProbeState, Snapshot } from './types';

const NOW = Date.parse('2026-12-25T09:00:00Z');
const ago = (ms: number) => new Date(NOW - ms).toISOString();

/** Everything ready, detected long enough ago; no Docker row in the list. */
function snapshot(value: Partial<Snapshot> = {}): Snapshot {
  const base = demoSnapshot(NOW);
  const ready = <T extends AgentStatus | EnvStatus>(status: T): T => ({
    ...status,
    state: 'ready',
  });
  return {
    ...base,
    demo: false,
    checkedAt: ago(REDETECT_AFTER),
    agents: base.agents.map(ready),
    environments: base.environments.map(ready),
    recents: base.recents.filter((recent) => recent.env !== 'docker'),
    ...value,
  };
}
const docker = (state: ProbeState): Partial<Snapshot> => ({
  environments: [{ env: 'docker', state }],
});

function redetection(value: Snapshot | null, refreshing = false) {
  let current = value;
  const accept = vi.fn((next: Snapshot) => void (current = next));
  const detect = vi.fn(async () => snapshot({ detecting: true }));
  const self = new Redetection({
    detect,
    accept,
    current: () => current,
    refreshing: () => refreshing,
  });
  return { self, detect, accept, show: (next: Snapshot) => (current = next) };
}
/** Whether showing the panel over `value` starts a detection. */
async function detects(value: Snapshot | null, refreshing = false) {
  const { self, detect } = redetection(value, refreshing);
  await self.check(NOW);
  return detect.mock.calls.length > 0;
}

describe('Redetection', () => {
  it('detects while Docker is installed but down, not when it is ready or missing', async () => {
    expect(await detects(snapshot(docker('stopped')))).toBe(true);
    expect(await detects(snapshot(docker('unavailable')))).toBe(true);
    for (const state of ['ready', 'missing', 'unknown'] as const)
      expect(await detects(snapshot(docker(state))), state).toBe(false);
  });

  it('ignores a hidden Docker unless a row starts there', async () => {
    const base = snapshot(docker('stopped'));
    const hidden = {
      ...base,
      settings: { ...base.settings, environments: ['local' as const] },
    };
    expect(await detects(hidden)).toBe(false);
    const row = { ...base.recents[0]!, env: 'docker' as const };
    expect(await detects({ ...hidden, recents: [row] })).toBe(true);
  });

  it('waits after a finished detection; a clock set back counts as due', async () => {
    const down = docker('stopped');
    const recent = snapshot({ ...down, checkedAt: ago(REDETECT_AFTER - 1) });
    expect(await detects(recent)).toBe(false);
    expect(await detects(snapshot({ ...down, checkedAt: ago(-60_000) }))).toBe(
      true,
    );
  });

  it('stays out of a running detection, refresh or agent update and an unfinished start', async () => {
    const down = docker('stopped');
    expect(await detects(null)).toBe(false);
    expect(await detects(snapshot(down), true)).toBe(false);
    expect(await detects(snapshot({ ...down, detecting: true }))).toBe(false);
    expect(
      await detects(snapshot({ ...down, agentUpdatesRunning: true })),
    ).toBe(false);
    const first = snapshot(down);
    delete first.checkedAt;
    expect(await detects(first)).toBe(false);
  });

  it('detects for an agent whose install was opened until it is ready', async () => {
    const without = snapshot();
    const missing = {
      ...without,
      agents: without.agents.map((status) =>
        status.agent === 'codex' && status.env === 'local'
          ? { ...status, state: 'missing' as const }
          : status,
      ),
    };
    expect(await detects(missing)).toBe(false);
    const { self, detect, show } = redetection(missing);
    self.awaitInstall('codex');
    await self.check(NOW);
    expect(detect).toHaveBeenCalledTimes(1);
    show(without);
    await self.check(NOW + 2 * REDETECT_AFTER);
    expect(detect).toHaveBeenCalledTimes(1);
  });

  it('asks once for a show that also focuses, and swallows a failure until the pause is over', async () => {
    const { self, detect, accept } = redetection(snapshot(docker('stopped')));
    detect.mockRejectedValue(new Error('no'));
    await Promise.all([self.check(NOW), self.check(NOW)]);
    await self.check(NOW + REDETECT_AFTER - 1);
    expect(detect).toHaveBeenCalledTimes(1);
    expect(accept).not.toHaveBeenCalled();
    await self.check(NOW + REDETECT_AFTER);
    expect(detect).toHaveBeenCalledTimes(2);
  });
});

describe('redetectOnShow', () => {
  it('checks when the page is shown or focused, never while hidden or after the cleanup', () => {
    const state = { visibilityState: 'hidden' as DocumentVisibilityState };
    const document = Object.assign(new EventTarget(), state);
    const window = new EventTarget();
    const check = vi.fn();
    const stop = redetectOnShow(check, { document, window });
    document.dispatchEvent(new Event('visibilitychange'));
    expect(check).not.toHaveBeenCalled();
    document.visibilityState = 'visible';
    document.dispatchEvent(new Event('visibilitychange'));
    window.dispatchEvent(new Event('focus'));
    expect(check).toHaveBeenCalledTimes(2);
    stop();
    document.dispatchEvent(new Event('visibilitychange'));
    window.dispatchEvent(new Event('focus'));
    expect(check).toHaveBeenCalledTimes(2);
  });
});
