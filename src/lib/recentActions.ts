import type { Bridge, RecentEdit } from './bridgeTypes';
import { folderName } from './folderPath';
import { errorMessage } from './format';
import { t } from './i18n';
import {
  type Notices,
  PANEL_NOTICE,
  removedKey,
  undoNotice,
} from './notices.svelte';
import { RECENT_LIMIT, recentId, sameStart } from './recents';
import type { LaunchRequest, RecentSession, Snapshot } from './types';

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
  /** The start that runs, if any. */
  starting: () => RunningStart | null;
}

/** A start on its way: it records its row when it settles. */
export interface RunningStart {
  request: LaunchRequest;
  settled: Promise<void>;
}

/** What one „Rückgängig“ brings back. */
interface Undo {
  /** The row whose place is empty or was taken over. */
  id: string;
  text: 'removed' | 'replaced';
  /** The rows as they were. */
  rows: RecentSession[];
  run: () => Promise<void>;
}

/** Removing and editing „Workspaces“ rows, and taking that back. */
export class RecentActions {
  #deps: RecentDeps;
  /** Undos run one after the other: each reads what the one before left. */
  #queue: Promise<unknown> = Promise.resolve();

  constructor(deps: RecentDeps) {
    this.#deps = deps;
  }

  get #list() {
    return this.#deps.current()?.recents ?? [];
  }

  /** Removes the row and offers „Rückgängig“ for 8 s. */
  async remove(recent: RecentSession) {
    const { accept, bridge, notices } = this.#deps;
    try {
      accept(await bridge.removeRecent(recent.id));
      this.#offer({
        id: recent.id,
        text: 'removed',
        rows: [recent],
        run: () => this.#restore(recent),
      });
    } catch (cause) {
      notices.say(PANEL_NOTICE, errorMessage(cause), 'danger');
    }
  }

  /**
   * „Bearbeiten …“ and the row's switches. A new agent or environment that
   * another row of the folder already has replaces that row, which then gets
   * „Rückgängig“ like a removed one (#202). Rejects like the bridge.
   */
  async update(recent: RecentSession, ...edit: RecentEdit) {
    const { accept, bridge } = this.#deps;
    const [agent, env] = edit;
    const target = recentId(recent.folder, agent, env);
    const dropped = this.#list.find(
      (item) =>
        item.id !== recent.id &&
        recentId(item.folder, item.agent, item.env) === target,
    );
    accept(await bridge.updateRecent(recent.id, ...edit));
    if (dropped)
      this.#offer({
        id: dropped.id,
        text: 'replaced',
        rows: [recent, dropped],
        run: () => this.#undoSwitch(recent, dropped),
      });
  }

  /** Runs the newest „Rückgängig“ still on screen; whether there was one. */
  undoNewest() {
    const notice = undoNotice(this.#deps.notices.items);
    notice?.action?.run();
    return !!notice?.action;
  }

  /** Several rows may have lost the same place: each keeps its own offer. */
  #offer(undo: Undo, tries = UNDO_TRIES) {
    const { notices } = this.#deps;
    let id = undo.id;
    while (notices.get(removedKey(id))) id += '+';
    const name = folderName(undo.rows[0]!.folder);
    notices.removed(
      id,
      () => t().dashboard.notices[undo.text](name),
      () => void this.#undo({ ...undo, id }, tries - 1),
    );
  }

  /**
   * A failed undo is offered again beside its error, for another 8 s and at
   * most `UNDO_TRIES` times — never once another start holds a row's place.
   */
  async #undo(undo: Undo, tries: number) {
    const { notices } = this.#deps;
    notices.clear(removedKey(undo.id));
    notices.clear(failedKey(undo.id));
    await this.#started(undo.rows);
    const turn = this.#queue.then(async () => {
      const before = this.#list;
      try {
        await undo.run();
      } catch (cause) {
        notices.say(failedKey(undo.id), errorMessage(cause), 'danger');
        if (tries > 0 && !this.#taken(undo.rows)) this.#offer(undo, tries);
      }
      this.#namePushedOut(before, undo.rows);
    });
    this.#queue = turn;
    await turn;
  }

  /**
   * Waits for a running start that may be one of `rows`: it would write its
   * options over the row the undo brings back. Agent and environment decide,
   * as the request's folder may be typed differently or not be known yet.
   */
  async #started(rows: RecentSession[]) {
    let start = this.#deps.starting();
    while (
      start &&
      rows.some(
        ({ agent, env }) =>
          agent === start?.request.agent && env === start.request.env,
      )
    ) {
      await start.settled;
      start = this.#deps.starting();
    }
  }

  /** The full list made room for `rows`: a warning names each row that went. */
  #namePushedOut(before: RecentSession[], rows: RecentSession[]) {
    const kept = new Set([...this.#list, ...rows].map((item) => item.id));
    for (const { id, folder } of before)
      if (!kept.has(id))
        this.#deps.notices.say(
          `full:${id}`,
          () =>
            t().dashboard.notices.pushedOut(folderName(folder), RECENT_LIMIT),
          'warning',
        );
  }

  async #restore(recent: RecentSession) {
    this.#deps.accept(await this.#deps.bridge.restoreRecent(recent));
  }

  /**
   * Both rows as they were: the old shape first, then the switched one goes
   * and the dropped row returns to its place. No step loses a row when the
   * next one fails, and a second run finishes what the first one left. Not
   * `update_recent` back: it refuses a row whose profile is gone and would
   * itself replace a row started on the old agent since. A row started since
   * the switch stays; the refused restore then says so — unless the switched
   * row is still there under another agent, where a later switch put it.
   */
  async #undoSwitch(recent: RecentSession, dropped: RecentSession) {
    const { accept, bridge } = this.#deps;
    const taken = this.#taken([recent]);
    if (!taken) await this.#restore(recent);
    const switched = this.#list.find((item) => item.id === dropped.id);
    if (switched && sameStart(switched, recent))
      accept(await bridge.removeRecent(switched.id));
    await this.#restore(dropped);
    const moved = this.#list.some(
      (item) => item.folder === recent.folder && sameStart(item, recent),
    );
    if (taken && !moved) await this.#restore(recent);
  }

  /** A start that is none of `rows` holds the place of one of them. */
  #taken(rows: RecentSession[]) {
    return this.#list.some(
      (item) =>
        rows.some((row) => row.id === item.id) &&
        !rows.some((row) => sameStart(row, item)),
    );
  }
}
