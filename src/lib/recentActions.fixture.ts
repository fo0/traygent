import type { Bridge } from './bridgeTypes';
import { createDemoBridge } from './demo';
import { folderName } from './folderPath';
import { Panel } from './panel.svelte';
import type { RecentSession } from './types';

/* Shared by recentActions.test.ts and recentSwitch.test.ts. */
export const UNWRITABLE = 'state.json konnte nicht geschrieben werden.';
/** What the notice of a removed or replaced row says. */
export const removedText = (row: RecentSession) =>
  `Entfernt: „${folderName(row.folder)}“`;
export const TAKEN = 'Dieser Workspace steht schon in „Workspaces“.';

/** The panel over the demo bridge, which keeps the native list rules. */
export async function demoPanel(
  over: (demo: Bridge) => Partial<Bridge> = () => ({}),
) {
  const demo = createDemoBridge(0);
  const panel = new Panel({
    bridge: { ...demo, ...over(demo) },
    native: true,
    observe: async () => () => {},
    askNetworkFolder: async () => false,
  });
  panel.accept(await demo.snapshot());
  return { demo, panel };
}
/** Fills the list to 20 with rows `C:\f…`, each older or newer than the ones before. */
export async function fill(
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
export const texts = (panel: Panel) =>
  panel.notices.items.map((item) => item.text);
export const recents = (panel: Panel) => panel.snapshot!.recents;
