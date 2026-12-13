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
import type { CodexCloudEnvironment, CodexCloudSettings } from './types';

/** What the read sends and where: the disclosure the click consents to. */
export const FETCH_HINT =
  'Sendet das Zugriffstoken der Codex-CLI-Anmeldung an codex-cloud-backend.chatgpt.com (nicht offiziell dokumentierte Schnittstelle)';
/** Why the read is off: Cloud is ticked at most, not saved. */
export const FETCH_LOCKED = 'Erst Cloud aktivieren und speichern';

/** Why a typed entry cannot join the staged list; empty when it can. */
export function newCloudEntryProblem(
  list: readonly CodexCloudEnvironment[],
  entry: CodexCloudEnvironment,
) {
  const problem = cloudEntryProblem(entry);
  if (problem) return problem;
  if (list.some((item) => item.id === entry.id))
    return `Cloud-Environment-ID „${entry.id}“ ist doppelt vergeben.`;
  if (list.length >= MAX_CLOUD_ENVIRONMENTS)
    return `Höchstens ${MAX_CLOUD_ENVIRONMENTS} Cloud-Environments möglich.`;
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
