/*
 * Hiding a part of the staged settings (Docker, Cloud, an agent) takes its fields out
 * of view. Each of them that is invalid goes back to its saved value and the
 * valid edits stay staged, so a hidden field never blocks „Speichern“ and
 * nothing half-typed is saved (ADR-0007, ADR-0016).
 */
import { emptyCodexCloud } from './codexCloud';
import { emptyShare } from './profileShare';
import { DEFAULT_PROFILE } from './profiles';
import type { AgentId, AppSettings } from './types';
import type { SettingsField } from './validation';

type Problems = Partial<Record<SettingsField, string>>;

const fields = (problems: Problems) => Object.keys(problems) as SettingsField[];

/**
 * The staged Codex Cloud list, one field: an invalid one goes back to the
 * saved list as a whole (ADR-0018). True when it was reset.
 */
export function resetCloud(
  value: AppSettings,
  saved: AppSettings,
  problems: Problems,
) {
  if (!problems.codexCloud) return false;
  value.codexCloud = structuredClone(saved.codexCloud ?? emptyCodexCloud());
  return true;
}

/** The invalid Docker fields; the default ports are one field. */
export function resetDocker(
  value: AppSettings,
  saved: AppSettings,
  problems: Problems,
) {
  const docker = value.docker;
  for (const field of fields(problems)) {
    if (field === 'docker.ports') docker.ports = [...saved.docker.ports];
    else if (field.startsWith('docker.images.')) {
      const agent = field.slice('docker.images.'.length) as AgentId;
      docker.images[agent] = saved.docker.images[agent];
    }
  }
}

/**
 * The invalid fields of `agent`: its launch options, its Docker image, its
 * profiles (with the chosen one) and its shared names.
 */
export function resetAgent(
  value: AppSettings,
  saved: AppSettings,
  problems: Problems,
  agent: AgentId,
) {
  const own = `agents.${agent}.`;
  for (const field of fields(problems)) {
    if (field === `docker.images.${agent}`)
      value.docker.images[agent] = saved.docker.images[agent];
    if (!field.startsWith(own)) continue;
    const key = field.slice(own.length);
    if (key === 'model' || key === 'extraArgs')
      value.agents[agent][key] = saved.agents[agent][key];
    else if (key === 'profiles') {
      value.profiles[agent] = structuredClone(saved.profiles?.[agent] ?? []);
      value.agentProfile[agent] =
        saved.agentProfile?.[agent] ?? DEFAULT_PROFILE;
    } else if (key === 'share.dirs' || key === 'share.files') {
      const kind = key === 'share.dirs' ? 'dirs' : 'files';
      value.profileShare ??= {} as AppSettings['profileShare'];
      (value.profileShare[agent] ??= emptyShare())[kind] = [
        ...(saved.profileShare?.[agent]?.[kind] ?? []),
      ];
    }
  }
}
