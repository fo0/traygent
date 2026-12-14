/*
 * The saved Codex Cloud environments (`settings.codexCloud`, ADR-0018),
 * mirroring src-tauri/src/settings/codex_cloud.rs, which validates again and
 * has the last word: ids, names, the cap and the default.
 */
import { t } from './i18n';
import type { CodexCloudEnvironment, CodexCloudSettings } from './types';
import { trimSpace } from './unicodeTrim';

export const MAX_CLOUD_ENVIRONMENTS = 50;
const MAX_NAME_CHARS = 60;
/** 1–64 of `A-Z a-z 0-9 _ -`, starting with a letter or digit: never a flag. */
const ID = /^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$/;
/** Control and invisible format (`Cf`) characters, as Rust refuses them. */
const UNSAFE = /[\p{Cc}\p{Cf}]/u;

/** „Standard“: no saved environment, so a start sends no `--env`. */
export const STANDARD_ENVIRONMENT = '';

export const emptyCodexCloud = (): CodexCloudSettings => ({
  environments: [],
  defaultEnvironment: STANDARD_ENVIRONMENT,
});

export const cloudIdValid = (id: string) => ID.test(id);

/** Why a name is refused; empty when fine. Checked trimmed, as Rust stores it. */
export function cloudNameProblem(text: string) {
  const problem = t().agentSettings.cloud.problem;
  const name = trimSpace(text);
  if (!name) return problem.nameMissing;
  if ([...name].length > MAX_NAME_CHARS)
    return problem.nameTooLong(MAX_NAME_CHARS);
  if (UNSAFE.test(name)) return problem.nameInvalid;
  return '';
}

/** Why one entry is refused on its own; empty when fine. */
export function cloudEntryProblem(entry: CodexCloudEnvironment) {
  if (!cloudIdValid(trimSpace(entry.id)))
    return t().agentSettings.cloud.problem.idInvalid;
  return cloudNameProblem(entry.name);
}

/** Why the native side would refuse the list; empty when it takes it. */
export function codexCloudProblem(cloud: CodexCloudSettings) {
  const text = t().agentSettings.cloud.problem;
  const list = cloud.environments;
  if (list.length > MAX_CLOUD_ENVIRONMENTS)
    return text.tooMany(MAX_CLOUD_ENVIRONMENTS);
  const seen = new Set<string>();
  for (const entry of list) {
    const problem = cloudEntryProblem(entry);
    if (problem) return problem;
    const id = trimSpace(entry.id);
    if (seen.has(id)) return text.duplicate(id);
    seen.add(id);
  }
  const chosen = trimSpace(cloud.defaultEnvironment);
  if (chosen !== STANDARD_ENVIRONMENT && !seen.has(chosen))
    return text.defaultMissing;
  return '';
}

/** Trimmed, as the native side stores a valid list. */
export function normalizeCodexCloud(
  cloud: CodexCloudSettings | undefined,
): CodexCloudSettings {
  if (!cloud) return emptyCodexCloud();
  return {
    environments: cloud.environments.map((entry) => ({
      id: trimSpace(entry.id),
      name: trimSpace(entry.name),
    })),
    defaultEnvironment: trimSpace(cloud.defaultEnvironment),
  };
}
