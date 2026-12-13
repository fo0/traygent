/**
 * The cloud group of the IPC contract (ADR-0018): what a cloud start carries
 * and the saved Codex Cloud environments. Re-exported by `types.ts`; Rust
 * mirrors it in src-tauri/src/models/cloud.rs.
 */

/**
 * The inputs of a cloud start, on a `LaunchRequest` and a `RecentSession`;
 * absent outside the `cloud` environment.
 */
export interface CloudStart {
  /** The prompt handed to the CLI; `''` = none. Stored in plain text with the row. */
  prompt: string;
  /** The Codex Cloud environment id (`--env`); absent = „Standard“ (no `--env`). */
  environment?: string;
}

/** One saved Codex Cloud environment. */
export interface CodexCloudEnvironment {
  /** 1–64 of `A-Z a-z 0-9 _ -`, starting with a letter or digit. */
  id: string;
  /** Display text: trimmed, 1–60 characters, no control or format characters. */
  name: string;
}

/** `settings.codexCloud`: the list the composer's „Environment“ chip offers. */
export interface CodexCloudSettings {
  /** Unique ids, at most `MAX_CLOUD_ENVIRONMENTS`. */
  environments: CodexCloudEnvironment[];
  /** `''` = „Standard“ (no `--env`), else one of `environments`' ids. */
  defaultEnvironment: string;
}
