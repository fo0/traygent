import { describe, expect, it } from 'vitest';
import {
  ADD_DRIVE,
  addDriveItem,
  defaultLetter,
  defaultSize,
  driveItems,
  driveLetter,
  inOneDrive,
  moveGoal,
  sizeChoices,
} from './devDrive';
import type { DevDrives } from './devDriveTypes';

const GB = 1024 ** 3;
const overview = (value: Partial<DevDrives> = {}): DevDrives => ({
  supported: true,
  drives: [{ letter: 'V', label: 'Code', free: 71.9 * GB, size: 100 * GB }],
  letters: ['E', 'W'],
  location: 'C:\\Users\\demo\\DevDrives',
  maxSizeGb: 412,
  distros: ['Ubuntu'],
  ...value,
});

describe('Dev Drives in lists', () => {
  it('name a drive by its letter with its free room, never rounded up', () => {
    expect(driveItems(overview().drives)).toEqual([
      {
        id: 'V',
        label: 'V:',
        meta: '71 GB frei',
        title: 'Code · 71 von 100 GB frei',
      },
    ]);
    expect(addDriveItem().id).toBe(ADD_DRIVE);
  });

  it('tell a project in OneDrive, wherever that lies', () => {
    expect(inOneDrive('C:\\Users\\demo\\OneDrive\\shop')).toBe(true);
    expect(inOneDrive('D:\\OneDrive - Contoso\\code\\shop')).toBe(true);
    expect(inOneDrive('C:\\Users\\demo\\onedrive-tools\\shop')).toBe(false);
    expect(inOneDrive('C:\\Code\\OneDrive')).toBe(false);
  });

  it('read a drive letter from a local path only', () => {
    expect(driveLetter('v:\\Traygent\\app')).toBe('V');
    expect(driveLetter('\\\\server\\share')).toBe('');
    expect(driveLetter('owner/name')).toBe('');
  });
});

describe('a new Dev Drive', () => {
  it('is offered only in sizes its place has room for', () => {
    expect(sizeChoices(412)).toEqual([50, 100, 250]);
    expect(defaultSize(sizeChoices(412))).toBe(100);
    expect(defaultSize(sizeChoices(60))).toBe(50);
    // Below 50 GB Windows takes none.
    expect(sizeChoices(49)).toEqual([]);
  });

  it('starts at V or the next free letter, clear of the ones Windows gives', () => {
    expect(defaultLetter(['D', 'E', 'V', 'W'])).toBe('V');
    expect(defaultLetter(['D', 'E', 'W', 'X'])).toBe('W');
    expect(defaultLetter(['D', 'E'])).toBe('E');
    expect(defaultLetter([])).toBe('');
  });
});

describe('where a „Workspaces“ row can move to', () => {
  const local = { env: 'local', folder: 'C:\\app' } as const;
  const docker = { ...local, env: 'docker' } as const;
  it('is a Dev Drive for a local row that is not on one', () => {
    expect(moveGoal(overview(), local)).toBe('drive');
    // Without a drive yet, the dialog creates one first.
    expect(moveGoal(overview({ drives: [] }), local)).toBe('drive');
    for (const folder of ['v:\\app', '\\\\nas\\app'])
      expect(moveGoal(overview(), { ...local, folder })).toBeUndefined();
  });

  it('is WSL for a Docker row on any drive of Windows', () => {
    expect(moveGoal(overview(), docker)).toBe('wsl');
    expect(moveGoal(overview(), { ...docker, folder: 'V:\\app' })).toBe('wsl');
    const folder = '\\\\wsl.localhost\\Ubuntu\\home\\demo\\app';
    expect(moveGoal(overview(), { ...docker, folder })).toBeUndefined();
    expect(moveGoal(overview({ distros: [] }), docker)).toBeUndefined();
  });

  it('is nowhere where Windows has neither', () => {
    expect(moveGoal(null, local)).toBeUndefined();
    expect(moveGoal(null, docker)).toBeUndefined();
    const old = overview({ supported: false });
    expect(moveGoal(old, local)).toBeUndefined();
    // An older Windows can have WSL.
    expect(moveGoal(old, docker)).toBe('wsl');
    expect(moveGoal(old, { env: 'cloud', folder: 'C:\\app' })).toBeUndefined();
  });
});
