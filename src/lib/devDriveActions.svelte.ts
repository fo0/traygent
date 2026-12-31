import type { Bridge } from './bridgeTypes';
import { ADD_DRIVE, addDriveItem, driveItems } from './devDrive';
import type {
  MovePlan,
  MoveProgress,
  DevDrives,
  MoveTarget,
  NewDevDrive,
} from './devDriveTypes';
import { folderName } from './folderPath';
import { errorMessage } from './format';
import { t } from './i18n';
import { LEFT_NOTICE, MoveLeftovers } from './moveLeftovers';
import type { DevDriveFlow } from './modals.svelte';
import { LAUNCH_NOTICE, type Notices, PANEL_NOTICE } from './notices.svelte';
import type { LaunchRequest, RepoRef, Snapshot } from './types';

export interface DevDriveDeps {
  bridge: Bridge;
  notices: Notices;
  /** Shows a snapshot unless an older one; see `Panel.accept`. */
  accept: (snapshot: Snapshot) => boolean;
  /** A project lies elsewhere now. */
  onMoved: (move: ProjectMove) => void;
}

/** A finished move: whatever still names the old place follows it. */
export interface ProjectMove {
  from: string;
  to: string;
  repo?: RepoRef | undefined;
}

/**
 * The Dev Drives and WSL distributions of this PC and what the user has done
 * with them (ADR-0023, ADR-0024).
 * Reading them is all that happens unasked.
 */
export class DevDriveActions {
  /** Null until read; nothing of either shows where Windows has none. */
  overview = $state.raw<DevDrives | null>(null);
  /** What runs: its dialog cannot close meanwhile. */
  running = $state<'create' | 'move' | null>(null);
  progress = $state.raw<MoveProgress | null>(null);
  /** A cancelled move still takes its copy away. */
  cancelling = $state(false);
  /** The last project that moved. */
  moved = $state.raw<ProjectMove | null>(null);
  /** What killed moves left behind. */
  readonly leftovers: MoveLeftovers;
  #deps: DevDriveDeps;

  constructor(deps: DevDriveDeps) {
    this.#deps = deps;
    this.leftovers = new MoveLeftovers(deps.bridge, deps.notices);
  }

  get supported() {
    return !!this.overview?.supported;
  }

  get drives() {
    return this.overview?.drives ?? [];
  }

  get distros() {
    return this.overview?.distros ?? [];
  }

  /**
   * The items of a list of drives, „Neues Dev Drive …“ last. A chosen drive
   * that is gone stays in it: the start then says so instead of going
   * elsewhere.
   */
  items(chosen: string) {
    const known = driveItems(this.drives);
    const gone =
      chosen &&
      chosen !== ADD_DRIVE &&
      !known.some((item) => item.id === chosen);
    return [
      ...known,
      ...(gone ? [{ id: chosen, label: `${chosen}:` }] : []),
      addDriveItem(),
    ];
  }

  /** Reads them again; nobody asked for it, so a failure stays silent. */
  async refresh() {
    try {
      this.overview = await this.#deps.bridge.devDrives(null);
    } catch {
      // What was read before stays; the next show tries again.
    }
  }

  /** What a new one could be with its file in `location`; rejects. */
  at(location: string): Promise<DevDrives> {
    return this.#deps.bridge.devDrives(location);
  }

  /** Creates one; rejects with the message in the app language. */
  async create(request: NewDevDrive) {
    this.running = 'create';
    try {
      this.overview = await this.#deps.bridge.createDevDrive(request);
      const { letter } = request;
      this.#deps.notices.say(PANEL_NOTICE, () =>
        t().devDrive.create.created(letter),
      );
    } finally {
      this.running = null;
    }
  }

  plan(target: MoveTarget): Promise<MovePlan> {
    return this.#deps.bridge.movePlan(target);
  }

  /**
   * Moves the project out of `from`, as its plan says, and answers with its new
   * folder, null when the user cancelled it; rejects with the message in the
   * app language.
   */
  async move(target: MoveTarget, from: string): Promise<string | null> {
    const { accept, bridge, notices, onMoved } = this.#deps;
    this.running = 'move';
    try {
      const moved = await bridge.moveProject(target, (progress) => {
        if (this.running === 'move') this.progress = progress;
      });
      if (!moved) return null;
      const { folder, snapshot, warning } = moved;
      accept(snapshot);
      this.moved = { from, to: folder, repo: target.repo };
      onMoved(this.moved);
      if (warning) notices.say(LEFT_NOTICE, warning, 'warning');
      notices.say(PANEL_NOTICE, () =>
        t().devDrive.move.moved(folderName(folder)),
      );
      return folder;
    } catch (cause) {
      // The project may have kept its temporary name.
      void this.leftovers.refresh();
      throw cause;
    } finally {
      this.running = null;
      this.progress = null;
      this.cancelling = false;
      void this.refresh();
    }
  }

  /**
   * The folder a start on a chosen Dev Drive runs in. A project that is not
   * there yet moves first, once the dialog `ask` opens got the user's yes;
   * null when they declined or it cannot be done, with a notice then.
   */
  async place(
    { folder, repo, devDrive: drive = '' }: LaunchRequest,
    ask: (flow: DevDriveFlow) => Promise<string | null>,
  ): Promise<string | null> {
    const { notices } = this.#deps;
    const project = { folder, ...(repo && { repo }) };
    notices.clear(LAUNCH_NOTICE);
    try {
      const { from } = await this.plan({ ...project, drive });
      return from ? await ask({ project, drive, start: true }) : folder;
    } catch (cause) {
      notices.say(LAUNCH_NOTICE, errorMessage(cause), 'danger');
      return null;
    }
  }

  /** Stops a move while it copies; its own answer ends it. */
  cancel() {
    if (this.running !== 'move' || this.cancelling) return;
    this.cancelling = true;
    this.#deps.bridge.cancelMove().catch(() => {
      this.cancelling = false;
    });
  }
}
