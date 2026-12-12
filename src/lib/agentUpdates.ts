import type {
  AgentDockerUpdate,
  AgentUpdateState,
  AgentUpdateStatus,
} from './types';

/** The native and demo rejection while a run is in progress. */
export const AGENT_UPDATES_BUSY = 'Agenten werden bereits aktualisiert.';
/** The rejection while a detection runs or before the first one finished. */
export const AGENT_UPDATES_DETECTING =
  'Die Agenten werden noch gesucht. Bitte gleich noch einmal versuchen.';
/** The rejection without a ready agent CLI or Docker tools volume. */
export const AGENT_UPDATES_NONE = 'Kein Agent installiert.';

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
  switch (state) {
    case 'running':
      return { text: 'wird aktualisiert …' };
    case 'updated':
      return version
        ? {
            text: `aktualisiert auf ${version}`,
            ...(from && {
              title: `${from} → ${version}`,
              detail: `vorher ${from}`,
            }),
          }
        : { text: 'aktualisiert' };
    case 'current':
      return { text: version ? `aktuell · ${version}` : 'aktuell' };
    case 'inUse':
      return {
        text: 'in Benutzung – übersprungen',
        ...(by && { title: by, detail: by }),
      };
    case 'failed':
      return { text: 'fehlgeschlagen', tone: 'fail' };
  }
}

function dockerOnlyText(docker: AgentDockerUpdate): AgentUpdateText {
  const { version, from, by } = docker;
  switch (docker.state) {
    case 'running':
      return { text: 'Docker wird aktualisiert …' };
    case 'updated':
      return version
        ? {
            text: `Docker aktualisiert auf ${version}`,
            ...(from && {
              title: `Docker: ${from} → ${version}`,
              detail: `Docker vorher ${from}`,
            }),
          }
        : { text: 'Docker aktualisiert' };
    case 'current':
      return {
        text: version ? `Docker aktuell · ${version}` : 'Docker aktuell',
      };
    case 'inUse':
      return {
        text: 'Docker in Benutzung – übersprungen',
        ...(by && { title: by, detail: by }),
      };
    case 'failed':
      return { text: 'Docker fehlgeschlagen', tone: 'fail' };
  }
}

function dockerSuffix(
  docker: AgentDockerUpdate,
  localVersion?: string,
): string {
  switch (docker.state) {
    case 'running':
      return 'Docker wird aktualisiert …';
    case 'updated':
      return docker.version
        ? `Docker auf ${docker.version}`
        : 'Docker aktualisiert';
    case 'current':
      return docker.version && docker.version !== localVersion
        ? `Docker ${docker.version}`
        : 'Docker aktuell';
    case 'inUse':
      return 'Docker in Benutzung';
    case 'failed':
      return 'Docker fehlgeschlagen';
  }
}

/** The German state text of one agent's update row. */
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
  if (status.state === 'running' && docker.state === 'running') {
    return { text: 'wird aktualisiert …' };
  }
  const local = singleStateText(
    status.state,
    status.version,
    status.from,
    status.by,
  );
  const titleParts: string[] = [];
  const detailParts: string[] = [];
  if (local.title) titleParts.push(`Lokal: ${local.title}`);
  if (local.detail) detailParts.push(`Lokal ${local.detail}`);
  if (docker.state === 'updated' && docker.from && docker.version) {
    titleParts.push(`Docker: ${docker.from} → ${docker.version}`);
    detailParts.push(`Docker vorher ${docker.from}`);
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
