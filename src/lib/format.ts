import { t } from './i18n';

/** The message of a rejection that carries none, in the shown language. */
export const fallbackError = () => t().dashboard.time.fallbackError;

/** User-facing text for a rejection: an Error's message, an IPC error string, or a fallback. */
export function errorMessage(cause: unknown, fallback = fallbackError()) {
  return cause instanceof Error
    ? cause.message
    : typeof cause === 'string'
      ? cause
      : fallback;
}

/**
 * User-facing text for a rejected native command. Tauri rejects with the Rust
 * error string (in the app language, written for the user); an `Error` can only come from
 * JavaScript internals and would surface English internals, so it and any
 * other value get the fallback. The demo bridge throws its own `Error`s and
 * keeps `errorMessage`.
 */
export function ipcErrorMessage(cause: unknown, fallback = fallbackError()) {
  return typeof cause === 'string' && cause.trim() ? cause : fallback;
}

/** A count with its noun form, e.g. `1 Agent` or `3 Agenten`. */
export function plural(count: number, one: string, many: string) {
  return `${count} ${count === 1 ? one : many}`;
}

/** Local wall-clock time as `HH:MM` in the shown language; defaults to now. */
export function clockTime(value: string | number | Date = new Date()) {
  return new Date(value).toLocaleTimeString(t().dashboard.locale, {
    hour: '2-digit',
    minute: '2-digit',
  });
}

/**
 * A coming moment as „um 09:42“, or „am 28.11. um 09:42“ when it falls on
 * another calendar day than `now` (English: “at 09:42”, “on 28/11 at
 * 09:42”), so a wait of a day or more never reads like a time later today.
 */
export function atTime(
  value: string | number | Date,
  now: number = Date.now(),
) {
  const text = t().dashboard;
  const time = new Date(value);
  const sameDay = time.toDateString() === new Date(now).toDateString();
  const day = time.toLocaleDateString(text.locale, {
    day: '2-digit',
    month: '2-digit',
  });
  return sameDay
    ? text.time.at(clockTime(time))
    : text.time.onAt(day, clockTime(time));
}

/** Local date and time as `01.11.2026, 09:42` (German) or `01/11/2026, 09:42`. */
export function dateTime(value: string | number | Date) {
  return new Date(value).toLocaleString(t().dashboard.locale, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const dayStart = (time: number) => new Date(time).setHours(0, 0, 0, 0);

/**
 * Relative time, here in its German wording (English: “just now”, “3 min
 * ago”, “2 h ago”, “yesterday”, “2 days ago”): „gerade eben“, „vor 3 Min.“, „vor 2 Std.“ (under a
 * day, or earlier the same calendar day: a 25-hour DST day reaches „vor 24
 * Std.“), „gestern“ (the previous calendar day), „vor 2 Tagen“ up to „vor 6
 * Tagen“ (calendar days), then the date. A time ahead of `now` (clock skew,
 * a stale tick) reads „gerade eben“.
 */
export function relativeTime(
  value: string | number | Date,
  now: number = Date.now(),
) {
  const time = new Date(value).getTime();
  if (Number.isNaN(time)) return '';
  const { locale, time: text } = t().dashboard;
  const elapsed = now - time;
  if (elapsed < MINUTE) return text.justNow;
  if (elapsed < HOUR) return text.minutesAgo(Math.floor(elapsed / MINUTE));
  if (elapsed < DAY || dayStart(time) === dayStart(now))
    return text.hoursAgo(Math.floor(elapsed / HOUR));
  // Calendar days between both midnights; rounding absorbs a DST hour.
  const days = Math.round((dayStart(now) - dayStart(time)) / DAY);
  if (days <= 1) return text.yesterday;
  if (days <= 6) return text.daysAgo(days);
  return new Date(time).toLocaleDateString(locale, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
  });
}
