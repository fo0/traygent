/*
 * Which agents the composer offers (`settings.shownAgents`, #132), mirroring
 * src-tauri/src/settings/shown_agents.rs: each once in catalog order, at
 * least one, the default among them. Hiding one is a display preference
 * (ADR-0016): recents keep their agent and restart unchanged, and detection,
 * quota commands and CLI updates still cover every agent.
 */
import type { Segment } from './Segmented.svelte';
import { AGENT_ICONS, STATE_LABELS, agentStatus } from './agents';
import { t } from './i18n';
import type { AgentId, AppSettings, Snapshot } from './types';

/** Catalog order (`AgentId::ALL`). */
const AGENT_ORDER: readonly AgentId[] = [
  'claude',
  'opencode',
  'codex',
  'antigravity',
];
/** Why the last shown agent stays on. */
export const noAgentText = () => t().composer.agents.noneActive;

type Shown = Pick<AppSettings, 'shownAgents' | 'defaultAgent'>;

/** Each agent once, in catalog order. */
export const normalizeAgents = (list: readonly AgentId[]): AgentId[] =>
  AGENT_ORDER.filter((agent) => list.includes(agent));

/** What the composer offers; a missing or empty list offers every agent. */
export function shownAgents(list: readonly AgentId[] | undefined): AgentId[] {
  const shown = normalizeAgents(list ?? AGENT_ORDER);
  return shown.length ? shown : [...AGENT_ORDER];
}

/** `agent` while it is shown, else the default agent if shown, else the first shown. */
export function shownAgent(agent: AgentId, settings: Shown | undefined) {
  const shown = shownAgents(settings?.shownAgents);
  if (shown.includes(agent)) return agent;
  const fallback = settings?.defaultAgent;
  return fallback && shown.includes(fallback) ? fallback : shown[0]!;
}

/** Turning `agent` off would leave no agent shown. */
export const lastAgent = (list: readonly AgentId[], agent: AgentId) =>
  list.length === 1 && list[0] === agent;

/**
 * Shows or hides one agent in the staged settings; a hidden default moves to
 * the first shown agent.
 */
export function toggleAgent(settings: Shown, agent: AgentId, on: boolean) {
  const rest = settings.shownAgents.filter((item) => item !== agent);
  settings.shownAgents = normalizeAgents(on ? [...rest, agent] : rest);
  if (!settings.shownAgents.includes(settings.defaultAgent))
    settings.defaultAgent = settings.shownAgents[0] ?? settings.defaultAgent;
}

/** Why the native side would refuse the list; empty when it takes it. */
export function agentsProblem(settings: Shown) {
  const list = settings.shownAgents;
  if (!list.length) return noAgentText();
  if (!list.includes(settings.defaultAgent))
    return t().composer.agents.defaultHidden;
  return '';
}

/**
 * The agents Settings → „Agenten“ lists: the staged shown ones, plus
 * `pinned` — the hidden agent the dialog opened at (the install flow from a
 * „Workspaces“ row) — for as long as the dialog is open, so its staged
 * fields stay reachable.
 */
export function listedAgents(
  shown: readonly AgentId[],
  pinned: AgentId | null,
): AgentId[] {
  return normalizeAgents(pinned === null ? shown : [...shown, pinned]);
}

/**
 * The settings' agent pickers, in catalog order: like the composer's row, only
 * the chosen agent shows its name, so the tooltip carries every name.
 */
export function agentSegments(
  snapshot: Snapshot,
  agents: readonly AgentId[],
): Segment<AgentId>[] {
  return snapshot.catalog
    .filter((entry) => agents.includes(entry.id))
    .map((entry) => {
      const dot = agentStatus(snapshot, entry.id, 'local')?.state ?? 'unknown';
      return {
        id: entry.id,
        label: entry.label,
        icon: AGENT_ICONS[entry.id],
        dot,
        hint: t().agentSettings.agent.localState(
          entry.label,
          STATE_LABELS[dot],
        ),
      };
    });
}
