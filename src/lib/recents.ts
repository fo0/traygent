/*
 * The „Workspaces“ list as pure functions: newest first, one entry per
 * (folder, agent, env), at most `RECENT_LIMIT`. The native core owns the real
 * list; the demo and the panel's undo use these rules to mirror it.
 */
import { storedCloud } from './cloudStart';
import type {
  AgentId,
  CloudStart,
  EnvId,
  LaunchOptions,
  LaunchRequest,
  RecentSession,
} from './types';

export const RECENT_LIMIT = 20;

/** Stable per (lowercased folder, agent, env), like the native id. */
export function recentId(folder: string, agent: AgentId, env: EnvId) {
  return `${env}:${agent}:${folder.trim().toLowerCase()}`;
}

const newestFirst = (a: RecentSession, b: RecentSession) =>
  Date.parse(b.lastStartedAt) - Date.parse(a.lastStartedAt);

/**
 * The entry a start records: a new one, or the bumped existing one. A
 * repository start passes the folder derived from it. As natively
 * (src-tauri/src/recents.rs → upsert), `keepAgentModel` stays the entry's,
 * a start that kept the agent's model keeps the stored model and effort, the
 * Docker socket is stored for a Docker start only and `cloud` for a Cloud
 * start only (`cloudStart.ts → storedCloud`). A resumed cloud session sends no
 * prompt, environment or model, so an existing entry keeps its own.
 */
export function recordStart(
  list: readonly RecentSession[],
  request: LaunchRequest,
  now: Date = new Date(),
): RecentSession {
  const id = recentId(request.folder, request.agent, request.env);
  const previous = list.find((recent) => recent.id === id);
  const kept = request.keepAgentModel ? previous?.options : undefined;
  const resumed =
    request.env === 'cloud' && request.session !== 'new' ? previous : undefined;
  const cloud = storedCloud(
    request.agent,
    request.env,
    resumed ? resumed.cloud : request.cloud,
  );
  return {
    id,
    agent: request.agent,
    env: request.env,
    folder: request.folder.trim(),
    ...(request.repo && { repo: { ...request.repo } }),
    options: {
      ...request.options,
      ...(kept && { model: kept.model, effort: kept.effort }),
      ...(resumed && { model: resumed.options.model }),
    },
    ports: [...request.ports],
    lastStartedAt: now.toISOString(),
    starts: (previous?.starts ?? 0) + 1,
    ...(request.profile &&
      request.profile !== 'default' && { profile: request.profile }),
    ...(previous?.keepAgentModel && { keepAgentModel: true }),
    ...(request.dockerSocket &&
      request.env === 'docker' && { dockerSocket: true }),
    ...(cloud && { cloud }),
  };
}

/** Puts `recent` first, replacing the entry with its id; keeps the limit. */
export function upsertRecent(
  list: readonly RecentSession[],
  recent: RecentSession,
): RecentSession[] {
  return [recent, ...list.filter((item) => item.id !== recent.id)].slice(
    0,
    RECENT_LIMIT,
  );
}

export function withoutRecent(
  list: readonly RecentSession[],
  id: string,
): RecentSession[] {
  return list.filter((item) => item.id !== id);
}

/** The same start of a row: neither started again nor another row's. */
export const sameStart = (a: RecentSession, b: RecentSession) =>
  a.lastStartedAt === b.lastStartedAt && a.starts === b.starts;

/**
 * The undo of a removal, as natively (src-tauri/src/recents.rs → restore):
 * back at its place by start time under its recomputed id; in a full list the
 * oldest entry of another folder makes room, so the two rows of an undone
 * switch never push each other out. `taken` when another start holds the id
 * since the removal (the entry started again, or another row switched to it):
 * the holder stays; the same start, edited since, becomes the given entry.
 * `cloud` is kept for a Cloud entry only. Null for an entry
 * without a readable time or start count.
 */
export function restoreRecent(
  list: readonly RecentSession[],
  recent: RecentSession,
): RecentSession[] | 'taken' | null {
  if (Number.isNaN(Date.parse(recent.lastStartedAt)) || recent.starts < 1)
    return null;
  const { cloud: given, ...rest } = recent;
  const cloud = storedCloud(recent.agent, recent.env, given);
  const entry: RecentSession = {
    ...rest,
    id: recentId(recent.folder, recent.agent, recent.env),
    ...(cloud && { cloud }),
  };
  const holder = list.find((item) => item.id === entry.id);
  if (holder)
    return sameStart(holder, entry)
      ? list.map((item) => (item === holder ? entry : item))
      : 'taken';
  const others = [...list].sort(newestFirst);
  const folder = entry.folder.toLowerCase();
  while (others.length >= RECENT_LIMIT)
    // -1 (every row of this folder) removes the last one.
    others.splice(
      others
        .map((item) => item.folder.toLowerCase() !== folder)
        .lastIndexOf(true),
      1,
    );
  return [...others, entry].sort(newestFirst);
}

/**
 * „Bearbeiten …“, as natively (src-tauri/src/service.rs → update_recent): new
 * agent and environment (recomputes `id` and drops any duplicate entry
 * colliding on that id), options (trimmed, a blank model or effort `default`),
 * ports, profile (already normalized, `undefined` for „Standard“), „Modell &
 * Denken“ mode and Docker socket (Docker entries only) on the entry; its place,
 * start time and count stay; `cloud` (a Cloud entry only) as `storedCloud`
 * keeps it. Null when the id is no longer listed, or when the edit would
 * switch the entry into or out of Cloud, which the native side refuses.
 */
export function editRecent(
  list: readonly RecentSession[],
  id: string,
  agent: AgentId,
  env: EnvId,
  options: LaunchOptions,
  ports: readonly string[],
  profile?: string,
  keepAgentModel = false,
  dockerSocket = false,
  cloud?: CloudStart,
): RecentSession[] | null {
  const index = list.findIndex((item) => item.id === id);
  if (index < 0) return null;
  const current = list[index]!;
  if ((current.env === 'cloud') !== (env === 'cloud')) return null;
  // A cloud row takes the edit's inputs, else keeps its own.
  const inputs = cloud ?? current.cloud;
  const newId = recentId(current.folder, agent, env);
  const trimmed = {
    ...options,
    model: options.model.trim() || 'default',
    effort: options.effort.trim() || 'default',
    extraArgs: options.extraArgs.trim(),
  };
  const edited: RecentSession = {
    ...current,
    id: newId,
    agent,
    env,
    options: trimmed,
    ports: [...ports],
  };
  if (profile) edited.profile = profile;
  else delete edited.profile;
  if (keepAgentModel) edited.keepAgentModel = true;
  else delete edited.keepAgentModel;
  if (dockerSocket && env === 'docker') edited.dockerSocket = true;
  else delete edited.dockerSocket;
  const stored = storedCloud(agent, env, inputs);
  if (stored) edited.cloud = stored;
  else delete edited.cloud;
  const result: RecentSession[] = [];
  for (let i = 0; i < list.length; i++) {
    if (i === index) result.push(edited);
    else if (list[i]!.id !== newId) result.push(list[i]!);
  }
  return result;
}

/** Distinct folders of the recent sessions, newest first. */
export function recentFolders(
  list: readonly RecentSession[],
  limit = 8,
): string[] {
  const seen = new Set<string>();
  const folders: string[] = [];
  for (const recent of list) {
    const key = recent.folder.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    folders.push(recent.folder);
    if (folders.length === limit) break;
  }
  return folders;
}
