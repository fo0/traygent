import type { SettingsTab } from './settingsTabs';
import type { AgentId, RecentSession, RepoRef } from './types';

export type ModalKind = 'settings' | 'recent' | 'devDrive' | 'network';

/** What the dialog that moves projects is asked for (ADR-0023, ADR-0024). */
export interface DevDriveFlow {
  /** The project to move; without one the dialog only creates a drive. */
  project?: { folder: string; repo?: RepoRef | undefined };
  /** The drive a start already chose; else the dialog asks. */
  drive?: string;
  /** It goes into WSL instead (ADR-0024). */
  wsl?: boolean;
  /** The session starts once the project has moved. */
  start?: boolean;
  /** The row whose menu asked. */
  recent?: RecentSession;
}

/**
 * Which dialog is open and where focus returns afterwards. Dialogs own only
 * their form state; running operations live in the Panel and outlive them.
 */
export class Modals {
  kind = $state<ModalKind | null>(null);
  /** The settings tab shown now or last; the dialog writes it back. */
  settingsTab = $state<SettingsTab>('agents');
  /** The agent the „Agenten“ tab opens at, e.g. the one to install. */
  settingsAgent = $state<AgentId | null>(null);
  /** Opened by an „Installieren …“: the dialog closes once the install started. */
  installFlow = $state(false);
  /** The id of the „Workspaces“ entry „Bearbeiten …“ opened. */
  recentId = $state<string | null>(null);
  /** What the dialog of Dev Drives and moves does. */
  devDrive = $state.raw<DevDriveFlow>({});
  /** The folder on another machine a start asks about. */
  networkFolder = $state('');
  #answer: ((yes: boolean) => void) | undefined;
  #settle: ((result: string | null) => void) | undefined;
  /** Element that opened the first of possibly chained dialogs. */
  opener: HTMLElement | null = null;

  returnFocus = () => this.opener;
  close = () => {
    this.kind = null;
  };
  /** Opens or replaces the dialog; a replacement keeps the first opener. */
  show = (kind: ModalKind) => {
    if (!this.kind)
      this.opener =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null;
    this.kind = kind;
  };
  /** The gear and Ctrl+, name no tab: the one shown last opens again. */
  openSettings = (
    tab: SettingsTab = this.settingsTab,
    agent: AgentId | null = null,
  ) => {
    this.settingsTab = tab;
    this.settingsAgent = agent;
    this.installFlow = false;
    this.show('settings');
  };
  /** „Bearbeiten …“ of a „Workspaces“ row. */
  openRecent = (id: string) => {
    this.recentId = id;
    this.show('recent');
  };
  /**
   * The dialog of Dev Drives and moves; resolves once it closed with the project's new
   * folder or the new drive's letter, null when nothing came of it.
   */
  openDevDrive = (flow: DevDriveFlow) => {
    // It may come late, after a lookup: a dialog opened since keeps its place.
    if (this.kind) return Promise.resolve(null);
    this.devDrive = flow;
    this.show('devDrive');
    return new Promise<string | null>((resolve) => (this.#settle = resolve));
  };
  /** Closes it with its result. */
  closeDevDrive = (result: string | null) => {
    const settle = this.#settle;
    this.#settle = undefined;
    this.close();
    settle?.(result);
  };
  /** Asks before a start signs in on another machine (#23); true for a yes. */
  askNetworkFolder = (folder: string) => {
    // As above: the start gives way to a dialog opened since.
    if (this.kind) return Promise.resolve(false);
    this.networkFolder = folder;
    this.show('network');
    return new Promise<boolean>((resolve) => (this.#answer = resolve));
  };
  answerNetworkFolder = (yes: boolean) => {
    const answer = this.#answer;
    this.#answer = undefined;
    this.close();
    answer?.(yes);
  };
  /** „Installieren …“ of the composer or a row: Agenten at that agent. */
  openInstall = (agent: AgentId) => {
    this.openSettings('agents', agent);
    this.installFlow = true;
  };
}
