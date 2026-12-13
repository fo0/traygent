import type {
  AgentDockerUpdate,
  AgentUpdateState,
  AgentUpdateStatus,
} from './types';
import { t } from './i18n';

/** The native and demo rejection while a run is in progress. */
export const AGENT_UPDATES_BUSY = 'Agenten werden bereits aktualisiert.';
/** The rejection while a detection runs or before the first one finished. */
export const AGENT_UPDATES_DETECTING =
  'Die Agenten werden noch gesucht. Bitte gleich noch einmal versuchen.';
/** The rejection without a ready agent CLI or Docker tools volume. */
export const AGENT_UPDATES_NONE = 'Kein Agent installiert.';
// The three constants above stay German until the demo moves to these.
/** `AGENT_UPDATES_BUSY` in the app language. */
export const agentUpdatesBusy = () => t().appSettings.agentUpdates.busy;
/** `AGENT_UPDATES_DETECTING` in the app language. */
export const agentUpdatesDetecting = () =>
  t().appSettings.agentUpdates.detecting;
/** `AGENT_UPDATES_NONE` in the app language. */
export const agentUpdatesNone = () => t().appSettings.agentUpdates.none;

/**
 * How a status row reads: its text, an optional tooltip with the same detail
 * for assistive tech, and its tone.
 */
export interface AgentUpdateText {
  text: string;
  title?: string;
  /** The tooltip's detail in words, read as part of the row. */
  detail?: string;
  /** `fail` draws the failed-state colour; every other state stays plain. */
  tone?: 'fail';
}

function singleStateText(
  state: AgentUpdateState,
  version?: string,
  from?: string,
  by?: string,
): AgentUpdateText {
  const text = t().appSettings.agentUpdates;
  switch (state) {
    case 'running':
      return { text: text.running };
    case 'updated':
      return version
        ? {
            text: text.updatedTo(version),
            ...(from && {
              title: `${from} → ${version}`,
              detail: text.before(from),
            }),
          }
        : { text: text.updated };
    case 'current':
      return { text: version ? text.currentAt(version) : text.current };
    case 'inUse':
      return {
        text: text.inUse,
        ...(by && { title: by, detail: by }),
      };
    case 'failed':
      return { text: text.failed, tone: 'fail' };
  }
}

function dockerOnlyText(docker: AgentDockerUpdate): AgentUpdateText {
  const { version, from, by } = docker;
  const text = t().appSettings.agentUpdates;
  switch (docker.state) {
    case 'running':
      return { text: text.dockerRunning };
    case 'updated':
      return version
        ? {
            text: text.dockerUpdatedTo(version),
            ...(from && {
              title: `Docker: ${from} → ${version}`,
              detail: text.dockerBefore(from),
            }),
          }
        : { text: text.dockerUpdated };
    case 'current':
      return {
        text: version ? text.dockerCurrentAt(version) : text.dockerCurrent,
      };
    case 'inUse':
      return {
        text: text.dockerInUseSkipped,
        ...(by && { title: by, detail: by }),
      };
    case 'failed':
      return { text: text.dockerFailed, tone: 'fail' };
  }
}

function dockerSuffix(
  docker: AgentDockerUpdate,
  localVersion?: string,
): string {
  const text = t().appSettings.agentUpdates;
  switch (docker.state) {
    case 'running':
      return text.dockerRunning;
    case 'updated':
      return docker.version
        ? text.dockerTo(docker.version)
        : text.dockerUpdated;
    case 'current':
      return docker.version && docker.version !== localVersion
        ? `Docker ${docker.version}`
        : text.dockerCurrent;
    case 'inUse':
      return text.dockerInUse;
    case 'failed':
      return text.dockerFailed;
  }
}

/** The state text of one agent's update row, in the app language. */
export function agentUpdateText(status: AgentUpdateStatus): AgentUpdateText {
  if (!status.docker) {
    return singleStateText(
      status.state,
      status.version,
      status.from,
      status.by,
    );
  }
  if (status.dockerOnly) {
    return dockerOnlyText(status.docker);
  }
  const docker = status.docker;
  const text = t().appSettings.agentUpdates;
  if (status.state === 'running' && docker.state === 'running') {
    return { text: text.running };
  }
  const local = singleStateText(
    status.state,
    status.version,
    status.from,
    status.by,
  );
  const titleParts: string[] = [];
  const detailParts: string[] = [];
  if (local.title) titleParts.push(text.localTitle(local.title));
  if (local.detail) detailParts.push(text.localDetail(local.detail));
  if (docker.state === 'updated' && docker.from && docker.version) {
    titleParts.push(`Docker: ${docker.from} → ${docker.version}`);
    detailParts.push(text.dockerBefore(docker.from));
  } else if (docker.state === 'inUse' && docker.by) {
    titleParts.push(`Docker: ${docker.by}`);
    detailParts.push(`Docker ${docker.by}`);
  } else if (docker.state === 'current' && docker.version) {
    titleParts.push(`Docker: ${docker.version}`);
  }
  const tone =
    status.state === 'failed' || docker.state === 'failed'
      ? ('fail' as const)
      : undefined;
  return {
    text: `${local.text} · ${dockerSuffix(docker, status.version)}`,
    ...(titleParts.length && { title: titleParts.join(' · ') }),
    ...(detailParts.length && { detail: detailParts.join(', ') }),
    ...(tone && { tone }),
  };
}
