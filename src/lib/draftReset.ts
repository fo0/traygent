/*
 * Staged settings going back to their saved value. Hiding a part (Docker,
 * Cloud, an agent) resets each invalid field in it and keeps the valid edits,
 * so a hidden field never blocks „Speichern“ and nothing half-typed is saved
 * (ADR-0007, ADR-0016). A removed profile typed again gets its entry back.
 */
import { emptyCodexCloud } from './codexCloud';
import { emptyShare } from './profileShare';
import { DEFAULT_PROFILE } from './profiles';
import { MAX_QUOTA_PROFILES } from './quotaTypes';
import type { AgentId, AgentProfile, AppSettings } from './types';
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

/** Sorts ids by their place in `saved`; one that is not in it goes last. */
const bySaved = (saved: string[]) => {
  const place = (id: string) =>
    saved.includes(id) ? saved.indexOf(id) : saved.length;
  return (a: string, b: string) => place(a) - place(b);
};

/**
 * Undoes a staged removal: the saved entry, mark included, at its saved
 * place with the typed name; the saved default too when it was this one.
 */
export function restoreProfile(
  value: AppSettings,
  saved: AppSettings,
  agent: AgentId,
  profile: AgentProfile,
) {
  const order = bySaved((saved.profiles?.[agent] ?? []).map(({ id }) => id));
  const list = [...(value.profiles[agent] ?? []), profile];
  value.profiles[agent] = list.sort((a, b) => order(a.id, b.id));
  // The removal moved a saved default to „Standard“; it comes back too.
  if (
    saved.agentProfile?.[agent] === profile.id &&
    (value.agentProfile[agent] ?? DEFAULT_PROFILE) === DEFAULT_PROFILE
  )
    value.agentProfile[agent] = profile.id;
  // So does its saved place in the quota tile, while there is room: the
  // staged list itself, as the start profile already counts as shown.
  const tile = saved.quotaProfiles?.[agent] ?? [];
  const shown = value.quotaProfiles?.[agent];
  if (
    shown &&
    shown.length < MAX_QUOTA_PROFILES &&
    tile.includes(profile.id) &&
    !shown.includes(profile.id)
  )
    value.quotaProfiles![agent] = [...shown, profile.id].sort(bySaved(tile));
}
