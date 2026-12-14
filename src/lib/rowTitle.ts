/*
 * The tooltip of a „Workspaces“ row's start. Its hit area covers the row
 * (owner request, #17), so it names everything the row shows; only the
 * permission and „Profil wechseln“ (#119) sit above it with tooltips of
 * their own.
 */
import { dateTime } from './format';
import { t } from './i18n';
import { exposedIp, exposedText, portLabel } from './ports';
import type { LaunchOptions, RecentSession } from './types';

export interface RowParts {
  recent: Pick<
    RecentSession,
    'folder' | 'keepAgentModel' | 'dockerSocket' | 'lastStartedAt' | 'ports'
  >;
  /** What a start sends (`agents.ts → sentOptions`). */
  options: Pick<LaunchOptions, 'model' | 'effort'>;
  /** The repository's accessible name, or `''`. */
  repo: string;
  envLabel: string;
  /** The profile's label, `''` for „Standard“. */
  profile: string;
  modelLabel: string;
  effortLabel: string;
  permissionLabel: string;
  portsTitle: string;
  /** The trimmed extra arguments. */
  args: string;
  /**
   * A cloud row's own parts (`rowCloud.ts`): the provider decides approvals
   * and no extra argument is sent, so they replace those options; profile,
   * model and thinking level show as the start sends them (`cloudOptions`).
   */
  cloud?: readonly string[] | undefined;
}

/**
 * Everything the start passes, „ · “-joined. Only options that differ from
 * „Standard“ go in; with „Modell & Denken“ „Agent“ (#43) the start sends
 * neither model nor effort.
 */
export function rowDetails(parts: RowParts) {
  const { recent, options, cloud } = parts;
  const text = t().dashboard.row;
  if (cloud)
    return [
      recent.folder,
      parts.repo,
      parts.envLabel,
      ...cloud,
      parts.profile && text.profile(parts.profile),
      options.model !== 'default' && text.model(parts.modelLabel),
      options.effort !== 'default' && text.thinking(parts.effortLabel),
      dateTime(recent.lastStartedAt),
    ]
      .filter((part) => !!part)
      .join(' · ');
  const optionTitle = recent.keepAgentModel
    ? text.agentModel
    : [
        options.model !== 'default' && text.model(parts.modelLabel),
        options.effort !== 'default' && text.thinking(parts.effortLabel),
      ]
        .filter((part) => !!part)
        .join(' · ');
  return [
    recent.folder,
    parts.repo,
    parts.envLabel,
    parts.profile && text.profile(parts.profile),
    optionTitle,
    text.permission(parts.permissionLabel),
    recent.ports.length && parts.portsTitle,
    recent.dockerSocket && text.socket,
    parts.args && text.args(parts.args),
    dateTime(recent.lastStartedAt),
  ]
    .filter((part) => !!part)
    .join(' · ');
}

/**
 * The ports a restart publishes: the chip shows the first host port, or the
 * first one the network reaches, with its IP, and how many more.
 */
export function rowPorts(ports: readonly string[]) {
  const exposed = ports.find((entry) => exposedIp(entry) !== null);
  const more = ports.length > 1 ? ` +${ports.length - 1}` : '';
  return {
    exposed: !!exposed,
    title: `${t().dashboard.row.ports(ports.join(', '))}${exposed ? ` · ${exposedText()}` : ''}`,
    text: ports.length ? `${portLabel(exposed ?? ports[0] ?? '')}${more}` : '',
  };
}
