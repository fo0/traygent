/**
 * The agent-update part of the IPC data model (#16), mirrored by
 * src-tauri/src/models/agent_updates.rs; re-exported from `types.ts`, the
 * contract. Product rules: docs/SPEC.md → Agent updates.
 */
import type { AgentId } from './types';

/** Where one agent's CLI update run stands. */
export type AgentUpdateState =
  'running' | 'updated' | 'current' | 'inUse' | 'failed';

/** Result of updating one agent's Docker tools volume (#26). */
export interface AgentDockerUpdate {
  state: AgentUpdateState;
  /** CLI version in the volume after the run (`updated`, `current`), when known. */
  version?: string;
  /** Version before, only for `updated`. */
  from?: string;
  /** What kept the Docker update from running, only for `inUse`. */
  by?: string;
}

/** The latest update run of one agent's CLI (local and/or Docker volume). */
export interface AgentUpdateStatus {
  agent: AgentId;
  state: AgentUpdateState;
  /** CLI version after the run (`updated`, `current`), when known. */
  version?: string;
  /** Version before, only for `updated`. */
  from?: string;
  /**
   * What kept the update from running, only for `inUse`: the process's path,
   * image name or `pkg` line, or a reason in the app language for an unreadable list.
   */
  by?: string;
  /** Result of updating the agent's Docker tools volume, when a volume existed. */
  docker?: AgentDockerUpdate;
  /** True when no local CLI was present and only the Docker volume ran. */
  dockerOnly?: boolean;
  /** RFC 3339 time this state was reached. */
  at: string;
}
