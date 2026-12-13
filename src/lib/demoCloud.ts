/*
 * The browser preview under Cloud (ADR-0018). „Environments abrufen“ answers
 * invented Codex Cloud environments, never read from a provider; the native
 * read is gated the same way: only once Cloud is in the saved environments.
 * A cloud start and a cloud row's „Bearbeiten …“ are checked as natively, as
 * far as the preview can: it reads no `.git/config`, so every local demo
 * folder counts as a clone of the demo account's repository of that name.
 */
import { catalogEntry, effortProblem, shimStart } from './agents';
import {
  cloudControls,
  cloudInputs,
  cloudOptions,
  cloudStartProblem,
} from './cloudStart';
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

/**
 * What the native origin read refuses before the start is prepared
 * (src-tauri/src/service/cloud.rs → cloud_origin_read): a network folder,
 * the prompt and the environment id, then a folder that is no clone.
 */
export function demoCloudReadProblem(request: LaunchRequest): string {
  const folder = request.folder.trim();
  if (folder && NETWORK_PATH.test(folder)) return CLOUD_NEEDS_LOCAL;
  const cloud = cloudInputs(request.agent, 'cloud', request.cloud);
  return (
    cloudStartProblem(request.agent, cloud, 'default') ||
    (!request.repo && !demoOrigin(folder) ? CLOUD_NEEDS_REPO : '')
  );
}

/**
 * Why the preview refuses a cloud start once it is prepared: the origin
 * read's refusals, then the model and a prompt an npm shim would re-parse.
 */
export function demoCloudStartProblem(
  data: Snapshot,
  request: LaunchRequest,
): string {
  const entry = catalogEntry(data, request.agent);
  const cloud = cloudInputs(request.agent, 'cloud', request.cloud);
  return (
    demoCloudReadProblem(request) ||
    cloudStartProblem(
      request.agent,
      cloud,
      request.session === 'new' ? request.options.model : 'default',
      shimStart(data, request.agent, 'cloud') ? (entry?.label ?? '') : '',
    )
  );
}

/**
 * What the preview records for a cloud start in `folder`: the repository
 * always set, no ports or Docker socket, the cloud options only and the
 * `profile` the native side would keep (Claude Code's, none for „Standard“).
 */
export function demoCloudRequest(
  request: LaunchRequest,
  folder: string,
  profile?: string,
): LaunchRequest {
  const repo = request.repo ?? demoOrigin(folder);
  return {
    ...(profile && { profile }),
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
  data: Snapshot,
  agent: AgentId,
  options: LaunchOptions,
  cloud: CloudStart | undefined,
): string {
  const entry = catalogEntry(data, agent);
  return (
    cloudStartProblem(
      agent,
      cloudInputs(agent, 'cloud', cloud),
      options.model,
    ) ||
    (cloudControls(agent, 'new').effort ? effortProblem(entry, options) : '')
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

export const CLOUD_READ_BUSY =
  'Die Cloud-Environments werden bereits abgerufen.';
export const CLOUD_READ_TOO_SOON =
  'Bitte kurz warten, bevor die Cloud-Environments erneut abgerufen werden.';
/** Natively `cloud_envs/gate.rs → SPACING`. */
export const CLOUD_READ_SPACING_MS = 10_000;

/**
 * Single flight and spacing of „Environments abrufen“, as natively
 * (src-tauri/src/cloud_envs/gate.rs): one read at a time, none within
 * `CLOUD_READ_SPACING_MS` of the last admitted read's start; a refused call
 * does not move it, and a clock that went back counts as too soon.
 */
export class DemoCloudGate {
  #running = false;
  #lastStart: number | undefined;

  /** Admits a read at `now` (ms) or throws the refusal; call the result when it ends. */
  enter(now: number): () => void {
    if (this.#running) throw new Error(CLOUD_READ_BUSY);
    const last = this.#lastStart;
    if (last !== undefined && now - last < CLOUD_READ_SPACING_MS)
      throw new Error(CLOUD_READ_TOO_SOON);
    this.#running = true;
    this.#lastStart = now;
    return () => {
      this.#running = false;
    };
  }
}

/** The demo's answer to `codex_cloud_environments`; rejects in German. */
export function demoCloudEnvironments(
  settings: Pick<AppSettings, 'environments'>,
): CodexCloudEnvironment[] {
  if (!settings.environments.includes('cloud'))
    throw new Error(CLOUD_NOT_ENABLED);
  return structuredClone([...DEMO_CLOUD_ENVIRONMENTS]);
}
