import { agentLabel } from './agents';
import type { Bridge, RecentEdit } from './bridgeTypes';
import { envInfo } from './envInfo';
import { folderName, isBelow } from './folderPath';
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
  /** Changes run one after the other: each reads what the one before left. */
  #queue: Promise<unknown> = Promise.resolve();
  /** The rows of each „Rückgängig“ on offer, by its notice's key. */
  #offered = new Map<string, RecentSession[]>();

  constructor(deps: RecentDeps) {
    this.#deps = deps;
  }

  get #list() {
    return this.#deps.current()?.recents ?? [];
  }

  /** Runs `change` after every change of the list asked for before it. */
  #next<T>(change: () => Promise<T>): Promise<T> {
    const turn = this.#queue.then(change);
    this.#queue = turn.catch(() => {});
    return turn;
  }

  /**
   * As `#next`, for a change of `row`: false, and nothing changed, when an
   * undo that ran before it brought another row back under that id. `change`
   * gets the row as listed by then: an edit asked for before may have changed it.
   */
  #change(
    row: RecentSession,
    change: (listed: RecentSession) => Promise<void>,
  ): Promise<boolean> {
    const find = () => this.#list.find((item) => item.id === row.id);
    const asked = find();
    return this.#next(async () => {
      const now = find();
      if (asked && !(now && sameStart(now, asked))) return false;
      await change(now ?? row);
      return true;
    });
  }

  /** Removes the row and offers „Rückgängig“ for 8 s. */
  async remove(recent: RecentSession) {
    const { accept, bridge, notices } = this.#deps;
    try {
      await this.#change(recent, async (listed) => {
        accept(await bridge.removeRecent(listed.id));
        this.#offer({
          id: listed.id,
          text: 'removed',
          rows: [listed],
          run: () => this.#restore(listed),
        });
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
    const changed = await this.#change(recent, async (listed) => {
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
          rows: [listed, dropped],
          run: () => this.#undoSwitch(listed, dropped),
        });
    });
    if (!changed) throw new Error(t().dashboard.notices.gone);
  }

  /** The project in `folder` moved: a row brought back would name its old place. */
  forget(folder: string) {
    for (const [key, rows] of this.#offered)
      if (rows.some((row) => isBelow(row.folder, folder))) {
        this.#deps.notices.clear(key);
        this.#offered.delete(key);
      }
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
    // The row that went: the dropped one of a switch.
    const { folder, agent, env } = undo.rows.at(-1)!;
    const snapshot = this.#deps.current();
    this.#offered.set(removedKey(id), undo.rows);
    notices.removed(
      id,
      () => t().dashboard.notices[undo.text](folderName(folder)),
      () => void this.#undo({ ...undo, id }, tries - 1),
      () =>
        [
          folder,
          snapshot ? agentLabel(snapshot, agent) : agent,
          envInfo(env).label,
        ].join(' · '),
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
    // Without a start it queues at once: a change asked for next stays behind.
    let start;
    while ((start = this.#startOf(undo.rows))) await start.settled;
    await this.#next(async () => {
      const before = this.#list;
      try {
        await undo.run();
      } catch (cause) {
        notices.say(failedKey(undo.id), errorMessage(cause), 'danger');
        if (tries > 0 && !this.#taken(undo.rows)) this.#offer(undo, tries);
      }
      this.#namePushedOut(before, undo.rows);
    });
  }

  /**
   * A running start that may be one of `rows`: it would write its options over
   * the row the undo brings back. Agent and environment decide, as the
   * request's folder may be typed differently or not be known yet.
   */
  #startOf(rows: RecentSession[]) {
    const start = this.#deps.starting();
    const may = rows.some(
      ({ agent, env }) =>
        agent === start?.request.agent && env === start.request.env,
    );
    return may ? start : null;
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
