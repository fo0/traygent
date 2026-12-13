/*
 * Pure helpers for „Bearbeiten …“ (`RecentEditDialog.svelte`): selectable
 * agents and environments, and profile resolution when switching either.
 */
import type { Segment } from './Segmented.svelte';
import { ENVIRONMENTS, catalogEntry, envInfo } from './agents';
import { shownEnvs } from './environments';
import { t } from './i18n';
import {
  DEFAULT_PROFILE,
  defaultProfile,
  profilesApply,
  recentProfileItems,
} from './profiles';
import { listedAgents, shownAgents } from './shownAgents';
import type { AgentId, EnvId, RecentSession, Snapshot } from './types';

export type ModelMode = 'traygent' | 'agent';

/** „Modell & Denken“: who picks model and thinking level, in the shown language. */
export function modelModes(): Segment<ModelMode>[] {
  const text = t().dashboard.edit;
  return [
    { id: 'traygent', label: 'Traygent', hint: text.modeTraygent },
    { id: 'agent', label: 'Agent', hint: text.modeAgent },
  ];
}

/** Selectable agents for `env`: shown agents (plus `current` if hidden) supporting `env`. */
export function editAgentChoices(
  snapshot: Snapshot,
  current: AgentId,
  env: EnvId,
) {
  return listedAgents(shownAgents(snapshot.settings.shownAgents), current)
    .filter((id) => catalogEntry(snapshot, id)?.environments.includes(env))
    .map((id) => ({
      id,
      label: catalogEntry(snapshot, id)?.label ?? id,
    }));
}

/**
 * Selectable environments for `agent`: shown environments (plus `current`
 * if hidden) that `agent` supports, in display order — never WSL, and never
 * Cloud: no row switches to it and a cloud row has no switch (ADR-0018).
 */
export function editEnvChoices(
  snapshot: Snapshot,
  agent: AgentId,
  current: EnvId,
): Segment<EnvId>[] {
  if (current === 'cloud') return [];
  const shown = shownEnvs(snapshot.settings.environments);
  const wanted = new Set<EnvId>([...shown, current]);
  const supported = catalogEntry(snapshot, agent)?.environments ?? [];
  return ENVIRONMENTS.map((item) => item.id)
    .filter((id) => id !== 'wsl' && id !== 'cloud')
    .filter((id) => wanted.has(id) && supported.includes(id))
    .map((id) => ({ id, label: envInfo(id).label }));
}

/** Resolves the stored or default profile for `(agent, env)` in the dialog. */
export function resolvedEditProfile(
  snapshot: Snapshot,
  recent: RecentSession,
  agent: AgentId,
  env: EnvId,
): string {
  if (agent === recent.agent) {
    const items = recentProfileItems(snapshot, agent, env, recent.profile);
    return items.some((item) => item.id === recent.profile) && recent.profile
      ? recent.profile
      : DEFAULT_PROFILE;
  }
  return profilesApply(snapshot, agent, env)
    ? defaultProfile(snapshot.settings, agent)
    : DEFAULT_PROFILE;
}
