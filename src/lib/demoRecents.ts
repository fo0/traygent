/*
 * Synthetic „Workspaces“ sessions of the browser preview. Folders, repositories
 * and times are invented and never read from the machine.
 */
import type { AppSettings, Lang, RecentSession } from './types';
import { recentId } from './recents';
import { DEMO_CLONE_ROOT, DEMO_LOGIN } from './demoGithub';
import { textsIn } from './demoText';

export const DEMO_HOME = 'C:\\Users\\demo';

const MINUTE = 60_000;

/** The folder the demo's folder dialog „picks“, named in `lang`. */
export const demoPickedFolder = (lang: Lang) =>
  `${DEMO_HOME}\\${textsIn(lang).demo.folders.projects}\\demo-app`;

/**
 * Recent sessions relative to `now`, newest first, options over `defaults`;
 * the invented folders are named in `lang`.
 */
export function demoRecents(
  now: number,
  defaults: AppSettings['agents'],
  lang: Lang,
): RecentSession[] {
  const { projects, work, portal, notes } = textsIn(lang).demo.folders;
  const entries: [
    folder: string,
    agent: RecentSession['agent'],
    env: RecentSession['env'],
    options: Partial<RecentSession['options']>,
    ago: number,
    starts: number,
    ports?: string[],
    repo?: string | undefined,
    profile?: string | undefined,
    socket?: boolean,
  ][] = [
    [`${DEMO_HOME}\\${projects}\\traygent`, 'claude', 'local', {}, 5, 14],
    [
      `${DEMO_CLONE_ROOT}\\${DEMO_LOGIN}\\repo-watch`,
      'codex',
      'local',
      { model: 'gpt-6.1-sol', effort: 'high' },
      47,
      6,
      [],
      'repo-watch',
    ],
    [
      `D:\\${work}\\${portal}`,
      'claude',
      'docker',
      { model: 'opus', permission: 'bypass' },
      3 * 60,
      9,
      ['127.0.0.1:3000:3000', '127.0.0.1:5173:5173'],
      undefined,
      'test',
    ],
    [
      `${DEMO_HOME}\\${projects}\\agent-tools`,
      'opencode',
      'docker',
      { model: 'opencode/big-pickle' },
      26 * 60,
      3,
    ],
    [
      `D:\\${work}\\infra\\terraform-module`,
      'antigravity',
      'docker',
      { permission: 'auto' },
      3 * 24 * 60,
      2,
      [],
      undefined,
      undefined,
      true,
    ],
    [
      `${DEMO_HOME}\\${notes}`,
      'claude',
      'local',
      { effort: 'low', permission: 'ask' },
      9 * 24 * 60,
      1,
      [],
      undefined,
      'team',
    ],
  ];
  return entries.map(
    ([
      folder,
      agent,
      env,
      options,
      ago,
      starts,
      ports,
      repo,
      profile,
      socket,
    ]) => ({
      id: recentId(folder, agent, env),
      agent,
      env,
      folder,
      ...(repo && { repo: { owner: DEMO_LOGIN, name: repo } }),
      options: { ...defaults[agent], ...options },
      ports: ports ?? [],
      lastStartedAt: new Date(now - ago * MINUTE).toISOString(),
      starts,
      ...(profile && { profile }),
      ...(socket && { dockerSocket: true }),
    }),
  );
}
