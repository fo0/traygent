/*
 * Pure helpers over the snapshot's catalog and probes: labels, icons, the
 * permission cycle, Windows path parts and whether a start can run. The panel
 * renders every agent generically from these; only `EFFORT_NEEDS_MODEL`
 * names one agent.
 */
import type { IconName } from './Icon.svelte';
import type {
  AgentCatalogEntry,
  AgentId,
  AgentStatus,
  Choice,
  EnvId,
  EnvStatus,
  LaunchOptions,
  PermissionChoice,
  PermissionId,
  ProbeState,
  SessionMode,
  Snapshot,
} from './types';
import { envInfo } from './envInfo';
import { t } from './i18n';

import { dockerLine } from './probeLabels';

export { ENVIRONMENTS, envInfo, type EnvInfo } from './envInfo';
export { folderName, parentPath } from './folderPath';
export { STATE_LABELS, dockerLine, shortVersion } from './probeLabels';

/** Each agent's product mark, for badges, segments and labels. */
export const AGENT_ICONS: Record<AgentId, IconName> = {
  claude: 'claude',
  opencode: 'opencode',
  codex: 'codex',
  antigravity: 'antigravity',
};

/**
 * Tooltip of the reserved environment (WSL only), German. Kept for the
 * settings until the final i18n package moves them to `soonText`.
 */
export const SOON = 'Bald verfügbar';
/** Tooltip of the reserved environment (WSL only), in the app language. */
export const soonText = () => t().composer.soon;

export const SESSION_LABELS: Record<SessionMode, string> = {
  get new() {
    return t().composer.session.labels.new;
  },
  get continue() {
    return t().composer.session.labels.continue;
  },
  get resume() {
    return t().composer.session.labels.resume;
  },
};
export const SESSION_HINTS: Record<SessionMode, string> = {
  get new() {
    return t().composer.session.hints.new;
  },
  get continue() {
    return t().composer.session.hints.continue;
  },
  get resume() {
    return t().composer.session.hints.resume;
  },
};

export const PERMISSION_ICONS: Record<PermissionId, IconName> = {
  ask: 'shield',
  auto: 'shieldCheck',
  bypass: 'bolt',
};
const PERMISSION_ORDER: readonly PermissionId[] = ['ask', 'auto', 'bypass'];

export function catalogEntry(
  snapshot: Snapshot,
  agent: AgentId,
): AgentCatalogEntry | undefined {
  return snapshot.catalog.find((entry) => entry.id === agent);
}

export function agentLabel(snapshot: Snapshot, agent: AgentId) {
  return catalogEntry(snapshot, agent)?.label ?? agent;
}

export function agentStatus(
  snapshot: Snapshot,
  agent: AgentId,
  env: EnvId,
): AgentStatus | undefined {
  return snapshot.agents.find(
    (status) => status.agent === agent && status.env === env,
  );
}

export function envStatus(
  snapshot: Snapshot,
  env: EnvId,
): EnvStatus | undefined {
  return snapshot.environments.find((status) => status.env === env);
}

/**
 * A start through an npm `.cmd` shim, which cmd.exe re-parses: local, or
 * Cloud, which runs the host CLI.
 */
export function shimStart(snapshot: Snapshot, agent: AgentId, env: EnvId) {
  const path = agentStatus(snapshot, agent, 'local')?.path ?? '';
  return (env === 'local' || env === 'cloud') && /\.cmd$/i.test(path);
}

/** The next permission in the cycle ask → auto → bypass → ask. */
export function nextPermission(
  current: PermissionId,
  choices: readonly PermissionChoice[],
): PermissionId {
  const order = choices.length
    ? choices.map((choice) => choice.id)
    : PERMISSION_ORDER;
  const index = order.indexOf(current);
  return order[(index + 1) % order.length] ?? current;
}

/** The catalog's choice, or a neutral stand-in for an unknown id. */
export function permissionChoice(
  entry: AgentCatalogEntry | undefined,
  id: PermissionId,
): PermissionChoice {
  return (
    entry?.permissions.find((choice) => choice.id === id) ?? {
      id,
      label: id,
      hint: '',
      danger: id === 'bypass',
    }
  );
}

/** The label of a model or effort id; free model strings show as typed. */
export function choiceLabel(
  choices: readonly { id: string; label: string }[],
  id: string,
) {
  return choices.find((choice) => choice.id === id)?.label ?? id;
}

/** Tooltip of a model or effort: `Modell: Standard – <catalog hint>`. */
export function choiceTitle(
  name: string,
  choices: readonly Choice[],
  id: string,
) {
  const hint = choices.find((choice) => choice.id === id)?.hint;
  return `${name}: ${choiceLabel(choices, id)}${hint ? ` – ${hint}` : ''}`;
}

/**
 * Agents whose thinking level is a variant of an explicit model (OpenCode
 * builds `provider/model#variant`): with the default model the native side
 * sends no effort. The one agent-specific rule of the panel; every view asks
 * `effortChoices` instead of naming an agent.
 */
const EFFORT_NEEDS_MODEL: ReadonlySet<AgentId> = new Set(['opencode']);

/** Antigravity variant slugs ending in `-<effort>` already encode their effort. */
const ANTIGRAVITY_VARIANT = /-(?:low|medium|high|xhigh|max)$/i;

/** The effort choices that apply to `model`; `[]` when none is sent. */
export function effortChoices(
  entry: AgentCatalogEntry | undefined,
  model: string,
): readonly Choice[] {
  if (!entry) return [];
  if (EFFORT_NEEDS_MODEL.has(entry.id) && model === 'default') return [];
  if (entry.id === 'antigravity' && ANTIGRAVITY_VARIANT.test(model.trim()))
    return [];
  const matched = entry.models.find((choice) => choice.id === model);
  if (matched?.efforts !== undefined) {
    if (!matched.efforts.length) return [];
    return entry.efforts.filter(
      (choice) =>
        choice.id === 'default' || matched.efforts!.includes(choice.id),
    );
  }
  return entry.efforts;
}

/** Why `Denken` is disabled for `model`; empty when effort is selectable. */
export function effortDisabledReason(
  entry: AgentCatalogEntry | undefined,
  model: string,
): string {
  if (!entry?.efforts.length || effortChoices(entry, model).length) return '';
  const reason = t().composer.effortReason;
  return EFFORT_NEEDS_MODEL.has(entry.id) && model === 'default'
    ? reason.needsModel
    : reason.unsupported;
}

/** Whether the catalog lists efforts that the current model cannot use. */
export function effortNeedsModel(
  entry: AgentCatalogEntry | undefined,
  model: string,
) {
  return !!entry?.efforts.length && !effortChoices(entry, model).length;
}

/**
 * Patch when the user selects `model`: resets `effort` to `default` when the
 * new model supports effort selection but not `currentEffort` (preserving the
 * stored effort when effort is disabled, like OpenCode's default model).
 */
export function modelChangedPatch(
  entry: AgentCatalogEntry | undefined,
  model: string,
  currentEffort: string,
): Partial<LaunchOptions> {
  if (currentEffort !== 'default') {
    const allowed = effortChoices(entry, model);
    if (
      allowed.length > 0 &&
      !allowed.some((choice) => choice.id === currentEffort)
    ) {
      return { model, effort: 'default' };
    }
  }
  return { model };
}

/**
 * Why native refuses the effort a start would send (`validate_options`): one
 * the model's supported efforts no longer list. Empty when fine or not sent.
 */
export function effortProblem(
  entry: AgentCatalogEntry | undefined,
  options: LaunchOptions,
) {
  const sent = sentOptions(entry, options).effort;
  if (!entry || sent === 'default') return '';
  return effortChoices(entry, options.model).some(
    (choice) => choice.id === sent,
  )
    ? ''
    : t().composer.effortReason.unknown(entry.label);
}

/** The options a start sends and records: an inapplicable effort is `default`. */
export function sentOptions(
  entry: AgentCatalogEntry | undefined,
  options: LaunchOptions,
): LaunchOptions {
  return effortChoices(entry, options.model).length
    ? { ...options }
    : { ...options, effort: 'default' };
}

/** Whether a start can run now, and what the primary action becomes. */
export type StartState =
  | { kind: 'ready' }
  /** The CLI is missing locally: the action installs it. */
  | { kind: 'install' }
  | { kind: 'blocked'; reason: string };

/** Probe states in which an environment cannot start anything. */
const DOWN: ReadonlySet<ProbeState> = new Set([
  'missing',
  'stopped',
  'unavailable',
]);

/**
 * Only WSL is „bald“. A Docker that is down or unusable (e.g. Windows
 * containers) stays selectable and names its probe's reason; a local CLI that
 * is missing or cannot start offers the install — also under Cloud, which
 * starts through the local CLI.
 */
export function startState(
  snapshot: Snapshot,
  target: { agent: AgentId; env: EnvId; folder: string },
): StartState {
  const entry = catalogEntry(snapshot, target.agent);
  const label = entry?.label ?? target.agent;
  const env = envStatus(snapshot, target.env);
  if (target.env === 'wsl') return { kind: 'blocked', reason: soonText() };
  if (entry && !entry.environments.includes(target.env))
    return {
      kind: 'blocked',
      reason: t().composer.start.notIn(label, envInfo(target.env).label),
    };
  if (target.env === 'local' || target.env === 'cloud') {
    const local = agentStatus(snapshot, target.agent, 'local')?.state;
    if (local === 'missing' || local === 'unavailable')
      return { kind: 'install' };
  } else if (env && DOWN.has(env.state)) {
    return { kind: 'blocked', reason: env.detail || dockerLine(env).text };
  }
  if (!target.folder.trim())
    return { kind: 'blocked', reason: t().composer.start.chooseFolder };
  return { kind: 'ready' };
}
