/*
 * „Agent wechseln“ on a „Workspaces“ row: which agents it offers and what
 * choosing one stores via `update_recent`. Switching resets options to the
 * target agent's saved defaults and resolves its default profile when supported;
 * ports, „Modell & Denken“ mode and Docker socket stay as they were.
 */
import type { ChoiceItem } from './ChoiceList.svelte';
import { catalogEntry, sentOptions } from './agents';
import type { RecentEdit } from './bridgeTypes';
import { DEFAULT_PROFILE, defaultProfile, profilesApply } from './profiles';
import { listedAgents, shownAgents } from './shownAgents';
import type { AgentId, RecentSession, Snapshot } from './types';

const SWITCH_AGENT = 'Agent wechseln';

/** The row's agent switch; `null` when no other agent can run in `recent.env`. */
export interface RowAgents {
  items: ChoiceItem[];
  value: AgentId;
  /** Accessible name and tooltip: the action, current agent and optional profile. */
  name: string;
}

/**
 * The agents offered for `recent`: shown agents (plus `recent.agent` if hidden)
 * whose catalog entry supports `recent.env`. `null` when fewer than two apply.
 */
export function rowAgents(
  snapshot: Pick<Snapshot, 'catalog' | 'settings'>,
  recent: Pick<RecentSession, 'agent' | 'env'>,
  profile = '',
): RowAgents | null {
  const candidates = listedAgents(
    shownAgents(snapshot.settings.shownAgents),
    recent.agent,
  ).filter((id) =>
    catalogEntry(snapshot as Snapshot, id)?.environments.includes(recent.env),
  );
  if (candidates.length <= 1) return null;
  const items: ChoiceItem[] = candidates.map((id) => ({
    id,
    label: catalogEntry(snapshot as Snapshot, id)?.label ?? id,
  }));
  const current =
    items.find((item) => item.id === recent.agent)?.label ?? recent.agent;
  const suffix = profile ? ` · Profil: ${profile}` : '';
  return {
    items,
    value: recent.agent,
    name: `${SWITCH_AGENT} · ${current}${suffix}`,
  };
}

/**
 * What `update_recent` gets when switching a row to `nextAgent`: the target
 * agent's saved default options and default profile (if supported in this
 * environment), keeping the row's ports, `keepAgentModel` mode and Docker socket.
 */
export function agentSwitchEdit(
  snapshot: Pick<Snapshot, 'catalog' | 'settings'>,
  recent: RecentSession,
  nextAgent: AgentId,
): RecentEdit {
  const entry = catalogEntry(snapshot as Snapshot, nextAgent);
  const options = sentOptions(entry, snapshot.settings.agents[nextAgent]);
  const profile = profilesApply(snapshot as Snapshot, nextAgent, recent.env)
    ? defaultProfile(snapshot.settings, nextAgent)
    : DEFAULT_PROFILE;
  return [
    nextAgent,
    recent.env,
    options,
    [...recent.ports],
    profile === DEFAULT_PROFILE ? undefined : profile,
    !!recent.keepAgentModel,
    !!recent.dockerSocket,
  ];
}
