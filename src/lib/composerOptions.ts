/*
 * The „Neue Session“ options mixed per field from the saved defaults and
 * what the user picked for the next start.
 */
import { modelChangedPatch } from './agents';
import type { AgentCatalogEntry, LaunchOptions } from './types';

/** A thinking level the model lacks becomes its default, as on a model change. */
export function fittedOptions(
  entry: AgentCatalogEntry | undefined,
  options: LaunchOptions,
): LaunchOptions {
  const { model, effort } = options;
  return { ...options, ...modelChangedPatch(entry, model, effort) };
}

/**
 * The form's options after a saved settings dialog: a changed default
 * replaces its own option, every other one keeps what the user picked.
 */
export function followedOptions(
  entry: AgentCatalogEntry | undefined,
  now: LaunchOptions,
  previous: LaunchOptions,
  defaults: LaunchOptions,
): LaunchOptions {
  const from = (key: keyof LaunchOptions) =>
    defaults[key] === previous[key] ? now : defaults;
  return fittedOptions(entry, {
    model: from('model').model,
    effort: from('effort').effort,
    permission: from('permission').permission,
    extraArgs: from('extraArgs').extraArgs,
  });
}
