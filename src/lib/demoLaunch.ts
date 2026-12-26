/*
 * The browser preview's start and „Bearbeiten …“ as the native side decides
 * them: the checks in the native order, every refusal in the app language, and
 * the entry the list then holds. Nothing starts; every demo folder exists.
 */
import {
  agentLabel,
  agentStatus,
  catalogEntry,
  effortProblem,
  envStatus,
} from './agents';
import type { RecentEdit } from './bridgeTypes';
import { launchUpdateProblem } from './demoAgentUpdates';
import {
  demoCloudEditProblem,
  demoCloudReadProblem,
  demoCloudRequest,
  demoCloudStartProblem,
  fromCloud,
  toCloud,
} from './demoCloud';
import { devDriveRoot, driveLetter } from './devDrive';
import { t } from './i18n';
import { normalizePorts } from './ports';
import {
  editedProfile,
  launchProfileProblem,
  profileMissing,
} from './profiles';
import { editRecent, recordStart } from './recents';
import { cloneFolder, repoProblem } from './target';
import type { LaunchRequest, RecentSession, Snapshot } from './types';
import {
  folderProblem,
  launchPortsProblem,
  optionsProblem,
} from './validation';

/** The entry a demo start records; throws the refusal. */
export function demoLaunch(
  data: Snapshot,
  request: LaunchRequest,
): RecentSession {
  const label = agentLabel(data, request.agent);
  const text = t().demo.launch;
  const cloud = request.env === 'cloud';
  // Cloud has no probe of its own: its readiness is the local CLI's.
  if (
    request.env === 'wsl' ||
    (!cloud && envStatus(data, request.env)?.state !== 'ready')
  )
    throw new Error(text.notReady);
  const { repo } = request;
  const given = request.folder.trim();
  const folder =
    (repo ? repoProblem(repo) : '') ||
    (repo && !given ? '' : folderProblem(request.folder));
  // As natively, a cloud start the agent supports reads the folder's origin
  // first: its folder, prompt and environment id are refused before the
  // update check; an unsupported pair is refused by the plan after it.
  const supported = !!catalogEntry(data, request.agent)?.environments.includes(
    request.env,
  );
  const read =
    cloud && supported ? folder || demoCloudReadProblem(request) : '';
  if (read) throw new Error(read);
  const updating = launchUpdateProblem(data, request);
  if (updating) throw new Error(updating);
  if (cloud && !supported)
    throw new Error(folder || text.wrongEnvironment(label));
  if (
    (request.env === 'local' || cloud) &&
    agentStatus(data, request.agent, 'local')?.state !== 'ready'
  )
    throw new Error(text.notInstalled(label));
  const problem =
    folder ||
    (cloud
      ? demoCloudStartProblem(data, request)
      : optionsProblem(request) || launchPortsProblem(request)) ||
    launchProfileProblem(data, request);
  if (problem) throw new Error(problem);
  if (
    request.env === 'docker' &&
    data.settings.docker.ghToken &&
    !data.github.account
  )
    throw new Error(text.noGithubAccount);
  // A repository start reuses the folder it brings (a recent's restart),
  // else starts in its clone folder, as natively; nothing clones.
  const root = request.devDrive
    ? devDriveRoot(request.devDrive)
    : data.settings.github.cloneRoot.trim() || data.github.defaultCloneRoot;
  const target = repo && !given ? cloneFolder(root, repo) : request.folder;
  if (request.devDrive && driveLetter(target) !== request.devDrive)
    throw new Error(t().demo.devDrive.notOn(request.devDrive));
  // Normalized like natively: the recent stores what the start published
  // and the selected profile („Standard“ is omitted).
  const { profile: wanted, ...rest } = request;
  const profile = editedProfile(data.settings, rest.agent, rest.env, wanted);
  if (cloud)
    return recordStart(
      data.recents,
      demoCloudRequest(request, target, profile ?? undefined),
    );
  return recordStart(data.recents, {
    ...rest,
    folder: target,
    ports: normalizePorts(request.ports),
    ...(profile && { profile }),
  });
}

/** The list after a demo „Bearbeiten …“; throws the refusal. */
export function demoEdit(
  data: Snapshot,
  id: string,
  ...[
    agent,
    env,
    options,
    ports,
    profile,
    keepAgentModel,
    socket,
    cloud,
  ]: RecentEdit
): RecentSession[] {
  const recent = data.recents.find((item) => item.id === id);
  if (!recent) throw new Error(t().demo.launch.recentGone);
  if (env === 'wsl') throw new Error(t().composer.envs.wslSoon);
  const entry = data.catalog.find((item) => item.id === agent);
  if (entry && !entry.environments.includes(env))
    throw new Error(t().demo.launch.wrongEnvironment(entry.label));
  if ((recent.env === 'cloud') !== (env === 'cloud'))
    throw new Error(env === 'cloud' ? toCloud() : fromCloud());
  const problem =
    env === 'cloud'
      ? demoCloudEditProblem(data, agent, options, cloud ?? recent.cloud)
      : optionsProblem({ agent, options }) ||
        effortProblem(entry, options) ||
        launchPortsProblem({ env, ports });
  if (problem) throw new Error(problem);
  const stored = editedProfile(data.settings, agent, env, profile);
  if (stored === null) throw new Error(profileMissing());
  return (
    editRecent(
      data.recents,
      id,
      agent,
      env,
      structuredClone(options),
      normalizePorts(ports),
      stored,
      keepAgentModel,
      socket,
      cloud,
    ) ?? data.recents
  );
}
