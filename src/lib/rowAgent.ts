/*
 * „Agent wechseln“ on a „Workspaces“ row: which agents it offers and what
 * choosing one stores via `update_recent`. Switching resets options to the
 * target agent's saved defaults and resolves its default profile when supported;
 * ports, „Modell & Denken“ mode and Docker socket stay as they were.
 */
import type { ChoiceItem } from './ChoiceList.svelte';
import { catalogEntry, sentOptions } from './agents';
import type { RecentEdit } from './bridgeTypes';
import { promptMode } from './cloudPrompt';
import { cloudOptions, storedCloud } from './cloudStart';
import { t } from './i18n';
import { DEFAULT_PROFILE, defaultProfile, profilesApply } from './profiles';
import { listedAgents, shownAgents } from './shownAgents';
import type { AgentId, RecentSession, Snapshot } from './types';
import { trimSpace } from './unicodeTrim';

/** The row's agent switch; `null` when no other agent can run in `recent.env`. */
export interface RowAgents {
  items: ChoiceItem[];
  value: AgentId;
  /** Accessible name and tooltip: the action, current agent and optional profile. */
  name: string;
}

/**
 * The agents offered for `recent`: shown agents (plus `recent.agent` if hidden)
 * whose catalog entry supports `recent.env`. A Cloud row without a prompt
 * never offers an agent that needs one (Claude Code, ADR-0018). `null` when
 * fewer than two apply.
 */
export function rowAgents(
  snapshot: Pick<Snapshot, 'catalog' | 'settings'>,
  recent: Pick<RecentSession, 'agent' | 'env' | 'cloud'>,
  profile = '',
): RowAgents | null {
  const candidates = listedAgents(
    shownAgents(snapshot.settings.shownAgents),
    recent.agent,
  )
    .filter((id) =>
      catalogEntry(snapshot as Snapshot, id)?.environments.includes(recent.env),
    )
    .filter(
      (id) =>
        id === recent.agent ||
        promptMode(id, recent.env) !== 'required' ||
        !!trimSpace(recent.cloud?.prompt ?? ''),
    );
  if (candidates.length <= 1) return null;
  const items: ChoiceItem[] = candidates.map((id) => ({
    id,
    label: catalogEntry(snapshot as Snapshot, id)?.label ?? id,
  }));
  const current =
    items.find((item) => item.id === recent.agent)?.label ?? recent.agent;
  const text = t().dashboard.row;
  const suffix = profile ? ` · ${text.profile(profile)}` : '';
  return {
    items,
    value: recent.agent,
    name: `${text.switchAgent} · ${current}${suffix}`,
  };
}

/**
 * What `update_recent` gets when switching a row to `nextAgent`: the target
 * agent's saved default options and default profile (if supported in this
 * environment), keeping the row's ports, `keepAgentModel` mode and Docker socket.
 * A Cloud row keeps its prompt where the target takes one and takes the
 * target's defaults as far as its cloud start sends them (`cloudOptions`); a
 * switch away from Codex drops the environment, one to Codex starts at
 * „Standard“.
 */
export function agentSwitchEdit(
  snapshot: Pick<Snapshot, 'catalog' | 'settings'>,
  recent: RecentSession,
  nextAgent: AgentId,
): RecentEdit {
  const entry = catalogEntry(snapshot as Snapshot, nextAgent);
  const saved = sentOptions(entry, snapshot.settings.agents[nextAgent]);
  const cloud = recent.env === 'cloud';
  const options = cloud ? cloudOptions(nextAgent, 'new', saved) : saved;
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
    storedCloud(
      nextAgent,
      recent.env,
      recent.agent === nextAgent
        ? recent.cloud
        : { prompt: recent.cloud?.prompt ?? '' },
    ),
  ];
}
