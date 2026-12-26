/*
 * Dev Drives in the panel (ADR-0023): drive letters, what the lists show and
 * what a new drive starts with. Rust decides again and has the last word.
 */
import type { ChoiceItem } from './ChoiceList.svelte';
import type { DevDrive, DevDrives } from './devDriveTypes';
import { t } from './i18n';
import type { RecentSession } from './types';

const GB = 1024 ** 3;
/** Windows takes none below; as `src-tauri/src/dev_drive.rs`. */
export const MIN_SIZE_GB = 50;
/** The sizes a new one is offered in. */
const SIZES = [MIN_SIZE_GB, 100, 250, 500, 1000];
/** The value of „Neues Dev Drive …“ in a list of drives. */
export const ADD_DRIVE = 'new';

/** The upper-case drive letter of `C:\…`; empty for any other path. */
export function driveLetter(path: string) {
  return /^\s*([a-z]):/i.exec(path)?.[1]?.toUpperCase() ?? '';
}

/** A folder in OneDrive: what leaves it is deleted in the cloud, too. */
export const inOneDrive = (path: string) =>
  /\\OneDrive( - [^\\]+)?\\/i.test(path);

/** `V:\Traygent`, the folder that holds the projects, as natively. */
export const devDriveRoot = (letter: string) => `${letter}:\\Traygent`;

/** Whole gigabytes, rounded down: never more room than there is. */
export const gigabytes = (bytes: number) => Math.floor(bytes / GB);

/** Each drive by its letter, with its free room. */
export function driveItems(drives: readonly DevDrive[]): ChoiceItem[] {
  const text = t().devDrive;
  return drives.map(({ letter, label, free, size }) => ({
    id: letter,
    label: `${letter}:`,
    meta: text.free(gigabytes(free)),
    title: text.drive(label, gigabytes(free), gigabytes(size)),
  }));
}

/** „Neues Dev Drive …“, the last item of every list of drives. */
export const addDriveItem = (): ChoiceItem => ({
  id: ADD_DRIVE,
  label: t().devDrive.add,
});

/** The sizes its place has room for, in GB; empty when none fits. */
export const sizeChoices = (maxSizeGb: number) =>
  SIZES.filter((size) => size <= maxSizeGb);

/** 100 GB where they fit: the file only takes what is in it. */
export const defaultSize = (sizes: readonly number[]) =>
  sizes[1] ?? sizes[0] ?? 0;

/** „V“ or the next free letter after it, clear of the letters Windows gives. */
export const defaultLetter = (letters: readonly string[]) =>
  letters.find((letter) => letter >= 'V') ?? letters.at(-1) ?? '';

/** Where a „Workspaces“ row can move to. */
export type MoveGoal = 'drive' | 'wsl';

/**
 * Where the row's project would be faster, from any drive of Windows: a local
 * one on a Dev Drive, unless it is there; one for Docker in WSL (ADR-0024),
 * as a Dev Drive gains a container nothing.
 */
export function moveGoal(
  overview: DevDrives | null,
  { env, folder }: Pick<RecentSession, 'env' | 'folder'>,
): MoveGoal | undefined {
  const letter = driveLetter(folder);
  if (!overview || !letter) return undefined;
  if (env === 'docker') return overview.distros.length ? 'wsl' : undefined;
  const there = overview.drives.some((drive) => drive.letter === letter);
  return env === 'local' && overview.supported && !there ? 'drive' : undefined;
}
