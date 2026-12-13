/*
 * Which environments the composer offers (`settings.environments`), mirroring
 * src-tauri/src/settings.rs: each once in canonical order, Lokal or Docker
 * among them, the default one of those two. Cloud (ADR-0018) is off until the
 * user ticks it. Hiding one is a display preference: recents keep their
 * environment and restart unchanged.
 */
import { ENVIRONMENTS } from './agents';
import { t } from './i18n';
import type { AppSettings, EnvId } from './types';

const ORDER: readonly EnvId[] = ENVIRONMENTS.map((env) => env.id);
/**
 * German, kept for the settings until the final i18n package moves them to
 * `noEnvironmentText` / `cloudDefaultText`.
 */
export const NO_ENVIRONMENT = 'Mindestens eine Umgebung muss aktiv sein.';
export const CLOUD_DEFAULT = 'Cloud kann nicht die Standard-Umgebung sein.';
export const noEnvironmentText = () => t().composer.envs.noneActive;
export const cloudDefaultText = () => t().composer.envs.cloudDefault;
/** What a fresh install offers: every environment but Cloud. */
export const DEFAULT_ENVS: readonly EnvId[] = ['local', 'docker', 'wsl'];

/**
 * Lokal and Docker keep the list valid and can be the default. WSL is listed
 * but not available yet; Cloud never counts toward „one must stay on“.
 */
const canStart = (env: EnvId) => env === 'local' || env === 'docker';

/** Each environment once, in canonical order. */
export const normalizeEnvs = (list: readonly EnvId[]): EnvId[] =>
  ORDER.filter((env) => list.includes(env));

/**
 * What the composer offers; a list without Lokal or Docker offers the
 * default list.
 */
export function shownEnvs(list: readonly EnvId[] | undefined): EnvId[] {
  const shown = normalizeEnvs(list ?? DEFAULT_ENVS);
  return shown.some(canStart) ? shown : [...DEFAULT_ENVS];
}

/** `env` while it is shown, else the first shown one that starts sessions. */
export function shownEnv(env: EnvId, list: readonly EnvId[] | undefined) {
  const shown = shownEnvs(list);
  return shown.includes(env) ? env : (shown.find(canStart) ?? 'local');
}

/** Turning `env` off would leave no environment that starts a session. */
export const lastEnv = (list: readonly EnvId[], env: EnvId) =>
  canStart(env) &&
  list.includes(env) &&
  !list.some((other) => other !== env && canStart(other));

/**
 * Shows or hides one environment in the staged settings; a hidden default
 * moves to the first shown environment that starts sessions.
 */
export function toggleEnv(settings: AppSettings, env: EnvId, on: boolean) {
  const rest = settings.environments.filter((item) => item !== env);
  settings.environments = normalizeEnvs(on ? [...rest, env] : rest);
  if (!settings.environments.includes(settings.defaultEnv))
    settings.defaultEnv =
      settings.environments.find(canStart) ?? settings.defaultEnv;
}

/** Why the native side would refuse the list; empty when it takes it. */
export function envsProblem(
  settings: Pick<AppSettings, 'environments' | 'defaultEnv'>,
) {
  const list = settings.environments;
  const text = t().composer.envs;
  if (settings.defaultEnv === 'cloud') return text.cloudDefault;
  if (!list.some(canStart))
    return list.length === 1 && list[0] === 'wsl'
      ? text.wslSoon
      : text.noneActive;
  if (!list.includes(settings.defaultEnv)) return text.defaultOff;
  return '';
}
