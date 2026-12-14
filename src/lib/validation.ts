/*
 * Early, panel-side checks of what the user types. They mirror the native
 * rules in src-tauri/src/settings.rs, which validates again and has the last
 * word (docs/SPEC.md → Launch rules); these only keep an obviously invalid
 * value from reaching it.
 */
import { codexCloudProblem } from './codexCloud';
import { t } from './i18n';
import { envsProblem } from './environments';
import { dockerOnlyText, portListProblem } from './ports';
import { agentShare, shareProblems } from './profileShare';
import { agentsProblem } from './shownAgents';
import { validQuotaRefresh } from './quotaTypes';
import { CONTROL, DEFAULT_PROFILE, profilesProblem } from './profiles';
import type { AgentId, AppSettings, LaunchRequest } from './types';

export { portListProblem } from './ports';

/** ASCII quotes, the backtick and the typographic quotes PowerShell also reads as quotes. */
const QUOTES = /["'`‘’‚‛“”„]/;
/**
 * What cmd.exe re-parses when an npm `.cmd` shim forwards its arguments; `(`
 * `)` close the `IF EXIST … ( … %* )` block the shim forwards them in.
 */
export const SHIM_UNSAFE = /[&|<>^%!()]/;
const MAX_MODEL_CHARS = 128;
const MAX_EXTRA_ARGS_CHARS = 1000;
const MAX_IMAGE_CHARS = 255;
/** Model ids: ASCII letters, digits and `._:/@[]-`; `#` is built from the effort. */
const MODEL = /^[A-Za-z0-9._:/@[\]-]+$/;
/** OpenCode's `provider/model` form (`^[\w.-]+/[\w.:@/-]+$`). */
const PROVIDER_MODEL = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.:@/-]+$/;
/** Agents whose model must name its provider. */
const NEEDS_PROVIDER: ReadonlySet<AgentId> = new Set(['opencode']);
/** A model slug as `agy models` lists it: no `/`, `@` or brackets. */
const SLUG = /^[A-Za-z0-9][A-Za-z0-9._:-]*$/;
/** Agents whose model is a plain slug. */
const NEEDS_SLUG: ReadonlySet<AgentId> = new Set(['antigravity']);
/** Docker references: ASCII letters, digits and `._/:@-`, starting alphanumeric. */
const IMAGE = /^[A-Za-z0-9][A-Za-z0-9._/:@-]*$/;

/** Length in Unicode scalar values, as Rust counts `chars()`. */
const chars = (text: string) => [...text].length;

/** Extra CLI arguments: split on whitespace, no quotes, no control characters. */
export function argsProblem(text: string) {
  const value = text.trim();
  const messages = t().appSettings.validation;
  if (chars(value) > MAX_EXTRA_ARGS_CHARS) return messages.tooLong;
  if (CONTROL.test(value)) return messages.noControl;
  if (QUOTES.test(value)) return messages.noQuotes;
  return '';
}

/** Extra arguments for a CLI found as an npm `.cmd` shim, which cmd.exe re-parses. */
export function shimArgsProblem(text: string) {
  return SHIM_UNSAFE.test(text) ? t().appSettings.validation.shimUnsafe : '';
}

/**
 * A model id, `provider/model` or a plain slug where the agent needs it;
 * empty is the default.
 */
export function modelProblem(text: string, agent?: AgentId) {
  const value = text.trim();
  if (!value || value === 'default') return '';
  const messages = t().appSettings.validation;
  if (chars(value) > MAX_MODEL_CHARS) return messages.modelTooLong;
  // A leading `-` would turn the value into a flag of its own.
  if (value.startsWith('-') || !MODEL.test(value)) return messages.modelInvalid;
  if (agent && NEEDS_PROVIDER.has(agent) && !PROVIDER_MODEL.test(value))
    return messages.modelProvider;
  if (agent && NEEDS_SLUG.has(agent) && !SLUG.test(value))
    return messages.modelSlug;
  return '';
}

/** A Docker image reference such as `node:22-trixie`. */
export function imageProblem(text: string) {
  const value = text.trim();
  const messages = t().appSettings.validation;
  if (!value) return messages.imageMissing;
  if (value.length > MAX_IMAGE_CHARS || !IMAGE.test(value))
    return messages.imageInvalid;
  return '';
}

/**
 * `C:\…` / `C:/…` or a UNC path (`\\…` / `//…` and more), as Rust's
 * `launch::is_windows_absolute` decides it.
 */
export const WINDOWS_ABSOLUTE = /^(?:[A-Za-z]:[\\/]|(?:\\\\|\/\/)[\s\S])/;

/** A Windows folder the native core can check: absolute drive or UNC path. */
export function folderProblem(text: string) {
  const value = text.trim();
  const messages = t().appSettings.validation;
  if (!value) return messages.folderMissing;
  if (CONTROL.test(value)) return messages.noControl;
  if (!WINDOWS_ABSOLUTE.test(value)) return messages.folderAbsolute;
  return '';
}

/**
 * Why a start would be refused for its options; `shim` when the local CLI is
 * an npm `.cmd` shim. Empty when the native side may take it.
 */
export function optionsProblem(
  request: Pick<LaunchRequest, 'agent' | 'options'>,
  shim = false,
) {
  const { agent, options } = request;
  const args =
    argsProblem(options.extraArgs) ||
    (shim ? shimArgsProblem(options.extraArgs) : '');
  return (
    modelProblem(options.model, agent) ||
    (args ? t().appSettings.validation.extraArgs(args) : '')
  );
}

/** The published ports of a start, checked in the native order: Docker only. */
export function launchPortsProblem(
  request: Pick<LaunchRequest, 'env' | 'ports'>,
) {
  const problem = portListProblem(request.ports);
  if (problem) return problem;
  const any = request.ports.some((entry) => entry.trim());
  return request.env !== 'docker' && any ? dockerOnlyText() : '';
}

/** Field keys of the settings form, e.g. `agents.claude.extraArgs`. */
export type SettingsField =
  | `agents.${AgentId}.extraArgs`
  | `agents.${AgentId}.model`
  | `agents.${AgentId}.profiles`
  | `agents.${AgentId}.share.dirs`
  | `agents.${AgentId}.share.files`
  | `docker.images.${AgentId}`
  | 'docker.ports'
  | 'app.quotaRefreshMinutes'
  | 'environments'
  | 'codexCloud'
  | 'shownAgents'
  | 'github.cloneRoot';

/**
 * Every invalid field of the settings, with its message in the app language; `labels`
 * name the agents in the messages that name one, as natively.
 */
export function settingsProblems(
  settings: AppSettings,
  labels: Partial<Record<AgentId, string>> = {},
): Partial<Record<SettingsField, string>> {
  const problems: Partial<Record<SettingsField, string>> = {};
  if (
    settings.quotaRefreshMinutes !== undefined &&
    !validQuotaRefresh(settings.quotaRefreshMinutes)
  )
    problems['app.quotaRefreshMinutes'] = t().appSettings.quota.invalid;
  const environments = envsProblem(settings);
  if (environments) problems.environments = environments;
  const cloud = codexCloudProblem(settings.codexCloud);
  if (cloud) problems.codexCloud = cloud;
  const agents = agentsProblem(settings);
  if (agents) problems.shownAgents = agents;
  for (const agent of Object.keys(settings.agents) as AgentId[]) {
    const options = settings.agents[agent];
    const args = argsProblem(options.extraArgs);
    if (args) problems[`agents.${agent}.extraArgs`] = args;
    const model = modelProblem(options.model, agent);
    if (model) problems[`agents.${agent}.model`] = model;
    const chosen = settings.agentProfile[agent] ?? DEFAULT_PROFILE;
    const profiles = profilesProblem(settings.profiles[agent] ?? [], chosen);
    if (profiles) problems[`agents.${agent}.profiles`] = profiles;
    const share = shareProblems(
      agentShare(settings, agent),
      labels[agent] ?? agent,
    );
    if (share.dirs) problems[`agents.${agent}.share.dirs`] = share.dirs;
    if (share.files) problems[`agents.${agent}.share.files`] = share.files;
  }
  for (const agent of Object.keys(settings.docker.images) as AgentId[]) {
    const image = imageProblem(settings.docker.images[agent]);
    if (image) problems[`docker.images.${agent}`] = image;
  }
  const ports = portListProblem(settings.docker.ports);
  if (ports) problems['docker.ports'] = ports;
  // Empty is the default clone root; anything else is a folder.
  const cloneRoot = settings.github.cloneRoot.trim();
  const root = cloneRoot ? folderProblem(cloneRoot) : '';
  if (root) problems['github.cloneRoot'] = root;
  return problems;
}
