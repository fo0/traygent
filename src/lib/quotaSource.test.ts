import { describe, expect, it } from 'vitest';
import { entryKey } from './quotaEntry';
import { quotaSourceEnv } from './quotaSource';
import type { AgentId, EnvId } from './types';

const AGENTS: AgentId[] = ['claude', 'opencode', 'codex', 'antigravity'];

describe('the quota source of an environment', () => {
  // The same table as src-tauri/src/quota_paths/tests.rs →
  // the_source_environment_table_matches_the_panels.
  it('is Lokal for Cloud and its own for every other environment', () => {
    const table: [EnvId, EnvId][] = [
      ['local', 'local'],
      ['docker', 'docker'],
      ['wsl', 'wsl'],
      ['cloud', 'local'],
    ];
    for (const agent of AGENTS)
      for (const [env, source] of table)
        expect(quotaSourceEnv(agent, env), `${agent} ${env}`).toBe(source);
  });

  it('keys the cache by source, profile and sign-in', () => {
    const context = (env: EnvId, profile = 'default', identity = 'one') => ({
      agent: 'claude' as const,
      env,
      profile,
      identity,
    });
    expect(entryKey(context('cloud'))).toBe(entryKey(context('local')));
    expect(entryKey(context('docker'))).not.toBe(entryKey(context('local')));
    expect(entryKey(context('wsl'))).not.toBe(entryKey(context('local')));
    expect(entryKey(context('cloud', 'team'))).not.toBe(
      entryKey(context('cloud')),
    );
    expect(entryKey(context('cloud', 'default', 'two'))).not.toBe(
      entryKey(context('local')),
    );
  });
});
