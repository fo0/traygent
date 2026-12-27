import { AgentQuotas } from './agentQuotas.svelte';
import type { NoticeTone } from './StatusBanners.svelte';
import type { Bridge, ObserveSnapshots, RecentEdit } from './bridgeTypes';
import { DevDriveActions } from './devDriveActions.svelte';
import { errorMessage } from './format';
import { GithubActions } from './githubActions.svelte';
import { setLang, t } from './i18n';
import {
  installNote,
  LAUNCH_NOTICE,
  Notices,
  type NoticeText,
  PANEL_NOTICE,
  startedNotice,
} from './notices.svelte';
import { ProfileActions } from './profileActions.svelte';
import { RecentActions, type RunningStart } from './recentActions';
import { Redetection } from './redetect';
import type {
  AgentId,
  AppSettings,
  LaunchRequest,
  RecentSession,
  Snapshot,
} from './types';

export interface PanelDeps {
  bridge: Bridge;
  native: boolean;
  observe: ObserveSnapshots;
  /** Asks before a start signs in on another machine; true for a yes. */
  askNetworkFolder: (folder: string) => Promise<boolean>;
}

export {
  installNote,
  LAUNCH_NOTICE,
  UNDO_TIMEOUT,
  undoNotice,
} from './notices.svelte';

/**
 * Panel data and every mutation. Dialogs keep only their form state, so
 * closing one never drops a running operation's result or busy state.
 */
export class Panel {
  // Snapshots are replaced wholesale, never mutated: no deep proxy needed.
  snapshot = $state.raw<Snapshot | null>(null);
  error = $state('');
  refreshing = $state(false);
  launching = $state(false);

  readonly native: boolean;
  readonly quotas: AgentQuotas;
  readonly notices = new Notices();
  /** Settings → GitHub and the listing refresh. */
  readonly github: GithubActions;
  /** Settings → Agenten → „Profile“: sync and sign-in. */
  readonly profiles: ProfileActions;
  /** Dev Drives and WSL: which there are, creating one, moving a project there. */
  readonly devDrives: DevDriveActions;
  /** Detects again when the panel is shown and still waits for something. */
  readonly redetection: Redetection;
  /** Removing and editing a „Workspaces“ row, with „Rückgängig“. */
  readonly #recents: RecentActions;
  #starting: RunningStart | null = null;
  #bridge: Bridge;
  #observe: ObserveSnapshots;
  #askNetworkFolder: PanelDeps['askNetworkFolder'];
  /** Bumped by every load, refresh and cleanup; their stale answers are dropped. */
  #epoch = 0;
  /**
   * The revision a refresh answered with: the first finished snapshot newer
   * than it announces the detection. Null when nothing waits.
   */
  #announceAfter: number | null = null;

  constructor({ bridge, native, observe, askNetworkFolder }: PanelDeps) {
    this.#bridge = bridge;
    this.quotas = new AgentQuotas(bridge.getAgentQuota);
    this.native = native;
    this.#observe = observe;
    this.#askNetworkFolder = askNetworkFolder;
    this.github = new GithubActions({
      bridge,
      notices: this.notices,
      accept: (value) => this.accept(value),
      current: () => this.snapshot,
    });
    this.#recents = new RecentActions({
      bridge,
      notices: this.notices,
      accept: (value) => this.accept(value),
      current: () => this.snapshot,
      starting: () => this.#starting,
    });
    this.profiles = new ProfileActions({
      bridge,
      accept: (value) => this.accept(value),
      saveSettings: (value) => this.saveSettings(value),
      current: () => this.snapshot,
    });
    this.devDrives = new DevDriveActions({
      bridge,
      notices: this.notices,
      accept: (value) => this.accept(value),
      onMoved: ({ from }) => this.#recents.forget(from),
    });
    this.redetection = new Redetection({
      detect: bridge.refreshDetection,
      accept: (value) => this.accept(value),
      current: () => this.snapshot,
      refreshing: () => this.refreshing,
    });
  }

  /** Native is never labelled demo, not even before its first snapshot. */
  get demo() {
    return this.snapshot ? this.snapshot.demo : !this.native;
  }

  /** True while a detection runs natively or in the demo. */
  get detecting() {
    return !!this.snapshot?.detecting;
  }

  /**
   * The one general notice; operations with results of their own use own keys.
   * A panel text is passed as a function, so it follows a language switch.
   */
  showNotice(text: NoticeText, tone: NoticeTone = 'subtle') {
    this.notices.say(PANEL_NOTICE, text, tone);
  }

  /**
   * Shows `value` unless it is older than the shown snapshot (an equal
   * revision is shown): answers and pushes may arrive in any order. True when
   * shown.
   */
  accept(value: Snapshot): boolean {
    if (this.snapshot && value.revision < this.snapshot.revision) return false;
    this.snapshot = value;
    // Rust resolved the language; every text built through `t()` follows.
    setLang(value.language);
    this.#announceIfDone();
    return true;
  }

  /** Announces the refresh once a finished snapshot newer than its answer is shown. */
  #announceIfDone() {
    const after = this.#announceAfter;
    const value = this.snapshot;
    if (after === null || !value || value.detecting || value.revision <= after)
      return;
    this.#announceAfter = null;
    const { demo } = value;
    this.showNotice(() =>
      demo
        ? t().dashboard.notices.refreshedDemo
        : t().dashboard.notices.refreshed,
    );
  }

  /** Loads the first snapshot and follows pushed ones; returns the cleanup. */
  load(onLoaded?: () => void) {
    const ticket = ++this.#epoch;
    this.#bridge
      .snapshot()
      .then((value) => {
        if (ticket !== this.#epoch) return;
        this.accept(value);
        onLoaded?.();
      })
      .catch((cause) => {
        if (ticket === this.#epoch) this.error = errorMessage(cause);
      });
    let disposed = false;
    let unsubscribe: (() => void) | undefined;
    void this.#observe((value) => {
      if (!disposed) this.accept(value);
    }).then((stop) => {
      if (disposed) stop();
      else unsubscribe = stop;
    });
    return () => {
      disposed = true;
      unsubscribe?.();
      this.#epoch++;
      this.refreshing = false;
      this.#announceAfter = null;
    };
  }

  /**
   * Starts a detection. Natively it answers at once with `detecting: true`
   * and pushes the finished snapshot; the notice waits for a finished one
   * newer than that answer, which may also have arrived before it. An answer
   * without `detecting` started nothing (e.g. an aborted run) and announces
   * nothing. Resolves to null when the refresh failed or the panel was
   * cleaned up.
   */
  async refresh(): Promise<Snapshot | null> {
    if (this.refreshing) return null;
    const ticket = ++this.#epoch;
    this.refreshing = true;
    this.quotas.refresh(true);
    this.error = '';
    this.notices.clear(PANEL_NOTICE);
    this.#announceAfter = null;
    try {
      const value = await this.#bridge.refreshDetection();
      if (ticket !== this.#epoch) return null;
      this.accept(value);
      if (value.detecting) {
        this.#announceAfter = value.revision;
        this.#announceIfDone();
      }
      return value;
    } catch (cause) {
      if (ticket === this.#epoch) this.error = errorMessage(cause);
      return null;
    } finally {
      if (ticket === this.#epoch) this.refreshing = false;
    }
  }

  /** Starts a session; true when the terminal opened, also with a warning. */
  async launch(request: LaunchRequest): Promise<boolean> {
    if (this.launching) return false;
    this.launching = true;
    let settle = () => {};
    const settled = new Promise<void>((resolve) => (settle = resolve));
    this.#starting = { request, settled };
    this.notices.clear(LAUNCH_NOTICE);
    try {
      if (!(await this.#agreed(request))) return false;
      const outcome = await this.#bridge.launchSession(request);
      this.accept(outcome.snapshot);
      this.notices.show(startedNotice(outcome, request.agent));
      return true;
    } catch (cause) {
      this.notices.show({
        key: LAUNCH_NOTICE,
        text: errorMessage(cause),
        tone: 'danger',
      });
      return false;
    } finally {
      this.launching = false;
      this.#starting = null;
      settle();
    }
  }

  /**
   * Looking at a folder on another machine signs in there, so a start asks once
   * per folder (#23): a row's folder first, the Klon-Ordner when that is gone.
   */
  async #agreed(request: LaunchRequest): Promise<boolean> {
    if (request.env !== 'local') return true;
    for (;;) {
      const folder = await this.#bridge.networkFolder(request);
      if (!folder) return true;
      if (!(await this.#askNetworkFolder(folder))) return false;
      await this.#bridge.confirmNetworkFolder(folder);
    }
  }

  /** Removes a recent session and offers „Rückgängig“ for 8 s. */
  async removeRecent(recent: RecentSession) {
    await this.#recents.remove(recent);
  }

  /**
   * Ctrl+Z: runs the newest „Rückgängig“ of a removed or replaced row still
   * on screen; returns whether one was offered.
   */
  undoRemoval() {
    return this.#recents.undoNewest();
  }

  /**
   * „Bearbeiten …“ of a „Workspaces“ row; rejects with the message in the app language, so
   * the dialog stays open and shows it. A row it replaces gets „Rückgängig“.
   */
  async updateRecent(recent: RecentSession, ...edit: RecentEdit) {
    await this.#recents.update(recent, ...edit);
  }

  /** Saves the whole settings object; rejects with the app-language message. */
  async saveSettings(settings: AppSettings) {
    const next = await this.#bridge.saveSettings(settings);
    this.accept(next);
    return next;
  }

  /**
   * Starts an agent CLI update run; the results follow as pushed snapshots.
   * Rejects with the app-language message (e.g. a run is in progress).
   */
  async updateAgents() {
    this.accept(await this.#bridge.updateAgents());
  }

  /** The folder dialog; null when cancelled or failed (with a notice). */
  async pickFolder(initial: string | null): Promise<string | null> {
    try {
      return await this.#bridge.pickFolder(initial);
    } catch (cause) {
      this.showNotice(errorMessage(cause), 'danger');
      return null;
    }
  }

  /**
   * Opens the install terminal; rejects on failure. The install is still
   * running: the user refreshes (F5) once it is done, or the panel detects
   * again the next time it is shown (`redetect.ts`).
   */
  async installAgent(agent: AgentId) {
    await this.#bridge.installAgent(agent);
    this.redetection.awaitInstall(agent);
  }

  /** The short notice after an install flow closed its dialog. */
  announceInstall() {
    const { demo } = this;
    this.showNotice(() => installNote(demo));
  }

  async openFolder(path: string) {
    try {
      await this.#bridge.openFolder(path);
    } catch (cause) {
      this.showNotice(errorMessage(cause), 'danger');
    }
  }

  /** „Pfad kopieren“ of a „Workspaces“ row: the folder path on the clipboard. */
  async copyFolder(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      this.showNotice(() => t().dashboard.notices.pathCopied);
    } catch {
      this.showNotice(() => t().dashboard.notices.pathFailed, 'danger');
    }
  }
}
