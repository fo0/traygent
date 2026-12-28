/**
 * The settings group of the IPC contract: `AppSettings` (saved in
 * `state.json`, edited in the Settings dialog), its parts and the Docker port
 * presets. Re-exported by `types.ts`; Rust mirrors it in src-tauri/src/models.rs.
 */
import type { CodexCloudSettings } from './cloudTypes';
import type { AgentProfile, ProfileShare } from './profileTypes';
import type { QuotaMetric } from './quotaTypes';
import type { AgentId, EnvId, LaunchOptions, TerminalId } from './types';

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
  /**
   * Let Claude Code in Docker use Chrome on Windows through the Playwright
   * extension, with every sign-in of the user (ADR-0022). Off by default.
   */
  chrome: boolean;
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
  /** Always one of `environments`, never `wsl` or `cloud`. */
  defaultEnv: EnvId;
  /**
   * The environments the composer offers, in `local` · `docker` · `wsl` ·
   * `cloud` order; at least one of them is Lokal or Docker, `cloud` is off
   * by default. A display preference: recents keep their environment and
   * restart unchanged.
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
   * Quota bars per agent a profile leaves out while its own figure is 0 % or
   * missing. Read through `hiddenWhileEmpty`; absent or empty = none.
   */
  quotaHideEmpty?: Partial<Record<AgentId, QuotaMetric[]>>;
  /**
   * Whether the agent's subscription quota is read at all (ADR-0014). Defaults
   * to `QUOTA_READ_DEFAULTS`: off for Claude, Codex and Antigravity (no
   * quota source), on for OpenCode Go.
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
  /** The saved Codex Cloud environments and their default; empty by default. */
  codexCloud: CodexCloudSettings;
  /** Update the local agent CLIs every 4 hours while no session uses them. */
  agentUpdates: boolean;
  /**
   * Install a newer Traygent release that a background check found by
   * itself, silently and only while the app is idle (ADR-0020). On by
   * default, also for files saved before the setting.
   */
  autoInstallUpdates: boolean;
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
  /**
   * „Sprache“ (ADR-0019): `system` follows the language Windows reports —
   * German there is German, anything else English. Rust resolves it and
   * sends the result as `Snapshot.language`.
   */
  language: LanguageSetting;
}

/** Mirrors `Language` in src-tauri/src/models/settings.rs. */
export type LanguageSetting = 'system' | Lang;

/** A language the texts exist in; mirrors `Lang` in src-tauri/src/i18n.rs. */
export type Lang = 'en' | 'de';

/** Mirrors `Level` in src-tauri/src/app_log.rs. */
export type LogLevel = 'info' | 'debug';
