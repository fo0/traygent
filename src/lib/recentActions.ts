import type { Bridge } from './bridgeTypes';
import { errorMessage } from './format';
import {
  type Notices,
  PANEL_NOTICE,
  removedKey,
  undoNotice,
} from './notices.svelte';
import { sameStart } from './recents';
import type { RecentSession, Snapshot } from './types';

/** How often one undo may be tried: a row refused for good is not offered forever. */
const UNDO_TRIES = 3;
/** Key of a failed undo's error: the next try replaces or clears it. */
const failedKey = (id: string) => `undo:${id}`;

export interface RecentDeps {
  bridge: Bridge;
  notices: Notices;
  /** Shows a snapshot unless an older one; see `Panel.accept`. */
  accept: (snapshot: Snapshot) => boolean;
  /** The snapshot the panel shows. */
  current: () => Snapshot | null;
}

/** Removing a „Workspaces“ row and taking that back. */
export class RecentActions {
  #deps: RecentDeps;

  constructor(deps: RecentDeps) {
    this.#deps = deps;
  }

  /** Removes the row and offers „Rückgängig“ for 8 s. */
  async remove(recent: RecentSession) {
    const { accept, bridge, notices } = this.#deps;
    try {
      accept(await bridge.removeRecent(recent.id));
      this.#offer(recent, UNDO_TRIES);
    } catch (cause) {
      notices.say(PANEL_NOTICE, errorMessage(cause), 'danger');
    }
  }

  /** Runs the newest „Rückgängig“ still on screen; whether there was one. */
  undoNewest() {
    const notice = undoNotice(this.#deps.notices.items);
    notice?.action?.run();
    return !!notice?.action;
  }

  #offer(recent: RecentSession, tries: number) {
    this.#deps.notices.removed(
      recent.id,
      () => void this.#undo(recent, tries - 1),
    );
  }

  /**
   * A failed undo is offered again beside its error, for another 8 s and at
   * most `UNDO_TRIES` times — never once another start holds the row's place.
   */
  async #undo(recent: RecentSession, tries: number) {
    const { accept, bridge, notices } = this.#deps;
    notices.clear(removedKey(recent.id));
    notices.clear(failedKey(recent.id));
    try {
      accept(await bridge.restoreRecent(recent));
    } catch (cause) {
      notices.say(failedKey(recent.id), errorMessage(cause), 'danger');
      if (tries > 0 && !this.#taken(recent)) this.#offer(recent, tries);
    }
  }

  #taken(recent: RecentSession) {
    const holder = this.#deps
      .current()
      ?.recents.find((item) => item.id === recent.id);
    return !!holder && !sameStart(holder, recent);
  }
}
