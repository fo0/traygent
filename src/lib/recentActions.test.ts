import { describe, expect, it, vi } from 'vitest';
import { UNDO_TIMEOUT, undoNotice } from './panel.svelte';
import {
  TAKEN,
  UNWRITABLE,
  demoPanel,
  fill,
  recents,
  removedText,
  texts,
} from './recentActions.fixture';

const REFUSED = 'Eintrag kann nicht wiederhergestellt werden.';

describe('„Rückgängig“ of a removal', () => {
  it('names no row as pushed out that was removed while the undo ran', async () => {
    let release = () => {};
    const { panel } = await demoPanel((demo) => ({
      restoreRecent: async (recent) => {
        await new Promise<void>((resolve) => (release = resolve));
        return demo.restoreRecent(recent);
      },
    }));
    const [first, second] = recents(panel);
    await panel.removeRecent(first!);
    panel.undoRemoval();
    await vi.waitFor(() => expect(texts(panel)).toEqual([]));
    const removal = panel.removeRecent(second!);
    await new Promise((resolve) => setTimeout(resolve));
    release();
    await removal;
    expect(texts(panel)).toEqual([removedText(second!)]);
    expect(recents(panel).map((item) => item.id)).toContain(first!.id);
  });

  it('brings a row back with the edit that was not written yet at the press', async () => {
    let release = () => {};
    const { panel } = await demoPanel((demo) => ({
      updateRecent: async (...edit) => {
        await new Promise<void>((resolve) => (release = resolve));
        return demo.updateRecent(...edit);
      },
    }));
    const row = recents(panel)[0]!;
    const { agent, env, options, ports, profile } = row;
    const edited = { ...options, extraArgs: '--verbose' };
    const edit = panel.updateRecent(
      ...([row, agent, env, edited, ports ?? [], profile] as const),
      ...([false, false] as const),
    );
    const removal = panel.removeRecent(row);
    await new Promise((resolve) => setTimeout(resolve));
    release();
    await Promise.all([edit, removal]);
    expect(recents(panel).map((item) => item.id)).not.toContain(row.id);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() =>
      expect(recents(panel)[0]).toMatchObject({ id: row.id, options: edited }),
    );
  });

  it('is gone once the project moved: the row would name its old place', async () => {
    const { panel } = await demoPanel();
    const [row, other] = recents(panel);
    await panel.removeRecent(row!);
    await panel.removeRecent(other!);
    await panel.devDrives.refresh();
    const target = { folder: row!.folder, drive: 'V' };
    await panel.devDrives.move(target, row!.folder);
    expect(texts(panel)).not.toContain(removedText(row!));
    expect(texts(panel)).toContain(removedText(other!));
  });

  it('tells rows of one folder name apart in the tooltip', async () => {
    const { panel } = await demoPanel();
    const [row] = recents(panel);
    await panel.removeRecent(row!);
    const [notice] = panel.notices.items;
    expect(notice!.text).toBe(removedText(row!));
    expect(notice!.title).toBe(`${row!.folder} · Claude Code · Lokal`);
  });

  it('is offered again beside the error when it failed; a later success clears both', async () => {
    const { panel } = await demoPanel((demo) => ({
      restoreRecent: vi
        .fn(demo.restoreRecent)
        .mockRejectedValueOnce(UNWRITABLE),
    }));
    const before = recents(panel);
    await panel.removeRecent(before[1]!);
    expect(panel.undoRemoval()).toBe(true);
    await vi.waitFor(() =>
      expect(texts(panel)).toEqual([UNWRITABLE, removedText(before[1]!)]),
    );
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
    await vi.waitFor(() => expect(texts(panel)).toContain(TAKEN));
    expect(panel.undoRemoval()).toBe(false);
  });
});
