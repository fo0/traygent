import type { Page } from '@playwright/test';
import type { LaunchRequest, RecentSession } from '../../src/lib/types';
import { nativeSnapshot } from './snapshot';
import { installTauriMock } from './tauriMock';

/** `count` synthetic rows `r1` … newest first, an hour apart. */
export const workspaces = (count: number): RecentSession[] =>
  Array.from({ length: count }, (_, index) => ({
    id: `local:claude:c:\\proj\\r${index + 1}`,
    agent: 'claude',
    env: 'local',
    folder: `C:\\proj\\r${index + 1}`,
    options: {
      model: 'default',
      effort: 'default',
      permission: 'auto',
      extraArgs: '',
    },
    ports: [],
    lastStartedAt: new Date(Date.now() - (index + 1) * 3_600_000).toISOString(),
    starts: index + 1,
  }));

/** The labelled native mock with „Workspaces“ that remove, restore and edit. */
export const installWorkspaces = (
  page: Page,
  recents: RecentSession[],
  language: 'de' | 'en' = 'de',
) =>
  installTauriMock(
    page,
    (snapshot, state) => (cmd, args) => {
      const change = (recents: RecentSession[]) => {
        snapshot = { ...snapshot, recents, revision: snapshot.revision + 1 };
        return snapshot;
      };
      const list = snapshot.recents;
      /** A start brings its row to the top, as `record_launch` does. */
      const toTop = (folder: string) => {
        const recent = list.find((item) => item.folder === folder) ?? list[0]!;
        change([recent, ...list.filter((item) => item !== recent)]);
        return { recent, snapshot };
      };
      if (state.fails[cmd]) throw state.fails[cmd];
      if (cmd === 'snapshot') return snapshot;
      if (cmd === 'refresh_detection') {
        if (state.notice) snapshot = { ...snapshot, notice: state.notice };
        return state.started ? toTop(state.started).snapshot : change(list);
      }
      if (cmd === 'remove_recent')
        return change(list.filter((item) => item.id !== args?.id));
      if (cmd === 'restore_recent') {
        const back = args?.recent as RecentSession;
        const holder = list.find((item) => item.id === back.id);
        if (holder && holder.lastStartedAt !== back.lastStartedAt)
          throw 'Dieser Workspace steht schon in „Workspaces“.';
        const start = (item: RecentSession) => Date.parse(item.lastStartedAt);
        return change(
          [...list.filter((item) => item !== holder), back].sort(
            (a, b) => start(b) - start(a),
          ),
        );
      }
      if (cmd === 'update_recent') {
        const old = list.find((item) => item.id === args?.id)!;
        const edited = { ...old, ...args } as RecentSession;
        edited.id = `${edited.env}:${edited.agent}:${edited.folder.toLowerCase()}`;
        return change(
          list
            .filter((item) => item === old || item.id !== edited.id)
            .map((item) => (item === old ? edited : item)),
        );
      }
      if (cmd === 'launch_session')
        return toTop((args?.request as LaunchRequest).folder);
      return null;
    },
    {
      arg: nativeSnapshot({ recents, language }),
      state: {
        fails: {} as Record<string, string>,
        /** The persistent warning the next refresh brings. */
        notice: '',
        /** The folder a start elsewhere brings to the top by then. */
        started: '',
      },
    },
  );
