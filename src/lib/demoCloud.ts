/*
 * The browser preview under Cloud (ADR-0018). „Environments abrufen“ answers
 * invented Codex Cloud environments, never read from a provider; the native
 * read is gated the same way: only once Cloud is in the saved environments.
 * A cloud start and a cloud row's „Bearbeiten …“ are checked as natively, as
 * far as the preview can: it reads no `.git/config`, so every local demo
 * folder counts as a clone of the demo account's repository of that name.
 */
import { catalogEntry, shimStart } from './agents';
import { cloudOptions, cloudStartProblem, storedCloud } from './cloudStart';
import { DEMO_LOGIN } from './demoGithub';
import { folderName } from './folderPath';
import { repoRef } from './target';
import type {
  AgentId,
  AppSettings,
  CloudStart,
  CodexCloudEnvironment,
  LaunchOptions,
  LaunchRequest,
  RepoRef,
  Snapshot,
} from './types';

/** A row never changes sides, as `update_recent` refuses it natively. */
export const TO_CLOUD =
  'Ein Workspace kann nicht nachträglich auf Cloud umgestellt werden.';
export const FROM_CLOUD =
  'Ein Cloud-Workspace kann die Umgebung nicht wechseln.';
export const CLOUD_NEEDS_LOCAL = 'Cloud braucht einen lokalen Ordner.';
export const CLOUD_NEEDS_REPO = 'Cloud braucht ein GitHub-Repository.';
/** A UNC path, as `launch::is_network_path` decides it. */
const NETWORK_PATH = /^(?:\\\\|\/\/)/;

/** The repository a demo folder stands for; null when its name is none. */
const demoOrigin = (folder: string): RepoRef | null =>
  repoRef(DEMO_LOGIN, folderName(folder));

/** Why the preview refuses a cloud start's own inputs; empty when fine. */
export function demoCloudStartProblem(
  data: Snapshot,
  request: LaunchRequest,
): string {
  const entry = catalogEntry(data, request.agent);
  const folder = request.folder.trim();
  if (folder && NETWORK_PATH.test(folder)) return CLOUD_NEEDS_LOCAL;
  if (!request.repo && !demoOrigin(folder)) return CLOUD_NEEDS_REPO;
  const cloud = storedCloud(request.agent, 'cloud', request.cloud);
  return cloudStartProblem(
    request.agent,
    cloud,
    request.session === 'new' ? request.options.model : 'default',
    shimStart(data, request.agent, 'cloud') ? (entry?.label ?? '') : '',
  );
}

/**
 * What the preview records for a cloud start in `folder`: the repository
 * always set, no ports, profile or Docker socket, the cloud options only.
 */
export function demoCloudRequest(
  request: LaunchRequest,
  folder: string,
): LaunchRequest {
  const repo = request.repo ?? demoOrigin(folder);
  return {
    agent: request.agent,
    env: 'cloud',
    folder,
    ...(repo && { repo: { owner: repo.owner, name: repo.name } }),
    options: cloudOptions(request.agent, request.session, request.options),
    session: request.session,
    ports: [],
    cloud: request.cloud ?? { prompt: '' },
  };
}

/** Why the preview refuses a cloud row's „Bearbeiten …“; empty when fine. */
export function demoCloudEditProblem(
  agent: AgentId,
  options: LaunchOptions,
  cloud: CloudStart | undefined,
): string {
  return cloudStartProblem(
    agent,
    storedCloud(agent, 'cloud', cloud),
    options.model,
  );
}

/** What the native side answers until Cloud is saved as shown. */
export const CLOUD_NOT_ENABLED = 'Erst Cloud aktivieren und speichern.';

/** Synthetic entries in the shape the provider's ids are assumed to have. */
const DEMO_CLOUD_ENVIRONMENTS: readonly CodexCloudEnvironment[] = [
  { id: 'env_demo_webshop', name: 'Demo-Webshop' },
  { id: 'env_demo_api', name: 'Demo-API (Staging)' },
  { id: 'env_demo_docs', name: 'Demo-Dokumentation' },
];

/** The demo's answer to `codex_cloud_environments`; rejects in German. */
export function demoCloudEnvironments(
  settings: Pick<AppSettings, 'environments'>,
): CodexCloudEnvironment[] {
  if (!settings.environments.includes('cloud'))
    throw new Error(CLOUD_NOT_ENABLED);
  return structuredClone([...DEMO_CLOUD_ENVIRONMENTS]);
}
