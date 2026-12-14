import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MINUTE } from './clock';
import {
  CHECK_INTERVAL,
  type CheckHistory,
  RETRY_AFTER,
  SHOWN_CHECK_AFTER,
  STARTUP_GRACE,
  TICK,
  checkDue,
  checkDueOnShow,
  nextCheckAt,
  retryDueOnline,
  scheduleUpdateChecks,
} from './updateSchedule';
import { Updater } from './updater.svelte';

// Labelled IPC mock: the updater reaches the shell only through ipc.ts.
const ipc = vi.hoisted(() => ({
  call: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
}));
vi.mock('./ipc', () => ({
  call: ipc.call,
  channel: <T>(onMessage: (message: T) => void) => ({ onMessage }),
}));

const START = Date.UTC(2026, 11, 7, 8, 0);
const history = (patch: Partial<CheckHistory> = {}): CheckHistory => ({
  startedAt: START,
  attemptedAt: null,
  succeededAt: null,
  failures: 0,
  ...patch,
});
const UPDATE = { version: '2026.1207.900', notes: '', date: null };

describe('nextCheckAt', () => {
  it('runs a missed startup check after the grace period', () => {
    expect(nextCheckAt(history())).toBe(START + STARTUP_GRACE);
  });

  it('repeats an answered check after the interval', () => {
    const done = history({ attemptedAt: START, succeededAt: START });
    expect(nextCheckAt(done)).toBe(START + CHECK_INTERVAL);
  });

  it('retries a failure soon, doubling up to the interval', () => {
    const failed = (failures: number) =>
      nextCheckAt(history({ attemptedAt: START, failures })) - START;
    expect(failed(1)).toBe(RETRY_AFTER);
    expect(failed(2)).toBe(2 * RETRY_AFTER);
    expect(failed(3)).toBe(4 * RETRY_AFTER);
    expect(failed(20)).toBe(CHECK_INTERVAL);
    expect(failed(5000)).toBe(CHECK_INTERVAL);
  });
});

describe('checkDue', () => {
  it('is due from the due time on, wall-clock based', () => {
    const done = history({ attemptedAt: START, succeededAt: START });
    expect(checkDue(done, START + CHECK_INTERVAL - 1)).toBe(false);
    // A machine that slept through the due time checks on its next tick.
    expect(checkDue(done, START + 3 * CHECK_INTERVAL)).toBe(true);
  });

  it('treats a clock set back as due', () => {
    const done = history({ attemptedAt: START, succeededAt: START });
    expect(checkDue(done, START - MINUTE)).toBe(true);
  });
});

describe('checkDueOnShow', () => {
  it('checks when the last answer is older than an hour', () => {
    const done = history({ attemptedAt: START, succeededAt: START });
    expect(checkDueOnShow(done, START + SHOWN_CHECK_AFTER - 1)).toBe(false);
    expect(checkDueOnShow(done, START + SHOWN_CHECK_AFTER)).toBe(true);
  });

  it('leaves the startup check to the first snapshot', () => {
    expect(checkDueOnShow(history(), START + 1000)).toBe(false);
  });

  it('keeps the retry delay after a failure, however often it opens', () => {
    const failed = history({
      attemptedAt: START + 2 * SHOWN_CHECK_AFTER,
      succeededAt: START,
      failures: 1,
    });
    const retryAt = START + 2 * SHOWN_CHECK_AFTER + RETRY_AFTER;
    expect(checkDueOnShow(failed, retryAt - 1)).toBe(false);
    expect(checkDueOnShow(failed, retryAt)).toBe(true);
  });
});

describe('retryDueOnline', () => {
  it('retries only a failure, a tick after the last try', () => {
    const done = history({ attemptedAt: START, succeededAt: START });
    expect(retryDueOnline(done, START + CHECK_INTERVAL)).toBe(false);
    const failed = history({ attemptedAt: START, failures: 1 });
    expect(retryDueOnline(failed, START + TICK - 1)).toBe(false);
    expect(retryDueOnline(failed, START + TICK)).toBe(true);
    expect(retryDueOnline(failed, START - TICK)).toBe(true);
  });
});

describe('Updater schedule', () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: START });
    ipc.call.mockReset();
  });
  afterEach(() => vi.useRealTimers());

  const checks = () =>
    ipc.call.mock.calls.filter(([command]) => command === 'check_update')
      .length;

  it('retries a failed silent check after the retry delay', async () => {
    const updater = new Updater(true);
    ipc.call.mockRejectedValueOnce('offline');
    await updater.check(true);
    expect(updater.message).toBe('');

    ipc.call.mockResolvedValue(UPDATE);
    vi.setSystemTime(START + RETRY_AFTER - 1);
    updater.checkIfDue();
    expect(checks()).toBe(1);
    vi.setSystemTime(START + RETRY_AFTER);
    updater.checkIfDue();
    await vi.waitFor(() => expect(updater.info).toEqual(UPDATE));
    expect(checks()).toBe(2);
  });

  it('checks again when the panel is shown after an hour', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(null);
    await updater.check(true);
    vi.setSystemTime(START + SHOWN_CHECK_AFTER - 1);
    updater.checkIfStale();
    expect(checks()).toBe(1);
    vi.setSystemTime(START + SHOWN_CHECK_AFTER);
    ipc.call.mockResolvedValue(UPDATE);
    updater.checkIfStale();
    await vi.waitFor(() => expect(updater.info).toEqual(UPDATE));
    expect(checks()).toBe(2);
  });

  it('pauses every scheduled check while an update is known', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(UPDATE);
    await updater.check(true);
    vi.setSystemTime(START + 3 * CHECK_INTERVAL);
    updater.checkIfDue();
    updater.checkIfStale();
    updater.retryIfFailed();
    updater.checkAtStartup();
    expect(checks()).toBe(1);
    expect(updater.phase).toBe('available');
    // A manual check still asks.
    await updater.check();
    expect(checks()).toBe(2);
  });

  it('sends nothing while an install runs', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(null);
    await updater.check(true);
    vi.setSystemTime(START + CHECK_INTERVAL);
    let finish = () => {};
    ipc.call.mockImplementation((command) =>
      command === 'install_update'
        ? new Promise((resolve) => (finish = () => resolve(null)))
        : Promise.resolve(UPDATE),
    );
    updater.checkIfDue();
    await vi.waitFor(() => expect(updater.phase).toBe('available'));
    const install = updater.install();
    expect(updater.phase).toBe('downloading');
    vi.setSystemTime(START + 3 * CHECK_INTERVAL);
    updater.checkIfDue();
    updater.checkIfStale();
    expect(checks()).toBe(2);
    finish();
    await install;
  });

  it('checks at once when the clock was set back', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(null);
    await updater.check(true);
    vi.setSystemTime(START - CHECK_INTERVAL);
    updater.checkIfDue();
    expect(checks()).toBe(2);
  });

  it('retries when the network is back, a tick after a failure', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(null);
    await updater.check(true);
    updater.retryIfFailed();
    expect(checks()).toBe(1);

    ipc.call.mockRejectedValueOnce('offline');
    await updater.check(true);
    updater.retryIfFailed();
    expect(checks()).toBe(2);
    vi.setSystemTime(START + TICK);
    updater.retryIfFailed();
    expect(checks()).toBe(3);
  });

  it('runs the startup check once, by snapshot or by the fallback', async () => {
    const updater = new Updater(true);
    ipc.call.mockResolvedValue(null);
    updater.checkIfDue();
    expect(checks()).toBe(0);
    vi.setSystemTime(START + STARTUP_GRACE);
    updater.checkIfDue();
    expect(checks()).toBe(1);
    // A first snapshot that arrives later sends no second request.
    await vi.waitFor(() => expect(updater.phase).toBe('current'));
    updater.checkAtStartup();
    expect(checks()).toBe(1);
  });

  it('never checks in the demo', () => {
    const demo = new Updater(false);
    vi.setSystemTime(START + CHECK_INTERVAL);
    demo.checkAtStartup();
    demo.checkIfDue();
    demo.checkIfStale();
    demo.retryIfFailed();
    expect(ipc.call).not.toHaveBeenCalled();
  });
});

describe('scheduleUpdateChecks', () => {
  beforeEach(() => {
    vi.useFakeTimers({ now: START });
  });
  afterEach(() => vi.useRealTimers());

  const page = () => {
    const document = Object.assign(new EventTarget(), {
      visibilityState: 'hidden' as DocumentVisibilityState,
    });
    return { document, window: new EventTarget() };
  };
  const checks = () => ({
    checkIfDue: vi.fn(),
    checkIfStale: vi.fn(),
    retryIfFailed: vi.fn(),
    autoInstallIfIdle: vi.fn(),
  });

  it('ticks every minute and reacts to show, focus and online', () => {
    const events = page();
    const spy = checks();
    const stop = scheduleUpdateChecks(spy, events);
    vi.advanceTimersByTime(3 * TICK);
    expect(spy.checkIfDue).toHaveBeenCalledTimes(3);
    // Every tick also offers a deferred automatic install again.
    expect(spy.autoInstallIfIdle).toHaveBeenCalledTimes(3);

    // Hidden: no check, but the automatic install may run now.
    events.document.dispatchEvent(new Event('visibilitychange'));
    expect(spy.checkIfStale).not.toHaveBeenCalled();
    expect(spy.autoInstallIfIdle).toHaveBeenCalledTimes(4);
    events.document.visibilityState = 'visible';
    events.document.dispatchEvent(new Event('visibilitychange'));
    events.window.dispatchEvent(new Event('focus'));
    expect(spy.checkIfStale).toHaveBeenCalledTimes(2);
    events.window.dispatchEvent(new Event('online'));
    expect(spy.retryIfFailed).toHaveBeenCalledTimes(1);

    stop();
    vi.advanceTimersByTime(3 * TICK);
    events.document.dispatchEvent(new Event('visibilitychange'));
    events.window.dispatchEvent(new Event('focus'));
    events.window.dispatchEvent(new Event('online'));
    expect(spy.checkIfDue).toHaveBeenCalledTimes(3);
    expect(spy.checkIfStale).toHaveBeenCalledTimes(2);
    expect(spy.retryIfFailed).toHaveBeenCalledTimes(1);
    expect(spy.autoInstallIfIdle).toHaveBeenCalledTimes(4);
  });
});
