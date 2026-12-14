/*
 * Einstellungen → Agenten → Codex → „Cloud-Environments“ (ADR-0018): the
 * staged list's manual add and remove as pure rules, and the two tooltips of
 * „Environments abrufen“.
 */
import {
  MAX_CLOUD_ENVIRONMENTS,
  STANDARD_ENVIRONMENT,
  cloudEntryProblem,
} from './codexCloud';
import { t } from './i18n';
import type { CodexCloudEnvironment, CodexCloudSettings } from './types';

/** What the read sends and where: the disclosure the click consents to. */
export const fetchHint = () => t().agentSettings.cloud.fetchHint;
/** Why the read is off: Cloud is ticked at most, not saved. */
export const fetchLocked = () => t().agentSettings.cloud.fetchLocked;

/** Why a typed entry cannot join the staged list; empty when it can. */
export function newCloudEntryProblem(
  list: readonly CodexCloudEnvironment[],
  entry: CodexCloudEnvironment,
) {
  const problem = cloudEntryProblem(entry);
  if (problem) return problem;
  const text = t().agentSettings.cloud.problem;
  if (list.some((item) => item.id === entry.id))
    return text.duplicate(entry.id);
  if (list.length >= MAX_CLOUD_ENVIRONMENTS)
    return text.tooMany(MAX_CLOUD_ENVIRONMENTS);
  return '';
}

/** The staged list without `id`; a removed default falls back to „Standard“. */
export function withoutCloudEntry(
  cloud: CodexCloudSettings,
  id: string,
): CodexCloudSettings {
  return {
    environments: cloud.environments.filter((entry) => entry.id !== id),
    defaultEnvironment:
      cloud.defaultEnvironment === id
        ? STANDARD_ENVIRONMENT
        : cloud.defaultEnvironment,
  };
}
