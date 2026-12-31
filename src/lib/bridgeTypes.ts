// The bridge contract: what the native shell and the browser demo both serve.
import type {
  ProjectMoved,
  MovePlan,
  MoveProgress,
  DevDrives,
  MoveLeftover,
  MoveTarget,
  NewDevDrive,
} from './devDriveTypes';
import type { AgentQuota } from './quotaTypes';
import type {
  AgentId,
  EnvId,
  AppSettings,
  CloudStart,
  CodexCloudEnvironment,
  LaunchOptions,
  LaunchOutcome,
  LaunchRequest,
  LocalAccounts,
  RecentSession,
  Snapshot,
} from './types';

/** „Bearbeiten …“ of a recent, after its id (`Bridge.updateRecent`). */
export type RecentEdit = [
  agent: AgentId,
  env: EnvId,
  options: LaunchOptions,
  ports: string[],
  profile: string | undefined,
  keepAgentModel: boolean,
  dockerSocket: boolean,
  /**
   * Prompt and Codex environment of a Cloud row. Absent, a Cloud row keeps
   * its stored inputs, reduced to what the new agent takes; ignored elsewhere.
   */
  cloud?: CloudStart | undefined,
];

/** The domain commands both the native shell and the demo serve. */
export interface Bridge {
  /** The current snapshot (cached detection natively). */
  snapshot(): Promise<Snapshot>;
  getAgentQuota(
    agent: AgentId,
    profile: string,
    env: EnvId,
  ): Promise<AgentQuota>;
  /**
   * Starts a detection; resolves at once with `detecting: true`. The finished
   * snapshot arrives through `observe`.
   */
  refreshDetection(): Promise<Snapshot>;
  /** Stores the whole settings object; rejects with a message in the app language. */
  saveSettings(settings: AppSettings): Promise<Snapshot>;
  launchSession(request: LaunchRequest): Promise<LaunchOutcome>;
  /**
   * The folder on another machine this start needs the user's yes for, else
   * `null`; without it `launchSession` refuses.
   */
  networkFolder(request: LaunchRequest): Promise<string | null>;
  /** The user's yes to that folder; it holds for every later start. */
  confirmNetworkFolder(folder: string): Promise<void>;
  removeRecent(id: string): Promise<Snapshot>;
  restoreRecent(recent: RecentSession): Promise<Snapshot>;
  /**
   * Stores new options, ports, profile (`undefined` for „Standard“),
   * „Modell & Denken“ mode, Docker socket and (a Cloud row) prompt and
   * environment on a recent; rejects with a message in the app language.
   */
  updateRecent(id: string, ...edit: RecentEdit): Promise<Snapshot>;
  /**
   * „Environments abrufen“: the Codex Cloud environments to merge into the
   * staged `settings.codexCloud`; stores nothing, rejects with a message in
   * the app language.
   */
  codexCloudEnvironments(): Promise<CodexCloudEnvironment[]>;
  /** A folder dialog; `null` when cancelled. */
  pickFolder(initial: string | null): Promise<string | null>;
  installAgent(agent: AgentId): Promise<void>;
  openFolder(path: string): Promise<void>;
  /** Verifies and vaults a personal access token; rejects with a message in the app language. */
  githubConnectToken(token: string): Promise<Snapshot>;
  /** The local gh sign-ins; reads no token. */
  githubLocalAccounts(): Promise<LocalAccounts>;
  /** Imports that gh sign-in's token after the user's explicit „Übernehmen“. */
  githubImportLocal(login: string): Promise<Snapshot>;
  githubDisconnect(): Promise<Snapshot>;
  /**
   * Reads the listing again; resolves at once with `github.loading: true`,
   * the finished listing arrives through `observe`.
   */
  githubRefreshRepos(): Promise<Snapshot>;
  /**
   * Starts an agent CLI update run; resolves at once with
   * `agentUpdatesRunning: true` and no agent `running` yet. Each agent's
   * `running` and result, one after the other, arrive through `observe`.
   * Rejects with a message in the app language while a run is in progress, while the
   * agents are still being detected, or without a ready local CLI.
   */
  updateAgents(): Promise<Snapshot>;
  /** Syncs every profile now; rejects with a message in the app language. */
  syncProfiles(): Promise<Snapshot>;
  /**
   * Signs one profile in: hidden it resolves when done, at the log level
   * „Debug“ once the terminal opened; rejects with a message in the app language.
   */
  profileLogin(agent: AgentId, profile: string): Promise<Snapshot>;
  /** Ends the profile's running hidden sign-in; false when none ran. */
  cancelProfileLogin(agent: AgentId, profile: string): Promise<boolean>;
  /**
   * Shows the local log's folder (#109); the browser demo writes no log and
   * resolves without a window.
   */
  openLogFolder(): Promise<void>;
  /** The Dev Drives of this PC; `location` as the folder of a new one's file. */
  devDrives(location: string | null): Promise<DevDrives>;
  /** Natively Windows asks for administrator rights first. */
  createDevDrive(request: NewDevDrive): Promise<DevDrives>;
  /** Whether the project has to move first; changes nothing. */
  movePlan(target: MoveTarget): Promise<MovePlan>;
  /** Moves the project; `null` when `cancelMove` stopped it. */
  moveProject(
    target: MoveTarget,
    onProgress: (progress: MoveProgress) => void,
  ): Promise<ProjectMoved | null>;
  cancelMove(): Promise<void>;
  /** What moves that were killed left behind; changes no folder. */
  moveLeftovers(): Promise<MoveLeftover[]>;
  /** Gives an `original` its name back; never in the place of anything. */
  restoreLeftover(folder: string): Promise<void>;
  /** Opens the folder a leftover lies in. */
  showLeftover(folder: string): Promise<void>;
}

/** Pushed snapshots, e.g. a finished detection; resolves to the unsubscribe. */
export type ObserveSnapshots = (
  callback: (snapshot: Snapshot) => void,
) => Promise<() => void>;
