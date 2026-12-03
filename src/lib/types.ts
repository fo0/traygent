/**
 * The IPC data model, mirrored by src-tauri/src/models.rs (camelCase JSON).
 * This file is the contract: the Rust side mirrors it field by field, the
 * golden fixture `fixtures/snapshot.default.json` (written by a Rust test)
 * must satisfy `Snapshot`. Product rules: docs/SPEC.md. The agent-update,
 * GitHub, profile and desktop-shell groups live in sibling modules and are
 * re-exported here.
 */
import type { AgentUpdateStatus } from './agentUpdateTypes';
import type { GithubState } from './githubTypes';
import type { AgentProfile, ProfileShare, ProfileStatus } from './profileTypes';
import type { QuotaMetric } from './quotaTypes';

export type * from './agentUpdateTypes';
export type * from './githubTypes';
export type * from './profileTypes';
export type * from './quotaTypes';
export type * from './shellTypes';

/** The coding agents Traygent starts. */
export type AgentId = 'claude' | 'opencode' | 'codex';
/** Where a session runs; `wsl` is reserved and never ready yet. */
export type EnvId = 'local' | 'docker' | 'wsl';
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
  /** The selected profile for local or Docker starts; omit for `default`. */
  profile?: string;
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
}

export interface AgentStatus {
  agent: AgentId;
  env: EnvId;
  state: ProbeState;
  version?: string;
  /** Resolved CLI path (local only), for the tooltip. */
  path?: string;
  /** Short German note, e.g. „CLI wird beim ersten Start installiert“. */
  detail?: string;
}

export interface EnvStatus {
  env: EnvId;
  state: ProbeState;
  version?: string;
  detail?: string;
}

export interface DockerSettings {
  /** Base image per agent. */
  images: Record<AgentId, string>;
  /** Forward the connected Traygent GitHub account's token as GH_TOKEN. */
  ghToken: boolean;
  /** Ports every new Docker session starts with; the composer can change them per start. */
  ports: string[];
  /**
   * Mount the host Docker socket into every new Docker session, so the agent
   * can drive the host's Docker (docs/SPEC.md → Docker socket).
   */
  socket: boolean;
  /**
   * Let mise supply the container's Linux Node for project version files and
   * Claude's NVM hooks; off uses the Node of the chosen image. On by default.
   */
  manageNode: boolean;
}

/** A well-known dev-server port the panel offers as a checkbox. */
export interface PortPreset {
  /** Container and host port, e.g. 3000. */
  port: number;
  /** Frameworks that use it, e.g. „Next.js · Node“. */
  label: string;
}

export interface GithubSettings {
  /**
   * Folder repositories are cloned into as `<cloneRoot>\<owner>\<name>`;
   * `''` = `GithubState.defaultCloneRoot`.
   */
  cloneRoot: string;
}

export interface AppSettings {
  defaultAgent: AgentId;
  /** Always one of `environments`, never `wsl`. */
  defaultEnv: EnvId;
  /**
   * The environments the composer offers, in `local` · `docker` · `wsl`
   * order; at least one of them starts sessions (Lokal or Docker). A display
   * preference: recents keep their environment and restart unchanged.
   */
  environments: EnvId[];
  /**
   * The agents the composer offers, in catalog order; at least one, the
   * default among them. A display preference (ADR-0016): recents keep their
   * agent and restart unchanged.
   */
  shownAgents: AgentId[];
  terminal: TerminalId;
  /**
   * Windows Terminal only: every session opens as a new tab of one shared
   * window (`wt -w traygent new-tab …`) instead of a window of its own.
   */
  sharedWindow: boolean;
  /** Defaults per agent. */
  agents: Record<AgentId, LaunchOptions>;
  /** Enabled quota bars of the selected agent, in display order. Defaults to the week. */
  quotaBars?: Partial<Record<AgentId, QuotaMetric[]>>;
  /**
   * Whether the agent's subscription quota is read at all (ADR-0014). Defaults
   * to `QUOTA_READ_DEFAULTS`: off for Claude and Codex, on for OpenCode Go.
   */
  quotaReads?: Partial<Record<AgentId, boolean>>;
  /** Minutes between visible-panel subscription quota reads; defaults to 15. */
  quotaRefreshMinutes?: number;
  /**
   * Profile ids per agent the dashboard's quota tile shows (#94), at most
   * `MAX_QUOTA_PROFILES`; the start profile is always shown. Read through
   * `shownQuotaProfiles`; absent or empty = the start profile only.
   */
  quotaProfiles?: Partial<Record<AgentId, string[]>>;
  docker: DockerSettings;
  github: GithubSettings;
  /** Update the local agent CLIs every 4 hours while no session uses them. */
  agentUpdates: boolean;
  /** Extra profiles per agent; `[]` for an agent without `profiles`. */
  profiles: Record<AgentId, AgentProfile[]>;
  /** The profile a start begins with: `default` or one of `profiles`. */
  agentProfile: Record<AgentId, string>;
  /** Extra shared names per agent; empty lists by default. */
  profileShare: Record<AgentId, ProfileShare>;
  /**
   * The local log's level (#109, „Protokoll“); `debug` also opens a profile
   * sign-in in the visible terminal (#41).
   */
  logLevel: LogLevel;
}

/** Mirrors `Level` in src-tauri/src/app_log.rs. */
export type LogLevel = 'info' | 'debug';

/** Mirrors `Snapshot` in src-tauri/src/models.rs; replaced wholesale on every change. */
export interface Snapshot {
  /** Simulated browser-preview data; the native shell always sends false. */
  demo: boolean;
  settings: AppSettings;
  catalog: AgentCatalogEntry[];
  /** Port checkboxes for Docker sessions, in display order. */
  portPresets: PortPreset[];
  /** One per (agent, env) for `local` and `docker`. */
  agents: AgentStatus[];
  /** `local` always ready, `docker` probed, `wsl` unavailable (soon). */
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
   * Persistent German warning, e.g. the state file is read-only (newer
   * version, unreadable) so settings and recent sessions are not saved.
   */
  notice?: string;
  /** RFC 3339 time of the last finished detection. */
  checkedAt?: string;
}

export interface LaunchOutcome {
  recent: RecentSession;
  snapshot: Snapshot;
  /** German, not fatal: the session did start. */
  warning?: string;
}
