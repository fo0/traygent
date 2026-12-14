import { MINUTE } from './clock';

const HOUR = 60 * MINUTE;

/** A check that answered is repeated after this long. */
export const CHECK_INTERVAL = 4 * HOUR;
/**
 * A panel that is shown checks again once the last answer is older than
 * this, so the banner is current when someone looks.
 */
export const SHOWN_CHECK_AFTER = HOUR;
/**
 * The first retry after a failed check (offline right after sign-in, a rate
 * limit); every further failure doubles it, up to `CHECK_INTERVAL`.
 */
export const RETRY_AFTER = 5 * MINUTE;
/** Without a startup check by then (no first snapshot) the schedule runs it. */
export const STARTUP_GRACE = MINUTE;
/**
 * How often the schedule reads the wall clock. Due times are wall-clock
 * times, so a machine that slept or a throttled hidden webview delays a
 * check by one tick at most, never by a whole interval.
 */
export const TICK = MINUTE;

/** What the schedule knows about past checks; times in epoch ms. */
export type CheckHistory = {
  /** When the updater was created, i.e. the panel started. */
  startedAt: number;
  /** When the last check started, whatever it answered. */
  attemptedAt: number | null;
  /** When the last check answered. */
  succeededAt: number | null;
  /** Failed checks in a row since the last answer. */
  failures: number;
};

/** When the next background check is due (epoch ms). */
export function nextCheckAt(history: CheckHistory): number {
  const { attemptedAt, failures } = history;
  if (attemptedAt === null) return history.startedAt + STARTUP_GRACE;
  if (failures === 0) return attemptedAt + CHECK_INTERVAL;
  const retry = RETRY_AFTER * 2 ** Math.min(failures - 1, 16);
  return attemptedAt + Math.min(retry, CHECK_INTERVAL);
}

/** Whether a background check is due; a clock set back counts as due. */
export function checkDue(history: CheckHistory, now: number): boolean {
  const { attemptedAt } = history;
  if (attemptedAt !== null && now < attemptedAt) return true;
  return now >= nextCheckAt(history);
}

/**
 * Whether a panel that was just shown should check: a background check is
 * due, or the last check answered more than `SHOWN_CHECK_AFTER` ago. After
 * a failure only the retry delay counts, so opening the panel again and
 * again while offline or rate-limited sends nothing extra.
 */
export function checkDueOnShow(history: CheckHistory, now: number): boolean {
  if (checkDue(history, now)) return true;
  const { succeededAt, failures } = history;
  if (failures > 0 || succeededAt === null) return false;
  return now - succeededAt >= SHOWN_CHECK_AFTER;
}

/**
 * Whether the network coming back should retry a failed check at once: only
 * a tick after the last try, so a flapping connection sends no burst.
 */
export function retryDueOnline(history: CheckHistory, now: number): boolean {
  const { attemptedAt, failures } = history;
  if (failures === 0) return false;
  return attemptedAt === null || now < attemptedAt || now - attemptedAt >= TICK;
}

/** The scheduled entry points of the updater. */
export type ScheduledChecks = {
  /** The tick: checks when a background check is due. */
  checkIfDue: () => void;
  /** The panel was shown: checks when `checkDueOnShow` says so. */
  checkIfStale: () => void;
  /** The network is back: retries a failed check when `retryDueOnline` says so. */
  retryIfFailed: () => void;
  /**
   * The tick, and the panel was hidden: offers a background find to the
   * automatic install (ADR-0020), which installs only when the app is idle.
   */
  autoInstallIfIdle: () => void;
};

/** Where the schedule hears that the panel was shown or went online. */
export type PageEvents = {
  document: Pick<Document, 'visibilityState'> & EventTarget;
  window: EventTarget;
};

/**
 * Keeps the update state fresh while the panel lives: a wall-clock tick for
 * the background checks and a deferred automatic install, a check when the
 * panel is shown or focused, the automatic install when it is hidden, and a
 * retry when the network comes back. Returns the cleanup.
 */
export function scheduleUpdateChecks(
  checks: ScheduledChecks,
  page: PageEvents = { document, window },
): () => void {
  const timer = setInterval(() => {
    checks.checkIfDue();
    checks.autoInstallIfIdle();
  }, TICK);
  const shown = () => {
    if (page.document.visibilityState === 'visible') checks.checkIfStale();
    else checks.autoInstallIfIdle();
  };
  page.document.addEventListener('visibilitychange', shown);
  page.window.addEventListener('focus', checks.checkIfStale);
  page.window.addEventListener('online', checks.retryIfFailed);
  return () => {
    clearInterval(timer);
    page.document.removeEventListener('visibilitychange', shown);
    page.window.removeEventListener('focus', checks.checkIfStale);
    page.window.removeEventListener('online', checks.retryIfFailed);
  };
}
