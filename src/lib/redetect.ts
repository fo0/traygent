/*
 * Detection by itself when the panel is shown and still waits for something:
 * a Docker that was not up yet (Traygent often starts before Docker Desktop)
 * or an agent CLI whose install terminal the panel opened. Everything else
 * waits for the refresh button.
 */
import { agentStatus, envStatus } from './agents';
import type { AgentId, Snapshot } from './types';
import type { PageEvents } from './updateSchedule';

/** The least pause after a finished or requested detection. */
export const REDETECT_AFTER = 30_000;

/** Docker is installed but not usable, and the composer or a row needs it. */
function waitsForDocker(snapshot: Snapshot) {
  const state = envStatus(snapshot, 'docker')?.state;
  return (
    (state === 'stopped' || state === 'unavailable') &&
    (snapshot.settings.environments.includes('docker') ||
      snapshot.recents.some((recent) => recent.env === 'docker'))
  );
}

export interface RedetectionDeps {
  /** Starts a detection; its result follows as a pushed snapshot. */
  detect: () => Promise<Snapshot>;
  accept: (value: Snapshot) => void;
  current: () => Snapshot | null;
  /** The user's own refresh is being requested. */
  refreshing: () => boolean;
}

export class Redetection {
  /** Agents whose install terminal was opened since the app started. */
  readonly #installs = new Set<AgentId>();
  #deps: RedetectionDeps;
  #asking = false;
  #askedAt = 0;

  constructor(deps: RedetectionDeps) {
    this.#deps = deps;
  }

  /** The install terminal of `agent` opened: its CLI may be there later. */
  awaitInstall(agent: AgentId) {
    this.#installs.add(agent);
  }

  #due(snapshot: Snapshot, now: number) {
    // An agent update replaces CLIs and is followed by a detection anyway.
    if (snapshot.detecting || snapshot.agentUpdatesRunning) return false;
    if (!snapshot.checkedAt) return false;
    const last = Math.max(Date.parse(snapshot.checkedAt), this.#askedAt);
    // A clock set back counts as due.
    if (now >= last && now - last < REDETECT_AFTER) return false;
    return (
      waitsForDocker(snapshot) ||
      [...this.#installs].some(
        (agent) => agentStatus(snapshot, agent, 'local')?.state !== 'ready',
      )
    );
  }

  /** The panel was shown: detects again, without a notice, when that is due. */
  async check(now = Date.now()) {
    const { current, refreshing, detect, accept } = this.#deps;
    const snapshot = current();
    if (!snapshot || this.#asking || refreshing()) return;
    if (!this.#due(snapshot, now)) return;
    this.#asking = true;
    this.#askedAt = now;
    try {
      accept(await detect());
    } catch {
      // Nobody asked for it: the next time the panel is shown tries again.
    } finally {
      this.#asking = false;
    }
  }
}

/** Runs `check` whenever the panel is shown or focused; returns the cleanup. */
export function redetectOnShow(
  check: () => void,
  page: PageEvents = { document, window },
) {
  const shown = () => {
    if (page.document.visibilityState === 'visible') check();
  };
  page.document.addEventListener('visibilitychange', shown);
  page.window.addEventListener('focus', shown);
  return () => {
    page.document.removeEventListener('visibilitychange', shown);
    page.window.removeEventListener('focus', shown);
  };
}
