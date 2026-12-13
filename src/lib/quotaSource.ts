/*
 * Which account a quota read uses, as the native side resolves it
 * (src-tauri/src/quota_paths.rs → source_env): the panel keys its quota cache
 * by this, so environments that read the same account share one reading
 * instead of each asking the provider. The two tables must agree; each side
 * tests the same cases.
 */
import type { AgentId, EnvId } from './types';

/**
 * The environment whose account a quota read of `(agent, env)` uses. A cloud
 * session runs on the account of the host CLI's sign-in, so Cloud reads the
 * local source of the same agent and profile (ADR-0018, #189). Every other
 * environment reads its own: Docker's answer differs from Lokal's for every
 * agent in some case (the sign-in variables that count, Antigravity's note and
 * missing-CLI reason, OpenCode's refusal), and WSL has its own reason.
 */
export function quotaSourceEnv(_agent: AgentId, env: EnvId): EnvId {
  return env === 'cloud' ? 'local' : env;
}
