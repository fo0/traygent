import { tick } from 'svelte';
import type { Bridge } from './bridgeTypes';
import type { MoveLeftover } from './devDriveTypes';
import { focusLost, hasDom } from './focus';
import { folderName } from './folderPath';
import { errorMessage } from './format';
import { t } from './i18n';
import { focusAfterNotice } from './noticeFocus';
import { type Notices, PANEL_NOTICE } from './notices.svelte';

/** Its notices, and the warning of a move that has just left something. */
export const LEFT_NOTICE = 'move-left:';

/** What the notice's tooltip says: the folders, and what is certain of them. */
function details({ state, folder, from, to = '' }: MoveLeftover) {
  const text = t().devDrive.left;
  if (state === 'rest') return text.moved(folder, to);
  if (state === 'taken') return text.taken(folder, from);
  return text[state](folder);
}

/**
 * The folders killed moves left behind (ADR-0025), each as a warning with its
 * one step: a project under its temporary name gets its own back, anything
 * else is only shown. Nothing happens before the user presses it.
 */
export class MoveLeftovers {
  #bridge: Bridge;
  #notices: Notices;
  /** A step runs: another press waits for its end. */
  #busy = false;

  constructor(bridge: Bridge, notices: Notices) {
    this.#bridge = bridge;
    this.#notices = notices;
  }

  /** Looks again; nobody asked for it, so a failure stays silent. */
  async refresh() {
    try {
      const found = [...(await this.#bridge.moveLeftovers())];
      for (const { key } of this.#notices.items)
        if (key.startsWith(LEFT_NOTICE)) this.#notices.clear(key);
      for (const left of found) this.#tell(left);
    } catch {
      // What was told before stays; the next look tries again.
    }
  }

  #tell(left: MoveLeftover) {
    const { state, folder, from } = left;
    const name = folderName(from);
    this.#notices.show({
      key: LEFT_NOTICE + folder,
      get text() {
        const text = t().devDrive.left;
        return state === 'rest' ? text.rest(name) : text.interrupted(name);
      },
      get title() {
        return details(left);
      },
      tone: 'warning',
      action: {
        get label() {
          const text = t().devDrive.left;
          return state === 'original' ? text.restore : text.show;
        },
        run: () => void this.#run(left),
      },
    });
  }

  async #run({ state, folder, from }: MoveLeftover) {
    if (this.#busy) return;
    this.#busy = true;
    try {
      if (state === 'original') {
        await this.#bridge.restoreLeftover(folder);
        const name = folderName(from);
        this.#notices.say(PANEL_NOTICE, () => t().devDrive.left.restored(name));
      } else await this.#bridge.showLeftover(folder);
    } catch (cause) {
      this.#notices.say(PANEL_NOTICE, errorMessage(cause), 'danger');
    }
    await this.refresh();
    this.#busy = false;
    // The pressed button went with its notice.
    await tick();
    if (hasDom() && focusLost()) focusAfterNotice(null);
  }
}
