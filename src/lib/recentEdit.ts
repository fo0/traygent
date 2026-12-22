/*
 * Pure helpers for „Bearbeiten …“ (`RecentEditDialog.svelte`): selectable
 * agents and environments, profile resolution when switching either, what
 * the row has stored (the baseline „Speichern“ compares against), what the
 * dialog would store, and whether its problems block „Speichern“.
 */
import type { Segment } from './Segmented.svelte';
import { ENVIRONMENTS, catalogEntry, envInfo, sentOptions } from './agents';
import { cloudInputs, cloudOptions } from './cloudStart';
import type { CloudStart } from './cloudTypes';
import { shownEnvs } from './environments';
import { t } from './i18n';
import {
  DEFAULT_PROFILE,
  defaultProfile,
  profilesApply,
  recentProfileItems,
} from './profiles';
import { normalizePorts } from './ports';
import { listedAgents, shownAgents } from './shownAgents';
import type {
  AgentId,
  EnvId,
  LaunchOptions,
  RecentSession,
  Snapshot,
} from './types';
import { modelProblem } from './validation';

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

/** What the option fields load for `agent`: the row's own, else its defaults. */
export const loadedOptions = (
  snapshot: Snapshot,
  recent: RecentSession,
  agent: AgentId,
): LaunchOptions => ({
  ...(agent === recent.agent
    ? recent.options
    : snapshot.settings.agents[agent]),
});

/**
 * The options „Modell & Denken“ = „Agent“ stores: the start sends neither
 * model nor thinking level, but `update_recent` still checks both. A `typed`
 * pair it would refuse gives way to the loaded one, else to „Standard“.
 */
export function agentModeOptions(
  snapshot: Snapshot,
  recent: RecentSession,
  agent: AgentId,
  typed: LaunchOptions,
): LaunchOptions {
  const entry = catalogEntry(snapshot, agent);
  const accepted = (item: LaunchOptions) => {
    const { effort } = sentOptions(entry, item);
    return (
      !modelProblem(item.model, agent) &&
      (effort === 'default' ||
        !!entry?.efforts.some((choice) => choice.id === effort))
    );
  };
  const { model, effort } = [
    typed,
    loadedOptions(snapshot, recent, agent),
  ].find(accepted) ?? { model: 'default', effort: 'default' };
  return { ...typed, model, effort };
}

/**
 * What `recent` has stored, in the shape of the dialog's staged `next`: a
 * pair „Agent“ mode would replace counts as replaced, so no row opens changed.
 */
export const storedEdit = (snapshot: Snapshot, recent: RecentSession) => ({
  agent: recent.agent,
  env: recent.env,
  options: sentOptions(
    catalogEntry(snapshot, recent.agent),
    recent.keepAgentModel && recent.env !== 'cloud'
      ? agentModeOptions(snapshot, recent, recent.agent, recent.options)
      : recent.options,
  ),
  ports: recent.ports,
  profile: recent.profile,
  keepAgentModel: !!recent.keepAgentModel,
  dockerSocket: !!recent.dockerSocket,
  cloud: cloudInputs(recent.agent, recent.env, recent.cloud),
});

/** The dialog's inputs, as the user left them. */
export interface EditDraft {
  agent: AgentId;
  env: EnvId;
  options: LaunchOptions;
  ports: readonly string[];
  profile: string;
  /** The entry lists profiles to choose (`recentProfileItems` is not empty). */
  hasProfiles: boolean;
  keepAgentModel: boolean;
  dockerSocket: boolean;
  /** Already shaped by `cloudInputs`: `undefined` outside Cloud. */
  cloud: CloudStart | undefined;
}

/**
 * What „Speichern“ would store, in the shape of `storedEdit`: options as the
 * row's ▶ sends them (a cloud row only what its agent takes there), ports
 * only under Docker, no profile for „Standard“ or where none applies, the
 * „Modell & Denken“ mode never under Cloud, the socket only under Docker.
 */
export function stagedEdit(snapshot: Snapshot, draft: EditDraft) {
  const sent = sentOptions(catalogEntry(snapshot, draft.agent), draft.options);
  const docker = draft.env === 'docker';
  const cloud = draft.env === 'cloud';
  return {
    agent: draft.agent,
    env: draft.env,
    options: cloud ? cloudOptions(draft.agent, 'new', sent) : sent,
    ports: docker ? normalizePorts(draft.ports) : [],
    profile:
      draft.hasProfiles && draft.profile !== DEFAULT_PROFILE
        ? draft.profile
        : undefined,
    keepAgentModel: draft.keepAgentModel && !cloud,
    dockerSocket: docker && draft.dockerSocket,
    cloud: draft.cloud,
  };
}

/** The dialog's problem lines; `''` where a field is fine. */
export interface EditProblems {
  model: string;
  args: string;
  effort: string;
  ports: string;
  /** As a cloud row's ▶ checks it; `''` outside Cloud. */
  cloud: string;
  /** The row sends a thinking level (always outside Cloud). */
  effortSent: boolean;
}

/**
 * Whether a problem blocks „Speichern“: under Cloud the cloud check and a
 * thinking level the row sends, elsewhere model, arguments, thinking level
 * and ports.
 */
export function editInvalid(env: EnvId, problems: EditProblems): boolean {
  if (env === 'cloud') {
    return !!(problems.cloud || (problems.effortSent && problems.effort));
  }
  return !!(
    problems.model ||
    problems.args ||
    problems.effort ||
    problems.ports
  );
}
