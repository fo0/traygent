import { clockTime, errorMessage } from './format';
import { keepChanges } from './installedChanges';
import { call, channel } from './ipc';
import type { AutoInstall, DownloadProgress, UpdateInfo } from './types';
import {
  type CheckHistory,
  type ScheduledChecks,
  checkDue,
  checkDueOnShow,
  retryDueOnline,
} from './updateSchedule';
import { autoInstallDue, type FoundBy, type UpdatePhase } from './updates';

const BUSY_PHASES: UpdatePhase[] = [
  'checking',
  'downloading',
  'verifying',
  'installing',
];
const INSTALL_PHASES: UpdatePhase[] = [
  'downloading',
  'verifying',
  'installing',
];

/**
 * What the automatic install needs from the panel, read when it is offered:
 * the saved setting and whether a dialog is open.
 */
export type AutoInstallContext = () => { on: boolean; dialogOpen: boolean };
const AUTO_OFF: AutoInstallContext = () => ({ on: false, dialogOpen: false });

/**
 * In-app update flow; only the native shell reaches the updater commands.
 * State is read-only from outside: only `check`, `install` and the automatic
 * install change it. `scheduleUpdateChecks` drives the scheduled entry points.
 */
export class Updater implements ScheduledChecks {
  #info = $state<UpdateInfo | null>(null);
  #phase = $state<UpdatePhase>('idle');
  #progress = $state<DownloadProgress>({
    downloaded: 0,
    total: null,
    stage: 'downloading',
  });
  #message = $state('');
  #checkedAt = $state('');
  #busy = $derived(BUSY_PHASES.includes(this.#phase));
  #enabled: boolean;
  #auto: AutoInstallContext;
  /** Which check found `info`; plain fields like `#history`. */
  #foundBy: FoundBy | null = null;
  /** The version the automatic install declined or failed this session. */
  #declined: string | null = null;
  /** An install call runs (either kind); progress counts only then. */
  #installing = false;
  /** Every check counts, the manual one too; plain fields, nothing renders them. */
  #history: CheckHistory = {
    startedAt: Date.now(),
    attemptedAt: null,
    succeededAt: null,
    failures: 0,
  };

  constructor(enabled: boolean, auto: AutoInstallContext = AUTO_OFF) {
    this.#enabled = enabled;
    this.#auto = auto;
  }

  get info() {
    return this.#info;
  }
  get phase() {
    return this.#phase;
  }
  get progress() {
    return this.#progress;
  }
  get message() {
    return this.#message;
  }
  get checkedAt() {
    return this.#checkedAt;
  }
  get busy() {
    return this.#busy;
  }

  check = async (silent = false) => {
    if (!this.#enabled || this.#busy || this.#installing) return;
    this.#phase = 'checking';
    this.#message = '';
    this.#history.attemptedAt = Date.now();
    try {
      this.#info = await call('check_update');
      this.#history.succeededAt = Date.now();
      this.#history.failures = 0;
      this.#checkedAt = clockTime();
      this.#phase = this.#info ? 'available' : 'current';
      this.#foundBy = silent ? 'background' : 'manual';
      if (this.#info) {
        // Before any install: the process may end before it can write.
        keepChanges(this.#info);
        this.autoInstallIfIdle();
      }
    } catch (cause) {
      this.#history.failures += 1;
      this.#info = null;
      this.#phase = 'idle';
      if (!silent) this.#message = errorMessage(cause);
    }
  };

  /**
   * The startup check, once: after the schedule's fallback (no first
   * snapshot in time) or any other check it sends nothing.
   */
  checkAtStartup = () => {
    if (this.#history.attemptedAt === null) void this.check(true);
  };

  /*
   * Scheduled checks pause while an update is known: its banner stays, an
   * install error stays readable, and the native side keeps the candidate,
   * which every check drops first. A manual check still replaces it, and the
   * updated app looks for anything newer at its next start.
   */
  checkIfDue = () => {
    if (!this.#info && checkDue(this.#history, Date.now()))
      void this.check(true);
  };

  checkIfStale = () => {
    if (!this.#info && checkDueOnShow(this.#history, Date.now()))
      void this.check(true);
  };

  retryIfFailed = () => {
    if (!this.#info && retryDueOnline(this.#history, Date.now()))
      void this.check(true);
  };

  /**
   * Offers a background find to the shell's automatic install (ADR-0020).
   * `deferred` (not idle) keeps it for the next tick or the next hide; a
   * decline or a failure ends it for this version and session — the banner
   * and „Installieren“ stay, a failure with its message.
   */
  autoInstallIfIdle = () => {
    const { on, dialogOpen } = this.#auto();
    const version = this.#info?.version ?? null;
    const due = autoInstallDue({
      on,
      version,
      foundBy: this.#foundBy,
      phase: this.#phase,
      declined: this.#declined,
    });
    if (!this.#enabled || !due || this.#installing || !version) return;
    void this.#autoInstall(version, dialogOpen);
  };

  async #autoInstall(version: string, dialogOpen: boolean) {
    this.#installing = true;
    this.#progress = { downloaded: 0, total: null, stage: 'downloading' };
    // The phase stays `available` until the first progress message: an
    // answer of `deferred` changes nothing on screen.
    const onProgress = channel<DownloadProgress>(this.#follow);
    let outcome: AutoInstall | null = null;
    try {
      outcome = await call('auto_install_update', { dialogOpen, onProgress });
    } catch (cause) {
      this.#declined = version;
      this.#message = errorMessage(cause);
    } finally {
      this.#installing = false;
    }
    if (outcome === 'started') {
      this.#phase = 'installing';
      return;
    }
    if (outcome !== 'deferred') this.#declined = version;
    if (this.#info?.version === version) this.#phase = 'available';
  }

  /** Stages only move forward, and only while an install call runs. */
  #follow = (progress: DownloadProgress) => {
    if (!this.#installing) return;
    const current = INSTALL_PHASES.indexOf(this.#phase);
    if (current >= 0 && INSTALL_PHASES.indexOf(progress.stage) < current)
      return;
    this.#phase = progress.stage;
    if (progress.stage === 'downloading') this.#progress = progress;
  };

  /**
   * Downloads, verifies and starts the installer in one native call; on
   * success Traygent exits and the installer restarts it. A failure returns
   * to `available` with its message, so the same button retries.
   */
  install = async () => {
    if (!this.#enabled || this.#busy || this.#installing || !this.#info) return;
    this.#phase = 'downloading';
    this.#message = '';
    this.#progress = { downloaded: 0, total: null, stage: 'downloading' };
    this.#installing = true;
    const onProgress = channel<DownloadProgress>(this.#follow);
    try {
      await call('install_update', { onProgress });
      this.#phase = 'installing';
    } catch (cause) {
      this.#phase = 'available';
      this.#message = errorMessage(cause);
    } finally {
      this.#installing = false;
    }
  };
}
