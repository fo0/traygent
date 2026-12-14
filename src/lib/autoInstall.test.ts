import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DownloadProgress } from './types';
import { Updater } from './updater.svelte';
import { autoInstallDue } from './updates';

// Labelled IPC mock: the updater reaches the shell only through ipc.ts. The
// channel keeps its handler, so a test can play the shell's progress.
const ipc = vi.hoisted(() => ({
  call: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
}));
vi.mock('./ipc', () => ({
  call: ipc.call,
  channel: <T>(onMessage: (message: T) => void) => ({ onMessage }),
}));

const UPDATE = { version: '2026.1207.900', notes: '', date: null };
type AutoArgs = {
  dialogOpen: boolean;
  onProgress: { onMessage: (progress: DownloadProgress) => void };
};
const autoCalls = () =>
  ipc.call.mock.calls.filter(([command]) => command === 'auto_install_update');
/** Lets a pending answer of the mock settle. */
const flush = () => new Promise((resolve) => setTimeout(resolve));
const lastArgs = () => autoCalls().at(-1)?.[1] as AutoArgs;

/** The shell answers `check_update` with UPDATE and the auto call with `answer`. */
function shell(answer: (args: AutoArgs) => Promise<unknown>) {
  ipc.call.mockImplementation((command, args) =>
    command === 'auto_install_update'
      ? answer(args as AutoArgs)
      : Promise.resolve(UPDATE),
  );
}

describe('autoInstallDue', () => {
  const due = {
    on: true,
    version: UPDATE.version,
    foundBy: 'background' as const,
    phase: 'available' as const,
    declined: null,
  };

  it('offers only a background find with the setting on', () => {
    expect(autoInstallDue(due)).toBe(true);
    expect(autoInstallDue({ ...due, on: false })).toBe(false);
    expect(autoInstallDue({ ...due, version: null })).toBe(false);
    expect(autoInstallDue({ ...due, foundBy: 'manual' })).toBe(false);
    expect(autoInstallDue({ ...due, foundBy: null })).toBe(false);
  });

  it('waits while anything else runs and never retries a declined version', () => {
    for (const phase of ['checking', 'downloading', 'installing'] as const)
      expect(autoInstallDue({ ...due, phase })).toBe(false);
    expect(autoInstallDue({ ...due, declined: UPDATE.version })).toBe(false);
    expect(autoInstallDue({ ...due, declined: '2026.1207.800' })).toBe(true);
  });
});

describe('Updater automatic install', () => {
  let context = { on: true, dialogOpen: false };
  const updater = () => new Updater(true, () => context);
  beforeEach(() => {
    ipc.call.mockReset();
    context = { on: true, dialogOpen: false };
  });

  it('offers a background find at once, with the panel’s dialog state', async () => {
    shell(() => Promise.resolve('deferred'));
    context.dialogOpen = true;
    const subject = updater();
    await subject.check(true);
    await vi.waitFor(() => expect(autoCalls()).toHaveLength(1));
    expect(lastArgs().dialogOpen).toBe(true);
    // Deferred: nothing changed on screen, the next tick or hide asks again.
    await flush();
    expect(subject.phase).toBe('available');
    subject.autoInstallIfIdle();
    await vi.waitFor(() => expect(autoCalls()).toHaveLength(2));
    expect(subject.message).toBe('');
  });

  it('keeps today’s behaviour when the setting is off or the find was manual', async () => {
    shell(() => Promise.resolve('started'));
    context.on = false;
    const off = updater();
    await off.check(true);
    off.autoInstallIfIdle();
    const manual = new Updater(true, () => ({ on: true, dialogOpen: false }));
    await manual.check();
    manual.autoInstallIfIdle();
    expect(autoCalls()).toHaveLength(0);
    expect(off.phase).toBe('available');
    expect(manual.phase).toBe('available');
  });

  it('follows the shell’s progress and ends in the restart', async () => {
    let finish: (value: unknown) => void = () => {};
    shell(() => new Promise((resolve) => (finish = resolve)));
    const subject = updater();
    await subject.check(true);
    await vi.waitFor(() => expect(autoCalls()).toHaveLength(1));
    const { onMessage } = lastArgs().onProgress;
    onMessage({ downloaded: 5, total: 10, stage: 'downloading' });
    expect(subject.phase).toBe('downloading');
    expect(subject.progress.downloaded).toBe(5);
    onMessage({ downloaded: 0, total: null, stage: 'verifying' });
    // Stages only move forward.
    onMessage({ downloaded: 6, total: 10, stage: 'downloading' });
    expect(subject.phase).toBe('verifying');
    finish('started');
    await vi.waitFor(() => expect(subject.phase).toBe('installing'));
  });

  it('a failure shows today’s error once and is not retried this session', async () => {
    shell(() =>
      Promise.reject('Download fehlgeschlagen – nichts installiert.'),
    );
    const subject = updater();
    await subject.check(true);
    await vi.waitFor(() =>
      expect(subject.message).toBe(
        'Download fehlgeschlagen – nichts installiert.',
      ),
    );
    expect(subject.phase).toBe('available');
    for (let tick = 0; tick < 5; tick += 1) subject.autoInstallIfIdle();
    expect(autoCalls()).toHaveLength(1);
    // „Erneut versuchen“ still installs by click.
    await subject.install();
    expect(
      ipc.call.mock.calls.filter(([command]) => command === 'install_update'),
    ).toHaveLength(1);
  });

  it('a decline (attempted before, no record) ends the offer for that version', async () => {
    shell(() => Promise.resolve('declined'));
    const subject = updater();
    await subject.check(true);
    await vi.waitFor(() => expect(autoCalls()).toHaveLength(1));
    await flush();
    expect(subject.phase).toBe('available');
    subject.autoInstallIfIdle();
    expect(autoCalls()).toHaveLength(1);
    expect(subject.message).toBe('');
  });

  it('a late progress message after a deferral changes nothing', async () => {
    shell(() => Promise.resolve('deferred'));
    const subject = updater();
    await subject.check(true);
    await vi.waitFor(() => expect(autoCalls()).toHaveLength(1));
    await flush();
    expect(subject.phase).toBe('available');
    lastArgs().onProgress.onMessage({
      downloaded: 1,
      total: 2,
      stage: 'downloading',
    });
    expect(subject.phase).toBe('available');
  });
});
