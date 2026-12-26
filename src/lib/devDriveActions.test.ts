import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createDemoBridge, demoSnapshot } from './demo';
import type { Bridge } from './bridgeTypes';
import { DevDriveActions } from './devDriveActions.svelte';
import { Modals } from './modals.svelte';
import { LAUNCH_NOTICE, Notices, PANEL_NOTICE } from './notices.svelte';
import type { LaunchRequest, Snapshot } from './types';

const PROJECT = 'C:\\Users\\demo\\Projekte\\traygent';

/** The actions over the demo bridge, with what they show and ask. */
function setup(overrides: Partial<Bridge> = {}, latency = 0) {
  const bridge = { ...createDemoBridge(latency, 0), ...overrides };
  const notices = new Notices();
  const shown: Snapshot[] = [];
  const onMoved = vi.fn();
  const actions = new DevDriveActions({
    bridge,
    notices,
    accept: (value) => !!shown.push(value),
    onMoved,
  });
  const texts = () => notices.items.map(({ text, tone }) => [text, tone]);
  return { actions, bridge, notices, onMoved, shown, texts };
}
const request = (value: Partial<LaunchRequest>): LaunchRequest => ({
  agent: 'claude',
  env: 'local',
  folder: PROJECT,
  options: {
    model: 'default',
    effort: 'default',
    permission: 'ask',
    extraArgs: '',
  },
  session: 'new',
  ports: [],
  devDrive: 'V',
  ...value,
});

describe('a start on a chosen Dev Drive', () => {
  it('asks before a project moves, and goes nowhere without a yes', async () => {
    const { actions, bridge } = setup();
    const ask = vi.fn(async () => null);
    expect(await actions.place(request({}), ask)).toBeNull();
    expect(ask).toHaveBeenCalledWith({
      project: { folder: PROJECT },
      drive: 'V',
      start: true,
    });
    // Asking moved nothing.
    const { recents } = await bridge.snapshot();
    expect(recents[0]!.folder).toBe(PROJECT);
  });

  it('runs in the folder the project moved to', async () => {
    const { actions } = setup();
    const ask = async () => 'V:\\Traygent\\traygent';
    expect(await actions.place(request({}), ask)).toBe(
      'V:\\Traygent\\traygent',
    );
  });

  it('asks nothing for a folder on the drive or a repository to clone there', async () => {
    const { actions } = setup();
    const ask = vi.fn(async () => null);
    const there = 'v:\\work\\app';
    expect(await actions.place(request({ folder: there }), ask)).toBe(there);
    const repo = { owner: 'demo-org', name: 'gateway' };
    expect(await actions.place(request({ folder: '', repo }), ask)).toBe('');
    expect(ask).not.toHaveBeenCalled();
  });

  it('says why it cannot run, in place of the last start’s notice', async () => {
    const { actions, notices, texts } = setup();
    notices.say(LAUNCH_NOTICE, 'old', 'danger');
    const ask = vi.fn(async () => null);
    expect(await actions.place(request({ devDrive: 'X' }), ask)).toBeNull();
    expect(texts()).toEqual([['X: ist kein Dev Drive.', 'danger']]);
    expect(ask).not.toHaveBeenCalled();
  });
});

describe('moving a project', () => {
  const target = { folder: PROJECT, drive: 'V' };

  it('takes its rows along and counts up meanwhile', async () => {
    const { actions, onMoved, shown, texts } = setup({}, 20);
    const moving = actions.move(target, PROJECT);
    expect(actions.running).toBe('move');
    await vi.waitFor(() => expect(actions.progress?.copied).toBeGreaterThan(0));
    const folder = await moving;
    expect(folder).toBe('V:\\Traygent\\traygent');
    expect(shown.at(-1)!.recents[0]).toMatchObject({
      folder,
      id: `local:claude:${folder!.toLowerCase()}`,
    });
    expect(texts()).toEqual([['Verschoben: „traygent“', 'subtle']]);
    // Whoever still names the old place hears of it.
    expect(actions.moved).toMatchObject({ from: PROJECT, to: folder });
    expect(onMoved).toHaveBeenCalledWith(actions.moved);
    expect(actions.running).toBeNull();
    expect(actions.progress).toBeNull();
  });

  it('goes into a WSL distribution, too', async () => {
    const { actions, texts } = setup();
    const distro = { folder: PROJECT, distro: 'Ubuntu' };
    expect(await actions.plan(distro)).toEqual({
      from: PROJECT,
      to: '\\\\wsl.localhost\\Ubuntu\\home\\demo\\Traygent\\traygent',
      dockerReaches: true,
    });
    expect(await actions.move(distro, PROJECT)).toBe(
      '\\\\wsl.localhost\\Ubuntu\\home\\demo\\Traygent\\traygent',
    );
    expect(texts()).toEqual([['Verschoben: „traygent“', 'subtle']]);
  });

  it('answers null when it was cancelled, and nothing changed', async () => {
    const { actions, bridge, shown, texts } = setup();
    const moving = actions.move(target, PROJECT);
    actions.cancel();
    expect(actions.cancelling).toBe(true);
    expect(await moving).toBeNull();
    expect(actions.cancelling).toBe(false);
    expect(shown).toEqual([]);
    expect(texts()).toEqual([]);
    expect(actions.moved).toBeNull();
    expect((await bridge.snapshot()).recents[0]!.folder).toBe(PROJECT);
  });

  it('keeps a warning about the old folder on screen', async () => {
    const snapshot = demoSnapshot();
    const { actions, texts } = setup({
      moveProject: async () => ({
        folder: 'V:\\Traygent\\app',
        snapshot,
        warning: 'Something is left.',
      }),
    });
    await actions.move(target, PROJECT);
    expect(texts()).toContainEqual(['Something is left.', 'warning']);
  });

  it('is over after an error, too', async () => {
    const { actions } = setup({
      moveProject: async () => {
        throw 'The folder is in use.';
      },
    });
    await expect(actions.move(target, PROJECT)).rejects.toBe(
      'The folder is in use.',
    );
    expect(actions.running).toBeNull();
  });
});

describe('the drives', () => {
  it('stay as read when reading again fails', async () => {
    let fails = false;
    const demo = createDemoBridge(0, 0);
    const { actions } = setup({
      devDrives: async (location) => {
        if (fails) throw 'no';
        return demo.devDrives(location);
      },
    });
    expect(actions.supported).toBe(false);
    await actions.refresh();
    expect(actions.drives.map((drive) => drive.letter)).toEqual(['V']);
    fails = true;
    await actions.refresh();
    expect(actions.supported).toBe(true);
  });

  it('list a chosen drive that is gone, so a start never goes elsewhere', async () => {
    const { actions } = setup();
    await actions.refresh();
    const ids = (chosen: string) => actions.items(chosen).map(({ id }) => id);
    expect(ids('')).toEqual(['V', 'new']);
    expect(ids('X')).toEqual(['V', 'X', 'new']);
  });

  it('gain a created one at once', async () => {
    const { actions, notices } = setup();
    const { location, letters } = await actions.at('E:\\Drives');
    expect(location).toBe('E:\\Drives');
    expect(letters).not.toContain('V');
    await actions.create({ letter: 'W', sizeGb: 50, location });
    expect(actions.drives.map((drive) => drive.letter)).toEqual(['V', 'W']);
    expect(notices.get(PANEL_NOTICE)?.text).toBe('Dev Drive W: angelegt.');
    await expect(
      actions.create({ letter: 'W', sizeGb: 50, location }),
    ).rejects.toThrow('Dieser Laufwerksbuchstabe ist belegt.');
    expect(actions.running).toBeNull();
  });
});

describe('the Dev Drive dialog', () => {
  beforeEach(() => {
    vi.stubGlobal('HTMLElement', class {});
    vi.stubGlobal('document', { activeElement: null });
    return () => vi.unstubAllGlobals();
  });

  it('answers who opened it once, with its result or nothing', async () => {
    const modals = new Modals();
    const first = modals.openDevDrive({ drive: 'V' });
    expect(modals.kind).toBe('devDrive');
    modals.closeDevDrive('V:\\app');
    expect(await first).toBe('V:\\app');
    expect(modals.kind).toBeNull();
  });

  it('takes no open dialog’s place, and its caller hears that nothing came of it', async () => {
    const modals = new Modals();
    modals.openSettings();
    expect(await modals.openDevDrive({ drive: 'V' })).toBeNull();
    expect(modals.kind).toBe('settings');
  });
});
