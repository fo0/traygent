import type { NoticeTone } from './StatusBanners.svelte';
import { agentLabel } from './agents';
import { t } from './i18n';
import type { AgentId, LaunchOutcome } from './types';

/** Key of the one general panel notice (refresh, settings). */
export const PANEL_NOTICE = 'panel';
/** Key of the start notice: one per panel, a newer start replaces it. */
export const LAUNCH_NOTICE = 'launch';
/** Subtle success notices close on their own after this many milliseconds. */
export const SUCCESS_TIMEOUT = 3000;
/** An undo offer stays this long (`agent_docs/ux_rules.md` rule 7). */
export const UNDO_TIMEOUT = 8000;
/** Notices without an action shown at once; see `show`. */
const LIMIT = 4;
const REMOVED_PREFIX = 'recent:';
export const removedKey = (id: string) => `${REMOVED_PREFIX}${id}`;
/** The newest removal or replacement notice: its „Rückgängig“ is the one Ctrl+Z runs. */
export const undoNotice = (items: readonly Notice[]) =>
  [...items].reverse().find((item) => item.key.startsWith(REMOVED_PREFIX));
/** After an install the CLI is detected on demand: the install runs on. */
export const installNote = (demo: boolean) =>
  demo
    ? t().dashboard.notices.installDemo
    : t().dashboard.notices.installStarted;

/**
 * A notice's text: a function for a text the panel builds — rendered each
 * time it is shown, so it follows a language switch — or a string, kept as
 * it came (a message Rust rendered, BACKLOG #130).
 */
export type NoticeText = string | (() => string);
const render = (text: NoticeText) =>
  typeof text === 'function' ? text() : text;

export interface Notice {
  id: number;
  /**
   * One notice per key: `PANEL_NOTICE` for general messages, an own key per
   * operation, so concurrent results never overwrite each other.
   */
  key: string;
  text: string;
  /** The tooltip of an offer's text, when it says more than the text. */
  title?: string;
  tone: NoticeTone;
  /** One follow-up action, e.g. „Rückgängig“. */
  action?: { label: string; run: () => void };
  /**
   * Closes after this many milliseconds; subtle notices default to
   * `SUCCESS_TIMEOUT`. Only a notice with an action waits while hovered or
   * focused. Warnings and errors stay until they are closed.
   */
  timeout?: number | undefined;
}

/** Banner notices of the panel, oldest first; successes are bounded. */
export class Notices {
  items = $state.raw<Notice[]>([]);
  #next = 0;

  /**
   * Replaces the notice with the same key. Getters stay getters (`text`,
   * `action.label`): a panel text built in one is rendered when shown.
   */
  show(notice: Omit<Notice, 'id'>) {
    const entry = Object.defineProperties(
      { id: ++this.#next } as Notice,
      Object.getOwnPropertyDescriptors(notice),
    );
    entry.timeout =
      notice.tone === 'subtle'
        ? (notice.timeout ?? SUCCESS_TIMEOUT)
        : undefined;
    const items = [
      ...this.items.filter((item) => item.key !== notice.key),
      entry,
    ];
    // Over the limit, the oldest earlier success goes first; warnings and
    // errors stay until they are closed. An undo offer neither counts nor
    // goes: evicting it would make its removal final.
    while (items.filter((item) => !item.action).length > LIMIT) {
      const oldest = items.findIndex(
        (item) => item.tone === 'subtle' && !item.action && item !== entry,
      );
      if (oldest < 0) break;
      items.splice(oldest, 1);
    }
    this.items = items;
    return entry.id;
  }
  /** A notice of one text; see `NoticeText`. */
  say(key: string, text: NoticeText, tone: NoticeTone = 'subtle') {
    return this.show({
      key,
      get text() {
        return render(text);
      },
      tone,
    });
  }
  /**
   * „Entfernt“ or „Ersetzt“ with its „Rückgängig“ for `UNDO_TIMEOUT`; `title`
   * tells rows of one name apart.
   */
  removed(
    id: string,
    text: () => string,
    undo: () => void,
    title: () => string = text,
  ) {
    return this.show({
      key: removedKey(id),
      get text() {
        return text();
      },
      get title() {
        return title();
      },
      tone: 'subtle',
      timeout: UNDO_TIMEOUT,
      action: {
        get label() {
          return t().dashboard.notices.undo;
        },
        run: undo,
      },
    });
  }
  dismiss(id: number) {
    this.items = this.items.filter((item) => item.id !== id);
  }
  clear(key: string) {
    if (this.items.some((item) => item.key === key))
      this.items = this.items.filter((item) => item.key !== key);
  }
  get(key: string) {
    return this.items.find((item) => item.key === key);
  }
}

/**
 * What a start that opened its terminal says. A warning (e.g. a profile sync
 * that failed) joins it and stays: the session did start.
 */
export function startedNotice(
  outcome: LaunchOutcome,
  agent: AgentId,
): Omit<Notice, 'id'> {
  const label = agentLabel(outcome.snapshot, agent);
  const { demo } = outcome.snapshot;
  // The warning came rendered from Rust; the panel's own words follow a switch.
  const { warning } = outcome;
  return {
    key: LAUNCH_NOTICE,
    get text() {
      const notices = t().dashboard.notices;
      const text = demo ? notices.startedDemo(label) : notices.started(label);
      return warning ? `${text} ${warning}` : text;
    },
    tone: warning ? 'warning' : 'subtle',
  };
}
