/**
 * The IPC data model, mirrored by src-tauri/src/models.rs (camelCase JSON).
 * This file is the contract: the Rust side mirrors it field by field, the
 * golden fixture `fixtures/snapshot.default.json` (written by a Rust test)
 * must satisfy `Snapshot`. Product rules: docs/SPEC.md. The agent-update,
 * cloud, GitHub, profile, settings and desktop-shell groups live in sibling
 * modules
 * and are re-exported here.
 */
import type { AgentUpdateStatus } from './agentUpdateTypes';
import type { CloudStart } from './cloudTypes';
import type { GithubState } from './githubTypes';
import type { ProfileStatus } from './profileTypes';
import type { AppSettings, Lang, PortPreset } from './settingsTypes';

export type * from './agentUpdateTypes';
export type * from './cloudTypes';
export type * from './githubTypes';
export type * from './profileTypes';
export type * from './quotaTypes';
export type * from './settingsTypes';
export type * from './shellTypes';

/** The coding agents Traygent starts. */
export type AgentId = 'claude' | 'opencode' | 'codex' | 'antigravity';
/**
 * Where a session runs; `wsl` is reserved and never ready yet, `cloud` runs
 * at the agent's provider through the host CLI (ADR-0018).
 */
export type EnvId = 'local' | 'docker' | 'wsl' | 'cloud';
/** Unified permission mode; every agent maps it to its own flags. */
export type PermissionId = 'ask' | 'auto' | 'bypass';
/** Per start only, never a default. */
export type SessionMode = 'new' | 'continue' | 'resume';
/** The window a session opens in. */
export type TerminalId = 'windowsTerminal' | 'console';
/** Result of a probe. */
export type ProbeState =
  'ready' | 'missing' | 'stopped' | 'unavailable' | 'unknown';

/** One selectable value; `id` `default` sends no flag. */
export interface Choice {
  id: string;
  label: string;
  hint?: string;
  efforts?: string[];
}

export interface PermissionChoice {
  id: PermissionId;
  label: string;
  hint: string;
  /** Skips every prompt; the panel shows it in the warning colour. */
  danger: boolean;
}

export interface InstallInfo {
  /** Best-practice PowerShell one-liner, shown and copyable. */
  command: string;
  docsUrl: string;
  /** Update command, when the agent has one. */
  update?: string;
  /** Prerequisite shown next to the command, e.g. „Node.js 20+“. */
  requires?: string;
}

/** Static per-agent capabilities, sent by Rust so the panel renders generically. */
export interface AgentCatalogEntry {
  id: AgentId;
  label: string;
  /** First entry is `default` (no model flag). */
  models: Choice[];
  /** Any model string is allowed besides the listed ones. */
  freeModel: boolean;
  /** `[]` = no thinking level; `default` sends no flag. */
  efforts: Choice[];
  permissions: PermissionChoice[];
  /** Supported session modes; always contains `new`. */
  sessions: SessionMode[];
  /** Environments it can run in. */
  environments: EnvId[];
  install: InstallInfo;
  /** Whether it has profiles (`settings.profiles`): Claude Code only. */
  profiles: boolean;
}

/** What a start uses; agent defaults and recent sessions store this. */
export interface LaunchOptions {
  model: string;
  effort: string;
  permission: PermissionId;
  /** `''` = none; split on whitespace, validated, each part one literal. */
  extraArgs: string;
}

/** A GitHub repository, `github.com/<owner>/<name>` (docs/adr/0005). */
export interface RepoRef {
  /** 1–39 of `A-Z a-z 0-9 -`, no leading or trailing `-`. */
  owner: string;
  /** 1–100 of `A-Z a-z 0-9 . _ -`, not `.`/`..`, without a `.git` suffix. */
  name: string;
}

export interface LaunchRequest {
  agent: AgentId;
  env: EnvId;
  /**
   * Absolute Windows folder path. With `repo`: `''` derives
   * `<cloneRoot>\<owner>\<name>`; a folder (a recent's restart) is reused
   * while it exists, else derived as with `''`.
   */
  folder: string;
  /**
   * Start in this repository: an existing clone folder is reused, otherwise
   * the session script clones it first.
   */
  repo?: RepoRef;
  options: LaunchOptions;
  session: SessionMode;
  /**
   * Published ports for a Docker session (`docker run -p`), normalized specs
   * like `127.0.0.1:3000:3000`; always `[]` for any other environment.
   * Port spec rules: docs/SPEC.md → Ports.
   */
  ports: string[];
  /**
   * A workspace row's start of a recent set to „Agent“ (#43): no model or
   * effort flags. Omitted (false) by the composer.
   */
  keepAgentModel?: boolean;
  /**
   * Mount the host Docker socket (docs/SPEC.md → Docker socket); Docker
   * only, ignored elsewhere. The composer sends `settings.docker.socket`, a
   * workspace row its stored value; omitted (false) when off.
   */
  dockerSocket?: boolean;
  /**
   * The selected profile for local and Docker starts and Claude Code's cloud
   * start; omit for `default`.
   */
  profile?: string;
  /**
   * Prompt and Codex environment of a cloud start (ADR-0018); Cloud only,
   * ignored elsewhere and omitted there.
   */
  cloud?: CloudStart;
  /**
   * The letter of the Dev Drive the user chose for this start (ADR-0023);
   * Local only. A repository is cloned there; a folder must already be on it.
   */
  devDrive?: string;
}

export interface RecentSession {
  /** Stable per (lowercased folder, agent, env). */
  id: string;
  agent: AgentId;
  env: EnvId;
  folder: string;
  /** The repository the folder was cloned from, when started from one. */
  repo?: RepoRef;
  options: LaunchOptions;
  /** The ports the last start published (Docker only, else `[]`). */
  ports: string[];
  /** RFC 3339. */
  lastStartedAt: string;
  starts: number;
  /** The profile it started with; absent for `default`. */
  profile?: string;
  /**
   * „Modell & Denken“ „Agent“ (#43): a row start sends no model or effort
   * and keeps the stored ones; only „Bearbeiten …“ changes it. Absent
   * (false) = Traygent sets them.
   */
  keepAgentModel?: boolean;
  /** The last start (or „Bearbeiten …“) passed the host Docker socket; Docker only. */
  dockerSocket?: boolean;
  /** Prompt and Codex environment the last cloud start used; Cloud only. */
  cloud?: CloudStart;
}

export interface AgentStatus {
  agent: AgentId;
  env: EnvId;
  state: ProbeState;
  version?: string;
  /** Resolved CLI path (local only), for the tooltip. */
  path?: string;
  /** Short note in the app language, e.g. “CLI is installed on the first start”. */
  detail?: string;
}

export interface EnvStatus {
  env: EnvId;
  state: ProbeState;
  version?: string;
  detail?: string;
}

/** Mirrors `Snapshot` in src-tauri/src/models.rs; replaced wholesale on every change. */
export interface Snapshot {
  /** Simulated browser-preview data; the native shell always sends false. */
  demo: boolean;
  /**
   * The effective language of `settings.language`, resolved in Rust
   * (ADR-0019): the panel shows its texts in it, and every text in this
   * snapshot is rendered in it.
   */
  language: Lang;
  settings: AppSettings;
  catalog: AgentCatalogEntry[];
  /** Port checkboxes for Docker sessions, in display order. */
  portPresets: PortPreset[];
  /** One per (agent, env) for `local` and `docker`. */
  agents: AgentStatus[];
  /**
   * `local` always ready, `docker` probed, `wsl` unavailable (soon); none
   * for `cloud`, whose readiness is the local CLI's.
   */
  environments: EnvStatus[];
  /** Newest first, at most 20. */
  recents: RecentSession[];
  /** The GitHub account and its repository listing. */
  github: GithubState;
  /** True while a detection runs; a `traygent:snapshot` event follows. */
  detecting: boolean;
  /**
   * Catalog order; only agents with an update run since app start, `[]`
   * before. A run takes the agents one after the other, each change pushed
   * as a `traygent:snapshot` event.
   */
  agentUpdates: AgentUpdateStatus[];
  /**
   * True while an agent update run is in progress, from `update_agents`
   * (before any agent turns `running`) until its last result.
   */
  agentUpdatesRunning: boolean;
  /**
   * Per agent with `profiles`: `default` („Standard“) first, then the
   * settings' order.
   */
  profiles: ProfileStatus[];
  /**
   * Increases with every native state change and every finished detection;
   * the panel drops a snapshot older than the one it shows. The demo counts
   * too.
   */
  revision: number;
  /**
   * Persistent warning in the app language, e.g. the state file is read-only (newer
   * version, unreadable) so settings and recent sessions are not saved.
   */
  notice?: string;
  /** RFC 3339 time of the last finished detection. */
  checkedAt?: string;
}

export interface LaunchOutcome {
  recent: RecentSession;
  snapshot: Snapshot;
  /** In the app language, not fatal: the session did start. */
  warning?: string;
}
