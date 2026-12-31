import { describe, expect, it, vi } from 'vitest';
import type { Bridge } from './bridgeTypes';
import { createDemoBridge } from './demo';
import { DevDriveActions } from './devDriveActions.svelte';
import type { MoveLeftover } from './devDriveTypes';
import { Notices, PANEL_NOTICE } from './notices.svelte';

const FROM = 'C:\\work\\shop';

/** The leftovers of the actions over the demo bridge, and what they show. */
function setup(overrides: Partial<Bridge>) {
  const bridge = { ...createDemoBridge(0, 0), ...overrides };
  const notices = new Notices();
  const actions = new DevDriveActions({
    bridge,
    notices,
    accept: () => true,
    onMoved: () => {},
  });
  const texts = () => notices.items.map(({ text, tone }) => [text, tone]);
  return { actions, notices, texts };
}

describe('what a killed move left behind', () => {
  const OLD = `${FROM}.traygent-move-abc123`;
  const COPY = 'V:\\Traygent\\shop.traygent-move-abc123';
  const left = (state: MoveLeftover['state'], folder = OLD): MoveLeftover => ({
    state,
    from: FROM,
    to: 'V:\\Traygent\\shop',
    folder,
  });
  /** The shell's answers, one per look; the last one stays. */
  const answers = (...lists: MoveLeftover[][]) =>
    vi.fn(async () => (lists.length > 1 ? lists.shift()! : lists[0]!));
  const offers = (notices: Notices) =>
    notices.items.map(({ text, title, tone, action }) => ({
      text,
      title,
      tone,
      action: action?.label,
    }));

  it('offers the project its name back, and does it only when pressed', async () => {
    const restoreLeftover = vi.fn(async () => {});
    const { actions, notices } = setup({
      moveLeftovers: answers(
        [left('original')],
        [{ ...left('copy'), folder: COPY }],
      ),
      restoreLeftover,
    });
    await actions.leftovers.refresh();
    expect(offers(notices)).toEqual([
      {
        text: 'Verschieben von „shop“ unterbrochen',
        title: `Das Projekt liegt vollständig unter „${OLD}“.`,
        tone: 'warning',
        action: 'Zurückbenennen',
      },
    ]);
    expect(restoreLeftover).not.toHaveBeenCalled();
    const { action } = notices.items[0]!;
    action!.run();
    // A second press while the first one runs.
    action!.run();
    await vi.waitFor(() => expect(notices.items).toHaveLength(2));
    expect(restoreLeftover.mock.calls).toEqual([[OLD]]);
    expect(notices.get(PANEL_NOTICE)?.text).toBe(
      '„shop“ hat seinen Namen zurück',
    );
    // The copy is next: told, never offered as the project.
    expect(offers(notices)[1]).toEqual({
      text: 'Verschieben von „shop“ unterbrochen',
      title: `Unter „${COPY}“ liegt eine unfertige Kopie.`,
      tone: 'warning',
      action: 'Ordner zeigen',
    });
  });

  it('only shows whatever is not certainly the project', async () => {
    const states = ['taken', 'rest', 'copy', 'maybe', 'unknown'] as const;
    for (const state of states) {
      const showLeftover = vi.fn(async () => {});
      const restoreLeftover = vi.fn(async () => {});
      const { actions, notices } = setup({
        moveLeftovers: answers([left(state)], []),
        showLeftover,
        restoreLeftover,
      });
      await actions.leftovers.refresh();
      const [notice] = notices.items;
      expect(notice!.title, state).toContain(`„${OLD}“`);
      expect(notice!.action!.label, state).toBe('Ordner zeigen');
      notice!.action!.run();
      await vi.waitFor(() => expect(notices.items, state).toEqual([]));
      expect(showLeftover.mock.calls, state).toEqual([[OLD]]);
      expect(restoreLeftover, state).not.toHaveBeenCalled();
    }
  });

  it('says why nothing was renamed and offers it again', async () => {
    const { actions, notices, texts } = setup({
      moveLeftovers: answers([left('original')]),
      restoreLeftover: async () => {
        throw 'The folder is in use.';
      },
    });
    await actions.leftovers.refresh();
    notices.items[0]!.action!.run();
    await vi.waitFor(() => expect(notices.items).toHaveLength(2));
    expect(texts()).toContainEqual(['The folder is in use.', 'danger']);
    expect(offers(notices).map((offer) => offer.action)).toContain(
      'Zurückbenennen',
    );
  });

  it('is looked for after a move that failed, not after one that went well', async () => {
    const moveLeftovers = answers([left('original')]);
    const { actions, notices } = setup({
      moveLeftovers,
      moveProject: async () => {
        throw 'The folder could not get its name back.';
      },
    });
    const target = { folder: FROM, drive: 'V' };
    await expect(actions.move(target, FROM)).rejects.toBeTruthy();
    await vi.waitFor(() => expect(notices.items).toHaveLength(1));
    const well = setup({ moveLeftovers: answers([left('rest')]) });
    await well.actions.move({ folder: FROM, drive: 'V' }, FROM);
    expect(well.texts()).toEqual([['Verschoben: „shop“', 'subtle']]);
  });

  it('takes the place of the warning a move ended with', async () => {
    const bridge = createDemoBridge(0, 0);
    const { actions, notices, texts } = setup({
      moveLeftovers: answers([left('rest')]),
      moveProject: async (...args) => ({
        ...(await bridge.moveProject(...args))!,
        warning: 'The old folder could not be deleted.',
      }),
    });
    await actions.move({ folder: FROM, drive: 'V' }, FROM);
    expect(texts()).toContainEqual([
      'The old folder could not be deleted.',
      'warning',
    ]);
    await actions.leftovers.refresh();
    expect(
      notices.items
        .filter(({ tone }) => tone === 'warning')
        .map(({ text }) => text),
    ).toEqual(['Alter Ordner von „shop“ ist noch da']);
  });

  it('stays told when a later look fails', async () => {
    let fails = false;
    const { actions, notices } = setup({
      moveLeftovers: async () => {
        if (fails) throw 'no';
        return [left('unknown')];
      },
    });
    await actions.leftovers.refresh();
    fails = true;
    await actions.leftovers.refresh();
    expect(notices.items).toHaveLength(1);
  });
});
