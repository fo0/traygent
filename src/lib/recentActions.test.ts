import { describe, expect, it, vi } from 'vitest';
import type { Bridge } from './bridgeTypes';
import { createDemoBridge } from './demo';
import { Panel, UNDO_TIMEOUT, undoNotice } from './panel.svelte';
import { agentSwitchEdit } from './rowAgent';
import type { AgentId, RecentSession } from './types';

const UNWRITABLE = 'state.json konnte nicht geschrieben werden.';
const REFUSED = 'Eintrag kann nicht wiederhergestellt werden.';
const REMOVED = 'Aus „Workspaces“ entfernt.';

/** The panel over the demo bridge, which keeps the native list rules. */
async function demoPanel(over: (demo: Bridge) => Partial<Bridge> = () => ({})) {
  const demo = createDemoBridge(0);
  const panel = new Panel({
    bridge: { ...demo, ...over(demo) },
    native: true,
    observe: async () => () => {},
  });
  panel.accept(await demo.snapshot());
  return { demo, panel };
}
/** Fills the list to 20 with rows `C:\f…`, each older or newer than the ones before. */
async function fill(
  panel: Panel,
  demo: Bridge,
  side: 'older' | 'newer' = 'older',
) {
  const last = recents(panel).at(side === 'older' ? -1 : 0)!;
  for (let index = recents(panel).length; index < 20; index++)
    panel.accept(
      await demo.restoreRecent({
        ...last,
        agent: 'claude',
        env: 'local',
        folder: `C:\\f${index}`,
        ports: [],
        lastStartedAt: new Date(
          Date.parse(last.lastStartedAt) +
            index * (side === 'older' ? -3_600_000 : 1000),
        ).toISOString(),
      }),
    );
}
const texts = (panel: Panel) => panel.notices.items.map((item) => item.text);
const recents = (panel: Panel) => panel.snapshot!.recents;

describe('„Rückgängig“ of a removal', () => {
  it('is offered again beside the error when it failed; a later success clears both', async () => {
    const { panel } = await demoPanel((demo) => ({
      restoreRecent: vi
        .fn(demo.restoreRecent)
        .mockRejectedValueOnce(UNWRITABLE),
    }));
    const before = recents(panel);
    await panel.removeRecent(before[1]!);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() => expect(texts(panel)).toEqual([UNWRITABLE, REMOVED]));
    expect(undoNotice(panel.notices.items)?.timeout).toBe(UNDO_TIMEOUT);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() => expect(recents(panel)).toEqual(before));
    expect(texts(panel)).toEqual([]);
  });

  it('ends after three tries when the native side keeps refusing the row', async () => {
    const { panel } = await demoPanel(() => ({
      restoreRecent: async () => {
        throw REFUSED;
      },
    }));
    await panel.removeRecent(recents(panel)[1]!);
    let tries = 0;
    while (panel.undoRemoval() && tries < 10) {
      tries++;
      await vi.waitFor(() => expect(texts(panel)).toContain(REFUSED));
    }
    expect(tries).toBe(3);
    expect(texts(panel)).toEqual([REFUSED]);
  });

  it('names the row it pushes out of the full list', async () => {
    const { demo, panel } = await demoPanel();
    await fill(panel, demo);
    const [older, oldest] = recents(panel).slice(-2);
    await panel.removeRecent(oldest!);
    await panel.removeRecent(older!);
    await panel.launch({
      agent: 'claude',
      env: 'local',
      folder: 'C:\\neu',
      options: older!.options,
      session: 'new',
      ports: [],
    });
    panel.undoRemoval();
    await vi.waitFor(() => expect(recents(panel).at(-1)).toEqual(older));
    expect(recents(panel)).toHaveLength(20);
    expect(texts(panel).filter((text) => /Liste voll/.test(text))).toEqual([]);
    panel.undoRemoval();
    await vi.waitFor(() => expect(recents(panel).at(-1)).toEqual(oldest));
    expect(recents(panel)).toHaveLength(20);
    // The undo before it had just brought this row back.
    expect(texts(panel)).toContain('Liste voll (20): „f18“ ist entfallen.');
  });

  it('is not offered again once another start holds the row’s place', async () => {
    const { panel } = await demoPanel();
    const removed = recents(panel)[1]!;
    await panel.removeRecent(removed);
    const { agent, env, folder, options } = removed;
    await panel.launch({
      ...{ agent, env, folder, options },
      session: 'new',
      ports: [],
    });
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() =>
      expect(texts(panel)).toContain(
        'Dieser Workspace steht schon in „Workspaces“.',
      ),
    );
    expect(panel.undoRemoval()).toBe(false);
  });
});

describe('„Rückgängig“ of a switch onto another row’s place (#202)', () => {
  const REPLACED = 'Vorhandener Workspace ersetzt.';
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
    await vi.waitFor(() =>
      expect(texts(panel)).toContain(
        'Dieser Workspace steht schon in „Workspaces“.',
      ),
    );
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
    await vi.waitFor(() =>
      expect(texts(panel)).toContain(
        'Dieser Workspace steht schon in „Workspaces“.',
      ),
    );
  });

  it('works after the switched row was removed, in either order', async () => {
    for (const presses of [1, 2]) {
      const { panel, before, switched, dropped } = await twoRows();
      await switchTo(panel, switched, 'codex');
      await panel.removeRecent(
        recents(panel).find((row) => row.id === dropped.id)!,
      );
      expect(texts(panel)).toEqual([REPLACED, REMOVED]);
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
