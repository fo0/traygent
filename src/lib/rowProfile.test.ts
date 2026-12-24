import { describe, expect, it, vi } from 'vitest';
import { createDemoBridge, demoSnapshot } from './demo';
import { dateTime } from './format';
import { profileSwitchEdit, rowProfiles } from './rowProfile';
import { setLang } from './i18n';
import { startRunning, startThrough } from './rowStart';
import { rowDetails, rowPorts } from './rowTitle';
import type { RecentSession } from './types';

const find = (recents: RecentSession[], folder: string) =>
  recents.find((recent) => recent.folder.endsWith(folder))!;

/* „Profil wechseln“ on a „Workspaces“ row (#119). */
describe('the row profile switch', () => {
  it('lists „Standard“ and the profiles with their marks, the current one named', () => {
    const snapshot = demoSnapshot();
    const docker = find(snapshot.recents, 'kunden-portal');
    expect(rowProfiles(snapshot, docker)).toEqual({
      items: [
        { id: 'default', label: 'Standard', mark: 'S' },
        { id: 'team', label: 'Team', mark: 'T' },
        { id: 'test', label: 'Test', mark: 'TS' },
      ],
      value: 'test',
      name: 'Profil wechseln · Test',
    });
    const plain = find(snapshot.recents, 'traygent');
    expect(rowProfiles(snapshot, plain)).toMatchObject({
      value: 'default',
      name: 'Profil wechseln · Standard',
    });
  });

  it('shows only where „Bearbeiten …“ shows „Profil“', () => {
    const snapshot = demoSnapshot();
    // Codex and OpenCode have no profiles.
    for (const recent of snapshot.recents.filter((r) => r.agent !== 'claude'))
      expect(rowProfiles(snapshot, recent)).toBeNull();
    const local = find(snapshot.recents, 'traygent');
    expect(rowProfiles(snapshot, { ...local, env: 'wsl' })).toBeNull();
    // No extra profile and none stored: nothing to switch.
    snapshot.settings.profiles.claude = [];
    snapshot.profiles = snapshot.profiles.filter((p) => p.id === 'default');
    expect(rowProfiles(snapshot, local)).toBeNull();
  });

  it('fixes a row whose profile was removed', () => {
    const snapshot = demoSnapshot();
    snapshot.settings.profiles.claude = [];
    snapshot.profiles = snapshot.profiles.filter((p) => p.id === 'default');
    const notes = find(snapshot.recents, 'Notizen');
    expect(rowProfiles(snapshot, notes)).toEqual({
      items: [{ id: 'default', label: 'Standard', mark: 'S' }],
      value: 'team',
      name: 'Profil wechseln · Profil entfernt',
    });
  });

  it('stores the profile through „Bearbeiten …“’s save, the rest unchanged', async () => {
    const bridge = createDemoBridge(0);
    const before = await bridge.snapshot();
    const docker = find(before.recents, 'kunden-portal');
    const edit = profileSwitchEdit(before, docker, 'team');
    expect(edit).toEqual([
      'claude',
      docker.env,
      docker.options,
      docker.ports,
      'team',
      false,
      false,
      undefined,
    ]);
    const after = await bridge.updateRecent(docker.id, ...edit);
    const switched = find(after.recents, 'kunden-portal');
    expect(switched).toEqual({ ...docker, profile: 'team' });
    const back = profileSwitchEdit(after, switched, 'default');
    expect(back[4]).toBeUndefined();
    const standard = await bridge.updateRecent(docker.id, ...back);
    expect(find(standard.recents, 'kunden-portal')).not.toHaveProperty(
      'profile',
    );
  });

  it('keeps the row’s mode and Docker socket', () => {
    const snapshot = demoSnapshot();
    const recent = {
      ...find(snapshot.recents, 'kunden-portal'),
      keepAgentModel: true,
      dockerSocket: true,
    };
    const [, , , , , keep, socket] = profileSwitchEdit(
      snapshot,
      recent,
      'team',
    );
    expect([keep, socket]).toEqual([true, true]);
  });
});

describe('the permission over the start (#119)', () => {
  /** A stand-in for the row: one click listener, targets by `closest`. */
  function row() {
    let listener: ((event: MouseEvent) => void) | undefined;
    const node = {
      addEventListener: (_: string, fn: (event: MouseEvent) => void) =>
        (listener = fn),
      removeEventListener: vi.fn(),
    } as unknown as HTMLElement;
    const click = (through: boolean) =>
      listener?.({
        target: { closest: () => (through ? {} : null) },
      } as unknown as MouseEvent);
    return { node, click };
  }

  it('starts the row when the permission is clicked, nothing else', () => {
    const { node, click } = row();
    const start = vi.fn();
    const action = startThrough(node, start);
    click(true);
    click(false);
    expect(start).toHaveBeenCalledTimes(1);
    const next = vi.fn();
    action.update(next);
    click(true);
    expect(next).toHaveBeenCalledTimes(1);
    action.destroy();
    expect(node.removeEventListener).toHaveBeenCalled();
  });

  it('keeps the permission in the start’s tooltip too', () => {
    const { recents } = demoSnapshot();
    const recent = find(recents, 'kunden-portal');
    const details = rowDetails({
      recent,
      options: recent.options,
      repo: '',
      envLabel: 'Docker',
      profile: 'Test',
      modelLabel: 'Opus',
      effortLabel: 'Standard',
      permissionLabel: 'Alles erlauben',
      portsTitle: 'Ports: 127.0.0.1:3000:3000',
      args: '',
    });
    expect(details.split('\n')).toEqual([
      recent.folder,
      'Docker',
      'Profil: Test',
      'Modell: Opus',
      'Freigabe: Alles erlauben',
      'Ports: 127.0.0.1:3000:3000',
      dateTime(recent.lastStartedAt),
    ]);
  });

  it('names the agent’s own model and thinking level on one line', () => {
    const { recents } = demoSnapshot();
    const recent = {
      ...find(recents, 'kunden-portal'),
      keepAgentModel: true,
      ports: [],
    };
    const details = rowDetails({
      recent,
      options: recent.options,
      repo: '',
      envLabel: 'Docker',
      profile: '',
      modelLabel: 'Opus',
      effortLabel: 'Hoch',
      permissionLabel: 'Auto',
      portsTitle: '',
      args: '',
    });
    expect(details.split('\n')).toEqual([
      recent.folder,
      'Docker',
      'Modell & Denken vom Agent',
      'Freigabe: Auto',
      dateTime(recent.lastStartedAt),
    ]);
  });
});

describe('a row in English', () => {
  it('names the switch, the start tooltip and the ports in English', () => {
    expect(startRunning()).toBe('Nicht während eines Starts');
    setLang('en');
    const snapshot = demoSnapshot();
    const docker = find(snapshot.recents, 'kunden-portal');
    expect(rowProfiles(snapshot, docker)?.name).toBe('Switch profile · Test');
    const details = rowDetails({
      recent: {
        folder: 'C:\\Code\\app',
        lastStartedAt: '2026-06-17T10:00:00.000Z',
        ports: ['3000:3000'],
        dockerSocket: true,
      },
      options: { model: 'opus', effort: 'high' },
      repo: 'GitHub repository demo-user/app',
      envLabel: 'Docker',
      profile: 'Team',
      modelLabel: 'Opus',
      effortLabel: 'High',
      permissionLabel: 'Ask',
      portsTitle: rowPorts(['3000:3000']).title,
      args: '--verbose',
    });
    // One fact per line, in this order.
    expect(details.split('\n')).toEqual([
      'C:\\Code\\app',
      'GitHub repository demo-user/app',
      'Docker',
      'Profile: Team',
      'Model: Opus',
      'Thinking: High',
      'Permission: Ask',
      'Ports: 3000:3000',
      'Docker socket passed through',
      'Extra arguments: --verbose',
      dateTime('2026-06-17T10:00:00.000Z'),
    ]);
    expect(startRunning()).toBe('Not while a start runs');
  });
});
