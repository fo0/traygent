/*
 * What a cloud start offers and sends (ADR-0018 → Composer, Chips): the
 * session modes and chips per agent, the „Environment“ choices and the
 * `cloud` part of a `LaunchRequest`. Pure; the composer, „Bearbeiten …“ and
 * the demo share it. The native launch plan decides what the argv gets.
 */
import type { ChoiceItem } from './ChoiceList.svelte';
import { STANDARD_ENVIRONMENT, cloudIdValid } from './codexCloud';
import {
  MAX_PROMPT_CHARS,
  cloudPromptProblem,
  promptMode,
  type PromptMode,
} from './cloudPrompt';
import { modelProblem } from './validation';
import type {
  AgentId,
  CloudStart,
  CodexCloudSettings,
  EnvId,
  LaunchOptions,
  SessionMode,
} from './types';
import { trimSpace } from './unicodeTrim';

/** The disabled chip in the place of „Freigabe“. */
export const PROVIDER_LABEL = 'Anbieter';
const PROVIDER_HINT = 'Freigaben legt der Anbieter fest';
const PROVIDER_HINTS: Partial<Record<AgentId, string>> = {
  antigravity: 'Remote-Agent läuft ohne Rückfragen (always-proceed)',
};
export const providerHint = (agent: AgentId) =>
  PROVIDER_HINTS[agent] ?? PROVIDER_HINT;

export const ENVIRONMENT_LABEL = 'Environment';
export const STANDARD_ENV_LABEL = 'Standard';
export const ENVIRONMENT_INVALID =
  'Die ID des Cloud-Environments ist ungültig.';

/** The session modes a cloud start of `agent` has; `new` always. */
const CLOUD_SESSIONS: Partial<Record<AgentId, readonly SessionMode[]>> = {
  claude: ['new'],
  codex: ['new', 'continue', 'resume'],
  antigravity: ['new', 'continue'],
};

/** The cloud session modes of `agent` among those its catalog entry lists. */
export function cloudSessions(
  agent: AgentId,
  supported: readonly SessionMode[],
): SessionMode[] {
  const modes = CLOUD_SESSIONS[agent] ?? ['new'];
  return modes.filter((mode) => mode === 'new' || supported.includes(mode));
}

/** The chips and the field a cloud start of `agent` shows. */
export interface CloudControls {
  /** „Modell“: Claude Code and Codex on a new session. */
  model: boolean;
  /** „Denken“: Claude Code on a new session. */
  effort: boolean;
  /** „Profil“: Claude Code, whose host sign-in the profile selects. */
  profile: boolean;
  /** „Environment“: Codex on a new session. */
  environment: boolean;
  /** The „Prompt“ field; `none` hides it. */
  prompt: PromptMode;
}

type Offered = Pick<CloudControls, 'model' | 'effort' | 'profile'> & {
  environment: boolean;
};
const NOTHING: Offered = {
  model: false,
  effort: false,
  profile: false,
  environment: false,
};
/**
 * The one table of the per-agent rule (owner decision #189), as natively
 * (src-tauri/src/launch/cloud.rs → controls). Claude Code: model, effort and
 * profile as a local start. Codex: model and environment — its `--cloud`
 * rejects every `-c` override but `model`, so no „Denken“, and it has no
 * profile. Antigravity's remote agent takes none.
 */
const CLOUD_CONTROLS: Partial<Record<AgentId, Offered>> = {
  claude: { model: true, effort: true, profile: true, environment: false },
  codex: { model: true, effort: false, profile: false, environment: true },
};

/**
 * A resumed session (Codex) sends no `--env`, `-m` and prompt, so it shows
 * none of them; the profile is the account and holds for every session mode.
 * „Ports“ is never shown under Cloud.
 */
export function cloudControls(
  agent: AgentId,
  session: SessionMode,
): CloudControls {
  const fresh = session === 'new';
  const offered = CLOUD_CONTROLS[agent] ?? NOTHING;
  return {
    model: offered.model && fresh,
    effort: offered.effort && fresh,
    profile: offered.profile,
    environment: offered.environment && fresh,
    prompt: fresh ? promptMode(agent, 'cloud') : 'none',
  };
}

/** Case-insensitive, as a reader tells two names apart. */
const key = (name: string) => trimSpace(name).toLocaleLowerCase('de-DE');

/**
 * The name an environment shows by: `<name> (<id>)` when the name equals
 * „Standard“ or another entry's name, so two entries never read alike
 * (names in a shared workspace are someone else's choice).
 */
export function cloudEnvLabels(
  cloud: Pick<CodexCloudSettings, 'environments'>,
): Map<string, string> {
  const list = cloud.environments;
  const counts = new Map<string, number>();
  for (const entry of list)
    counts.set(key(entry.name), (counts.get(key(entry.name)) ?? 0) + 1);
  const labels = new Map<string, string>();
  for (const entry of list) {
    const name = key(entry.name);
    const clash =
      name === key(STANDARD_ENV_LABEL) || (counts.get(name) ?? 0) > 1;
    labels.set(entry.id, clash ? `${entry.name} (${entry.id})` : entry.name);
  }
  return labels;
}

/**
 * How one stored environment reads: „Standard“ for none, its name while it is
 * in the saved list, else the id itself.
 */
export function cloudEnvLabel(
  cloud: Pick<CodexCloudSettings, 'environments'>,
  id: string | undefined,
) {
  if (!id) return STANDARD_ENV_LABEL;
  return cloudEnvLabels(cloud).get(id) ?? id;
}

/**
 * The „Environment“ choices: „Standard“, then the saved environments. A
 * `stored` id the list no longer has stays selectable as the id itself.
 */
export function cloudEnvItems(
  cloud: Pick<CodexCloudSettings, 'environments'>,
  stored: string = STANDARD_ENVIRONMENT,
): ChoiceItem[] {
  const items: ChoiceItem[] = [
    { id: STANDARD_ENVIRONMENT, label: STANDARD_ENV_LABEL },
  ];
  for (const [id, label] of cloudEnvLabels(cloud))
    items.push({ id, label, title: id });
  if (stored && !items.some((item) => item.id === stored))
    items.push({ id: stored, label: stored });
  return items;
}

/** The saved default while the list still has it, else „Standard“. */
export function defaultCloudEnv(cloud: CodexCloudSettings) {
  const chosen = cloud.defaultEnvironment;
  return cloud.environments.some((entry) => entry.id === chosen)
    ? chosen
    : STANDARD_ENVIRONMENT;
}

/**
 * The `cloud` part of a start: the trimmed prompt where the agent takes one,
 * the environment for Codex unless „Standard“ — both dropped on a resumed
 * session.
 */
export function cloudStart(
  agent: AgentId,
  session: SessionMode,
  prompt: string,
  environment: string = STANDARD_ENVIRONMENT,
): CloudStart {
  const shown = cloudControls(agent, session);
  const id = trimSpace(environment);
  return {
    prompt: shown.prompt === 'none' ? '' : trimSpace(prompt),
    ...(shown.environment && id && { environment: id }),
  };
}

/**
 * The options a cloud start carries (`cloudControls`): model and thinking
 * level where the agent takes them on this session, never extra arguments
 * (ADR-0018 → Launch). `options` are the ones a start sends (`sentOptions`),
 * so an effort the model cannot use is already `default`.
 */
export function cloudOptions(
  agent: AgentId,
  session: SessionMode,
  options: LaunchOptions,
): LaunchOptions {
  const shown = cloudControls(agent, session);
  return {
    ...options,
    model: shown.model ? options.model : 'default',
    effort: shown.effort ? options.effort : 'default',
    extraArgs: '',
  };
}

/**
 * Why a cloud start would be refused for its prompt, environment id or
 * model; `shimLabel` is the agent's label when its local CLI is an npm
 * `.cmd` shim. Empty when the native side may take it.
 */
export function cloudStartProblem(
  agent: AgentId,
  cloud: CloudStart | undefined,
  model: string,
  shimLabel = '',
) {
  const environment = cloud?.environment;
  return (
    cloudPromptProblem(agent, cloud, shimLabel) ||
    (environment !== undefined && !cloudIdValid(environment)
      ? ENVIRONMENT_INVALID
      : '') ||
    (cloudControls(agent, 'new').model ? modelProblem(model, agent) : '')
  );
}

/**
 * The inputs a start or an edit sends and the native side validates, as
 * natively (src-tauri/src/launch/cloud.rs → request_inputs): under Cloud only,
 * the prompt trimmed and dropped for an agent that takes none (Antigravity),
 * the environment trimmed, for Codex only; `{ prompt: '' }` without inputs.
 */
export function cloudInputs(
  agent: AgentId,
  env: EnvId,
  cloud: CloudStart | undefined,
): CloudStart | undefined {
  if (env !== 'cloud') return undefined;
  const id = trimSpace(cloud?.environment ?? '');
  return {
    prompt:
      promptMode(agent, env) === 'none' ? '' : trimSpace(cloud?.prompt ?? ''),
    ...(cloudControls(agent, 'new').environment && id && { environment: id }),
  };
}

/**
 * What a row stores, as natively (src-tauri/src/recents.rs → stored_cloud):
 * `cloudInputs`, on every Cloud row, with a prompt over the length limit
 * emptied and a malformed environment id dropped; undefined outside Cloud.
 */
export function storedCloud(
  agent: AgentId,
  env: EnvId,
  cloud: CloudStart | undefined,
): CloudStart | undefined {
  const inputs = cloudInputs(agent, env, cloud);
  if (!inputs) return undefined;
  const { prompt, environment } = inputs;
  return {
    prompt: [...prompt].length > MAX_PROMPT_CHARS ? '' : prompt,
    ...(environment && cloudIdValid(environment) && { environment }),
  };
}
