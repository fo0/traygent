/*
 * Invented Dev Drives and a WSL distribution of the browser preview: one drive
 * is there, a new one appears at once and a move only counts up. Nothing is read from or written to the
 * machine; the checks are the native ones the demo can know.
 */
import { devDriveRoot, driveLetter } from './devDrive';
import type {
  DevDrive,
  MovePlan,
  MoveProgress,
  DevDrives,
  MoveTarget,
  NewDevDrive,
} from './devDriveTypes';
import { folderName } from './folderPath';
import { DEMO_HOME } from './demoRecents';
import { t } from './i18n';
import { recentId } from './recents';
import { cloneFolder } from './target';
import type { RecentSession, Snapshot } from './types';

const GB = 1024 ** 3;
/** Room on the demo's `C:`, in GB. */
const HOST_FREE = 412;
/** What the demo's move copies, and in how many steps. */
const PROJECT = 1.5 * GB;
const STEPS = 10;
/** The letters the demo's invented folders use. */
const USED = ['D'];

export class DemoDevDrives {
  #drives: DevDrive[] = [
    { letter: 'V', label: 'Dev Drive', free: 72 * GB, size: 100 * GB },
  ];
  #cancelled = false;

  overview(location: string | null): DevDrives {
    const used = [...USED, ...this.#drives.map((drive) => drive.letter)];
    return {
      supported: true,
      drives: structuredClone(this.#drives),
      letters: [...'DEFGHIJKLMNOPQRSTUVWXYZ'].filter(
        (letter) => !used.includes(letter),
      ),
      location: location ?? `${DEMO_HOME}\\DevDrives`,
      maxSizeGb: HOST_FREE,
      distros: ['Ubuntu'],
    };
  }

  create({ letter, sizeGb }: NewDevDrive) {
    if (!this.overview(null).letters.includes(letter))
      throw new Error(t().demo.devDrive.taken);
    const size = sizeGb * GB;
    this.#drives.push({ letter, label: 'Dev Drive', free: size, size });
    this.#drives.sort((a, b) => a.letter.localeCompare(b.letter));
  }

  /** As natively; the folders in „Workspaces“ are the ones that exist. */
  plan(data: Snapshot, target: MoveTarget): MovePlan {
    const { folder, repo } = target;
    const wsl = 'distro' in target;
    if (!wsl && !this.#drives.some((item) => item.letter === target.drive))
      throw new Error(t().demo.devDrive.gone(target.drive));
    const exists = (path: string) =>
      data.recents.some(
        (item) => item.folder.toLowerCase() === path.toLowerCase(),
      );
    const given = folder.trim();
    if (!wsl && driveLetter(given) === target.drive) return { to: given };
    const root = wsl
      ? `\\\\wsl.localhost\\${target.distro}\\home\\demo\\Traygent`
      : devDriveRoot(target.drive);
    const to = repo ? cloneFolder(root, repo) : `${root}\\${folderName(given)}`;
    if (!given && repo) {
      const clone = cloneFolder(
        data.settings.github.cloneRoot.trim() || data.github.defaultCloneRoot,
        repo,
      );
      return exists(to) || !exists(clone) ? { to } : { from: clone, to };
    }
    if (exists(to)) throw new Error(t().demo.devDrive.exists(to));
    return { from: given, to, ...(wsl && { dockerReaches: true }) };
  }

  /** Counts up, one step every `pace` ms; false when it was cancelled. */
  async move(onProgress: (progress: MoveProgress) => void, pace: number) {
    this.#cancelled = false;
    for (let step = 0; step <= STEPS; step++) {
      if (this.#cancelled) return false;
      const copied = (PROJECT / STEPS) * step;
      onProgress({ phase: 'copying', copied, total: PROJECT });
      await new Promise((resolve) => setTimeout(resolve, pace));
    }
    return !this.#cancelled;
  }

  cancel() {
    this.#cancelled = true;
  }
}

/** The rows after `from` moved to `to`, as `recents.rs → moved`. */
export function movedRecents(
  list: readonly RecentSession[],
  from: string,
  to: string,
): RecentSession[] {
  const old = from.toLowerCase();
  return list.map((recent) => {
    const folder = recent.folder.toLowerCase();
    if (folder !== old && !folder.startsWith(`${old}\\`)) return recent;
    const moved = `${to}${recent.folder.slice(from.length)}`;
    return {
      ...recent,
      folder: moved,
      id: recentId(moved, recent.agent, recent.env),
    };
  });
}
