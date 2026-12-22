import { describe, expect, it, vi } from 'vitest';
import type { Bridge } from './bridgeTypes';
import { createDemoBridge } from './demo';
import { Panel, UNDO_TIMEOUT, undoNotice } from './panel.svelte';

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
