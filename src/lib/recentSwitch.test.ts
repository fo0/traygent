import { describe, expect, it, vi } from 'vitest';
import type { Bridge } from './bridgeTypes';
import { type Panel, UNDO_TIMEOUT, undoNotice } from './panel.svelte';
import {
  TAKEN,
  UNWRITABLE,
  demoPanel,
  fill,
  recents,
  removedText,
  texts,
} from './recentActions.fixture';
import { agentSwitchEdit } from './rowAgent';
import type { AgentId, RecentSession } from './types';

describe('„Rückgängig“ of a switch onto another row’s place (#202)', () => {
  const REPLACED = 'Ersetzt: „kunden-portal“';
  /**
   * Two rows of one folder: Claude Code in Docker with its own options, a
   * profile and ports, and an older Codex one.
   */
  async function twoRows(over?: (demo: Bridge) => Partial<Bridge>) {
    const made = await demoPanel(over);
    const switched = recents(made.panel).find((row) => row.profile)!;
    const dropped: RecentSession = {
      ...switched,
      agent: 'codex',
      options: { ...switched.options, model: 'gpt-6.1-sol', effort: 'high' },
      ports: [],
      lastStartedAt: new Date(
        Date.parse(switched.lastStartedAt) - 40 * 3_600_000,
      ).toISOString(),
      starts: 7,
    };
    delete dropped.profile;
    made.panel.accept(await made.demo.restoreRecent(dropped));
    const before = recents(made.panel);
    return {
      ...made,
      switched,
      before,
      dropped: before.find((row) => row.starts === 7)!,
    };
  }
  const switchTo = (panel: Panel, row: RecentSession, agent: AgentId) =>
    panel.updateRecent(row, ...agentSwitchEdit(panel.snapshot!, row, agent));

  it('brings both rows back as they were', async () => {
    const { panel, before, switched } = await twoRows();
    await switchTo(panel, switched, 'codex');
    expect(recents(panel)).toHaveLength(before.length - 1);
    expect(texts(panel)).toEqual([REPLACED]);
    expect(undoNotice(panel.notices.items)?.timeout).toBe(UNDO_TIMEOUT);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() => expect(recents(panel)).toEqual(before));
    expect(texts(panel)).toEqual([]);
  });

  it('keeps a removal or an edit asked for while it runs off the row it brings back', async () => {
    const GONE = 'Dieser Workspace steht nicht mehr in „Workspaces“.';
    const slow = (demo: Bridge) => ({
      restoreRecent: async (row: RecentSession) => {
        await new Promise((resolve) => setTimeout(resolve, 5));
        return demo.restoreRecent(row);
      },
    });
    for (const change of ['removal', 'edit'] as const) {
      const { panel, before, switched, dropped } = await twoRows(slow);
      await switchTo(panel, switched, 'codex');
      const there = recents(panel).find((row) => row.id === dropped.id)!;
      panel.undoRemoval();
      if (change === 'removal') await panel.removeRecent(there);
      else
        await expect(switchTo(panel, there, 'opencode')).rejects.toThrow(GONE);
      await vi.waitFor(() => expect(recents(panel)).toEqual(before));
      expect(texts(panel)).toEqual([]);
    }
  });

  it('brings the options back after a switch back by hand', async () => {
    const { panel, before, switched, dropped } = await twoRows();
    await switchTo(panel, switched, 'codex');
    const there = recents(panel).find((row) => row.id === dropped.id)!;
    await switchTo(panel, there, 'claude');
    expect(recents(panel).find((row) => row.id === switched.id)).not.toEqual(
      switched,
    );
    panel.undoRemoval();
    await vi.waitFor(() => expect(recents(panel)).toEqual(before));
  });

  it('brings the row back with an edit that was not written yet at the switch', async () => {
    const { panel, before, switched } = await twoRows((demo) => ({
      updateRecent: async (...edit) => {
        await new Promise((resolve) => setTimeout(resolve, 5));
        return demo.updateRecent(...edit);
      },
    }));
    const { agent, env, options, ports, profile } = switched;
    const edited = { ...options, extraArgs: '--verbose' };
    const edit = panel.updateRecent(
      ...([switched, agent, env, edited, ports ?? [], profile] as const),
      ...([false, false] as const),
    );
    await Promise.all([edit, switchTo(panel, switched, 'codex')]);
    expect(recents(panel)).toHaveLength(before.length - 1);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() =>
      expect(
        recents(panel).find((row) => row.id === switched.id),
      ).toMatchObject({ options: edited }),
    );
  });

  it('keeps both rows in a full list, even as the oldest, and names the one that goes', async () => {
    const { demo, panel, switched, dropped } = await twoRows();
    for (const row of recents(panel))
      if (row.folder !== switched.folder) await panel.removeRecent(row);
    await fill(panel, demo, 'newer');
    await switchTo(panel, switched, 'codex');
    const { options } = switched;
    await panel.launch({
      ...{ agent: 'claude', env: 'local', folder: 'C:\\neu', options },
      session: 'new',
      ports: [],
    });
    expect(recents(panel)).toHaveLength(20);
    panel.undoRemoval();
    await vi.waitFor(() =>
      expect(texts(panel)).toContain('Liste voll (20): „f2“ ist entfallen.'),
    );
    expect(recents(panel)).toHaveLength(20);
    expect(recents(panel).slice(-2)).toEqual([switched, dropped]);
  });

  it('is not offered when no other row is replaced', async () => {
    const { panel, switched } = await twoRows();
    await switchTo(panel, switched, 'opencode');
    expect(texts(panel)).toEqual([]);
    expect(panel.undoRemoval()).toBe(false);
  });

  it.each(['restoreRecent', 'removeRecent'] as const)(
    'loses no row when a %s of it fails, and finishes on the next try',
    async (failing) => {
      for (const failAt of failing === 'restoreRecent' ? [1, 2] : [1]) {
        let calls = -Infinity;
        const { panel, before, switched, dropped } = await twoRows((demo) => ({
          [failing]: async (given: never) => {
            if (++calls === failAt) throw UNWRITABLE;
            return demo[failing](given);
          },
        }));
        await switchTo(panel, switched, 'codex');
        const replaced = recents(panel).find((row) => row.id === dropped.id)!;
        calls = 0;
        panel.undoRemoval();
        await vi.waitFor(() =>
          expect(texts(panel)).toEqual([UNWRITABLE, REPLACED]),
        );
        // The switched row is there in its old or its new shape.
        expect(
          recents(panel).some(
            (row) =>
              row.starts === replaced.starts && row.folder === switched.folder,
          ),
        ).toBe(true);
        panel.undoRemoval();
        await vi.waitFor(() => expect(recents(panel)).toEqual(before));
        expect(texts(panel)).toEqual([]);
      }
    },
  );

  it('keeps the switched row’s newer start and says why the other stays away', async () => {
    const { panel, before, switched, dropped } = await twoRows();
    await switchTo(panel, switched, 'codex');
    const { agent, env, folder, options } = dropped;
    await panel.launch({
      ...{ agent, env, folder, options },
      session: 'new',
      ports: [],
    });
    const started = recents(panel)[0]!;
    expect(started.id).toBe(dropped.id);
    panel.undoRemoval();
    await vi.waitFor(() => expect(texts(panel)).toContain(TAKEN));
    expect(panel.undoRemoval()).toBe(false);
    expect(recents(panel)).toEqual([
      started,
      ...before.filter((row) => row.id !== dropped.id),
    ]);
  });

  it('keeps a newer start of the old agent and still brings the other row back', async () => {
    const { panel, before, switched, dropped } = await twoRows();
    await switchTo(panel, switched, 'codex');
    const { agent, env, folder, options } = switched;
    await panel.launch({
      ...{ agent, env, folder, options },
      session: 'new',
      ports: [],
    });
    const started = recents(panel)[0]!;
    panel.undoRemoval();
    await vi.waitFor(() =>
      expect(recents(panel)).toEqual([
        started,
        ...before.filter((row) => row.id !== switched.id),
      ]),
    );
    expect(recents(panel).some((row) => row.id === dropped.id)).toBe(true);
    await vi.waitFor(() => expect(texts(panel)).toContain(TAKEN));
  });

  it.each([true, false])(
    'waits for a running start of the switched row (started: %s)',
    async (starts) => {
      let settle = () => {};
      const { panel, before, switched, dropped } = await twoRows((demo) => ({
        launchSession: async (request) => {
          await new Promise<void>((resolve) => (settle = resolve));
          if (!starts) throw 'Ordner nicht gefunden.';
          return demo.launchSession(request);
        },
      }));
      await switchTo(panel, switched, 'codex');
      const there = recents(panel).find((row) => row.id === dropped.id)!;
      const { agent, env, folder, options } = there;
      const launch = panel.launch({
        ...{ agent, env, folder, options },
        session: 'new',
        ports: [],
      });
      expect(panel.undoRemoval()).toBe(true);
      await new Promise((resolve) => setTimeout(resolve, 30));
      expect(recents(panel)).toContainEqual(there);
      settle();
      await launch;
      if (!starts) {
        await vi.waitFor(() => expect(recents(panel)).toEqual(before));
        return;
      }
      // The newer start wins, the switched row returns, a message says why.
      await vi.waitFor(() => expect(texts(panel)).toContain(TAKEN));
      expect(recents(panel)[0]).toMatchObject({ id: dropped.id, options });
      expect(recents(panel)).toContainEqual(switched);
    },
  );

  it('never waits for the start of another row', async () => {
    const { panel, before, switched } = await twoRows(() => ({
      launchSession: () => new Promise(() => {}),
    }));
    await switchTo(panel, switched, 'codex');
    void panel.launch({
      ...{ agent: 'opencode', env: 'local', folder: 'C:\\neu' },
      options: switched.options,
      session: 'new',
      ports: [],
    });
    panel.undoRemoval();
    await vi.waitFor(() => expect(recents(panel)).toEqual(before));
  });

  it('keeps one offer per switch of the same pair', async () => {
    const { panel, switched, dropped } = await twoRows();
    await switchTo(panel, switched, 'codex');
    const { agent, env, folder, options } = switched;
    await panel.launch({
      ...{ agent, env, folder, options },
      session: 'new',
      ports: [],
    });
    const again = recents(panel)[0]!;
    await switchTo(panel, again, 'codex');
    const offers = () =>
      texts(panel).filter((text) => text === REPLACED).length;
    expect(offers()).toBe(2);
    panel.undoRemoval();
    panel.undoRemoval();
    await vi.waitFor(() => expect(recents(panel)).toContainEqual(dropped));
    expect(recents(panel)).toContainEqual(again);
    expect(offers()).toBe(0);
  });

  it('keeps the offer of a removed row beside a later one of its place', async () => {
    const { panel, before, switched, dropped } = await twoRows();
    await panel.removeRecent(dropped);
    await switchTo(panel, switched, 'codex');
    await panel.removeRecent(
      recents(panel).find((row) => row.id === dropped.id)!,
    );
    expect(texts(panel)).toEqual([removedText(dropped), removedText(dropped)]);
    panel.notices.items[0]!.action!.run();
    await vi.waitFor(() =>
      expect(recents(panel)).toEqual(
        before.filter((row) => row.id !== switched.id),
      ),
    );
  });

  it.each(['newest', 'oldest'])(
    'undoes a chain of switches %s first, without a false message',
    async (first) => {
      const { panel, demo, before, switched, dropped } = await twoRows();
      const third: RecentSession = {
        ...dropped,
        agent: 'opencode',
        options: { ...dropped.options, model: 'opencode/big-pickle' },
        starts: 8,
      };
      panel.accept(await demo.restoreRecent(third));
      await switchTo(panel, switched, 'codex');
      await switchTo(
        panel,
        recents(panel).find((row) => row.id === dropped.id)!,
        'opencode',
      );
      expect(texts(panel)).toEqual([REPLACED, REPLACED]);
      if (first === 'oldest') panel.notices.items[0]!.action!.run();
      else panel.undoRemoval();
      panel.undoRemoval();
      await vi.waitFor(() => {
        expect(recents(panel)).toHaveLength(before.length + 1);
        for (const row of before) expect(recents(panel)).toContainEqual(row);
      });
      expect(recents(panel).find((row) => row.starts === 8)?.agent).toBe(
        'opencode',
      );
      expect(texts(panel)).toEqual([]);
    },
  );

  it('works after the switched row was removed, in either order', async () => {
    for (const presses of [1, 2]) {
      const { panel, before, switched, dropped } = await twoRows();
      await switchTo(panel, switched, 'codex');
      await panel.removeRecent(
        recents(panel).find((row) => row.id === dropped.id)!,
      );
      expect(texts(panel)).toEqual([REPLACED, removedText(dropped)]);
      if (presses === 2) {
        // Newest first: the removal, then the switch.
        panel.undoRemoval();
        await vi.waitFor(() => expect(texts(panel)).toEqual([REPLACED]));
        panel.undoRemoval();
      } else panel.notices.items[0]!.action!.run();
      await vi.waitFor(() => expect(recents(panel)).toEqual(before));
    }
  });
});
