import { Channel, invoke } from '@tauri-apps/api/core';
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
  AutoInstall,
  CloudStart,
  CodexCloudEnvironment,
  DownloadProgress,
  LaunchOptions,
  LaunchOutcome,
  LocalAccounts,
  LaunchRequest,
  RecentSession,
  Snapshot,
  StartupStatus,
  UpdateInfo,
} from './types';

/**
 * Every command the native shell registers in `generate_handler!`
 * (src-tauri/src/desktop.rs), with its camelCase arguments and its result.
 * `args: undefined` means the command takes none; a Rust `Result<(), String>`
 * resolves as `void` and every `Err` rejects with its message in the app language.
 * A new command goes here, into `REGISTERED` and into `generate_handler!`;
 * the contract test keeps the three in step.
 */
export interface Commands {
  snapshot: { args: undefined; result: Snapshot };
  get_agent_quota: {
    args: { agent: AgentId; profile: string; env: EnvId };
    result: AgentQuota;
  };
  /**
   * Starts a new detection and resolves at once with `detecting: true`; the
   * finished snapshot follows as the `traygent:snapshot` event.
   */
  refresh_detection: { args: undefined; result: Snapshot };
  /** Validates and stores the whole settings object; invalid → `Err` in the app language. */
  save_settings: { args: { settings: AppSettings }; result: Snapshot };
  /** Validates, opens the terminal and records the recent session. */
  launch_session: { args: { request: LaunchRequest }; result: LaunchOutcome };
  /** The folder on another machine to ask about before that start, else `null`. */
  network_folder: { args: { request: LaunchRequest }; result: string | null };
  confirm_network_folder: { args: { folder: string }; result: void };
  remove_recent: { args: { id: string }; result: Snapshot };
  /** The undo of `remove_recent`: puts the removed entry back. */
  restore_recent: { args: { recent: RecentSession }; result: Snapshot };
  /**
   * „Bearbeiten …“: the agent, environment, options, ports, profile,
   * „Modell & Denken“ mode, Docker socket and (a Cloud row) prompt and
   * environment the next restart sends.
   */
  update_recent: {
    args: {
      id: string;
      agent: AgentId;
      env: EnvId;
      options: LaunchOptions;
      ports: string[];
      /** `null` (or `default`) for „Standard“. */
      profile: string | null;
      keepAgentModel: boolean;
      /** Ignored (stored false) outside Docker. */
      dockerSocket: boolean;
      /** A Cloud row's prompt and environment; `null` keeps the stored ones. */
      cloud: CloudStart | null;
    };
    result: Snapshot;
  };
  /**
   * „Environments abrufen“ (ADR-0018): the Codex Cloud environments of the
   * Codex CLI's sign-in, validated; writes nothing. Refused unless the saved
   * `settings.environments` contain `cloud`; rejects with a message in the app language.
   */
  codex_cloud_environments: {
    args: undefined;
    result: CodexCloudEnvironment[];
  };
  /** Native folder dialog; `null` when cancelled. */
  pick_folder: { args: { initial: string | null }; result: string | null };
  /** Opens a terminal that runs the catalog install command. */
  install_agent: { args: { agent: AgentId }; result: void };
  /** Opens the folder in Explorer. */
  open_folder: { args: { path: string }; result: void };
  /** Verifies the token against `/user`, vaults it and lists the repositories. */
  github_connect_token: { args: { token: string }; result: Snapshot };
  /** The local gh sign-ins for github.com; reads no token. */
  github_local_accounts: { args: undefined; result: LocalAccounts };
  /** Explicit consent: imports that gh sign-in's token, as above. */
  github_import_local: { args: { login: string }; result: Snapshot };
  /** Forgets the account and removes its token from the vault. */
  github_disconnect: { args: undefined; result: Snapshot };
  /**
   * Reads the listing again; resolves with `github.loading: true`, the
   * finished listing follows as the `traygent:snapshot` event.
   */
  github_refresh_repos: { args: undefined; result: Snapshot };
  /**
   * Starts an update run over the ready local agent CLIs now, whatever the
   * setting; resolves at once with `agentUpdatesRunning: true` and no agent
   * `running` yet. The agents follow one after the other (`running`, then
   * the result), each change a `traygent:snapshot` event. Rejects with a
   * message in the app language while a run is in progress, while the agents are still
   * being detected, or without a ready local CLI.
   */
  update_agents: { args: undefined; result: Snapshot };
  /**
   * Copies everything but the sign-in from the agent's own folder into each
   * profile now; the answer carries every profile's `syncedAt` / `syncError`.
   */
  sync_profiles: { args: undefined; result: Snapshot };
  /**
   * Signs the profile in (`default` included, #41). Log level „Info“: hidden;
   * resolves when the sign-in ended with exit code 0, with the statuses read
   * anew, or rejects with „Anmeldung fehlgeschlagen.“ (also after exit
   * code 0 when the profile still reads signed out), „Anmeldung
   * abgelaufen.“ (5 minutes) or „Anmeldung abgebrochen.“ (see
   * `cancel_profile_login`); a second one for the same profile is refused
   * while one runs. Log level „Debug“: resolves with the current snapshot once the
   * visible terminal opened; a changed sign-in follows as the
   * `traygent:snapshot` event (watched for up to 10 minutes).
   */
  profile_login: {
    args: { agent: AgentId; profile: string };
    result: Snapshot;
  };
  /**
   * Ends the profile's running hidden sign-in — the only kind with a cancel;
   * a visible one (log level „Debug“) has none. False when none is registered (it
   * already ended, has not reached Rust yet, or is visible).
   */
  cancel_profile_login: {
    args: { agent: AgentId; profile: string };
    result: boolean;
  };
  autostart_status: { args: undefined; result: StartupStatus };
  set_autostart: { args: { enabled: boolean }; result: StartupStatus };
  open_startup_settings: { args: undefined; result: void };
  /** `null` when the installed version is current. */
  check_update: { args: undefined; result: UpdateInfo | null };
  /** Downloads, verifies and starts the checked update; Traygent then exits and restarts. */
  install_update: {
    args: { onProgress: Channel<DownloadProgress> };
    result: void;
  };
  /**
   * The automatic install of a checked update (ADR-0020): only with the
   * setting on, a never attempted version and an idle app — `dialogOpen` is
   * the panel's part of that; then the same download and check as
   * `install_update`, a silent installer and a restart into the tray.
   */
  auto_install_update: {
    args: { dialogOpen: boolean; onProgress: Channel<DownloadProgress> };
    result: AutoInstall;
  };
  /**
   * Creates the local log's folder if missing and shows it in Explorer
   * (#109); rejects with „Log-Ordner konnte nicht geöffnet werden.“
   */
  open_log_folder: { args: undefined; result: void };
  /**
   * The Dev Drives of this PC and what a new one could be (ADR-0023);
   * `location` is the folder chosen for its file, `null` for the default.
   */
  dev_drives: { args: { location: string | null }; result: DevDrives };
  /** Creates one after Windows asked for administrator rights. */
  create_dev_drive: { args: { request: NewDevDrive }; result: DevDrives };
  /** Whether the project has to move, and where to; changes nothing. */
  move_plan: { args: { target: MoveTarget }; result: MovePlan };
  /** Moves the project; `null` when `cancel_move` stopped it. */
  move_project: {
    args: { target: MoveTarget; onProgress: Channel<MoveProgress> };
    result: ProjectMoved | null;
  };
  /** Stops a move while it still copies: the project stays where it is. */
  cancel_move: { args: undefined; result: void };
  /** The folders killed moves left behind (ADR-0025); changes none of them. */
  move_leftovers: { args: undefined; result: MoveLeftover[] };
  /** Gives the project in `folder` its name back, unless something has it. */
  restore_leftover: { args: { folder: string }; result: void };
  /** Opens the folder the leftover `folder` lies in. */
  show_leftover: { args: { folder: string }; result: void };
  /** Hides the tray panel: the shell's dismissal, and Escape on the dashboard. */
  hide_panel: { args: undefined; result: void };
}

export type Command = keyof Commands;
type Args<K extends Command> = Commands[K]['args'];

/** Runtime list of the map's keys; the record type keeps it exhaustive and exact. */
const REGISTERED: Record<Command, true> = {
  snapshot: true,
  get_agent_quota: true,
  refresh_detection: true,
  save_settings: true,
  launch_session: true,
  network_folder: true,
  confirm_network_folder: true,
  remove_recent: true,
  restore_recent: true,
  update_recent: true,
  codex_cloud_environments: true,
  pick_folder: true,
  install_agent: true,
  open_folder: true,
  github_connect_token: true,
  github_local_accounts: true,
  github_import_local: true,
  github_disconnect: true,
  github_refresh_repos: true,
  update_agents: true,
  sync_profiles: true,
  profile_login: true,
  cancel_profile_login: true,
  autostart_status: true,
  set_autostart: true,
  open_startup_settings: true,
  check_update: true,
  install_update: true,
  auto_install_update: true,
  open_log_folder: true,
  dev_drives: true,
  create_dev_drive: true,
  move_plan: true,
  move_project: true,
  cancel_move: true,
  move_leftovers: true,
  restore_leftover: true,
  show_leftover: true,
  hide_panel: true,
};
export const COMMAND_NAMES: readonly string[] = Object.keys(REGISTERED);

/** The only way the panel reaches the native shell: one typed Tauri command. */
export function call<K extends Command>(
  command: K,
  ...[args]: Args<K> extends undefined ? [] : [args: Args<K>]
): Promise<Commands[K]['result']> {
  return invoke<Commands[K]['result']>(command, args);
}

/** A channel for a command's streamed messages, e.g. `install_update` progress. */
export function channel<T>(onMessage: (message: T) => void): Channel<T> {
  return new Channel<T>(onMessage);
}
