import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest';
import { get } from 'svelte/store';
import { minuteClock } from './clock';
import {
  atTime,
  clockTime,
  compactTime,
  dateTime,
  errorMessage,
  fallbackError,
  ipcErrorMessage,
  plural,
  relativeTime,
} from './format';
import { setLang } from './i18n';

describe('errorMessage', () => {
  it('prefers an Error message, then an IPC string', () => {
    expect(errorMessage(new Error('Kaputt.'))).toBe('Kaputt.');
    expect(errorMessage('IPC-Fehler.')).toBe('IPC-Fehler.');
  });
  it('falls back for anything else', () => {
    expect(errorMessage({ code: 1 })).toBe(fallbackError());
    expect(errorMessage(undefined, 'Eigener Text.')).toBe('Eigener Text.');
  });
});

describe('ipcErrorMessage', () => {
  it('shows the native error string', () => {
    expect(ipcErrorMessage('Token wurde abgelehnt.')).toBe(
      'Token wurde abgelehnt.',
    );
  });
  it('never shows JavaScript internals, blank strings or other values', () => {
    expect(
      ipcErrorMessage(new TypeError('x is undefined'), 'Eigener Text.'),
    ).toBe('Eigener Text.');
    expect(ipcErrorMessage('  ', 'Eigener Text.')).toBe('Eigener Text.');
    expect(ipcErrorMessage({ code: 1 })).toBe(fallbackError());
    expect(ipcErrorMessage(undefined)).toBe(fallbackError());
  });
});

describe('plural', () => {
  // The singular only for exactly one, the plural for zero and several.
  it.each([
    [1, 'Agent', 'Agenten', '1 Agent'],
    [1, 'Ordner', 'Ordner', '1 Ordner'],
    [0, 'Agent', 'Agenten', '0 Agenten'],
    [2, 'Agent', 'Agenten', '2 Agenten'],
    [12, 'Session', 'Sessions', '12 Sessions'],
  ])('plural(%i, %s, %s) is „%s“', (count, one, many, expected) => {
    expect(plural(count, one, many)).toBe(expected);
  });
});

describe('clockTime', () => {
  it('formats local time as two-digit hours and minutes', () => {
    expect(clockTime(new Date(2026, 4, 1, 9, 5))).toBe('09:05');
    expect(clockTime(new Date(2026, 4, 1, 21, 40).toISOString())).toBe('21:40');
  });
  it('defaults to the current time', () => {
    expect(clockTime()).toMatch(/^\d{2}:\d{2}$/);
  });
});

describe('atTime', () => {
  const noon = new Date(2026, 5, 17, 12, 0).getTime();
  it('names only the time later the same day', () => {
    expect(atTime(new Date(2026, 5, 17, 23, 59), noon)).toBe('um 23:59');
  });
  it('adds the date for another day', () => {
    expect(atTime(new Date(2026, 5, 18, 0, 5), noon)).toBe(
      'am 18.06. um 00:05',
    );
    expect(atTime(new Date(2026, 6, 2, 9, 30).toISOString(), noon)).toBe(
      'am 02.07. um 09:30',
    );
  });
});

describe('relative times', () => {
  // Mid-June keeps every time zone clear of a daylight-saving switch.
  const noon = new Date(2026, 5, 17, 12, 0);
  const at = (day: number, hour: number, minute = 0) =>
    new Date(2026, 5, day, hour, minute).toISOString();
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(noon);
  });
  afterEach(() => vi.useRealTimers());

  it('counts minutes, then hours, as the clock advances', () => {
    const started = at(17, 12);
    expect(relativeTime(started)).toBe('gerade eben');
    vi.advanceTimersByTime(59_000);
    expect(relativeTime(started)).toBe('gerade eben');
    vi.advanceTimersByTime(1_000);
    expect(relativeTime(started)).toBe('vor 1 Min.');
    vi.advanceTimersByTime(58 * 60_000);
    expect(relativeTime(started)).toBe('vor 59 Min.');
    vi.advanceTimersByTime(60_000);
    expect(relativeTime(started)).toBe('vor 1 Std.');
    vi.advanceTimersByTime(22 * 3_600_000 + 59 * 60_000);
    expect(relativeTime(started)).toBe('vor 23 Std.');
    vi.advanceTimersByTime(60_000);
    expect(relativeTime(started)).toBe('gestern');
  });
  it('says „gestern“ for the previous calendar day, then days, then the date', () => {
    expect(relativeTime(at(16, 13))).toBe('vor 23 Std.');
    expect(relativeTime(at(16, 11))).toBe('gestern');
    expect(relativeTime(at(16, 0, 5))).toBe('gestern');
    expect(relativeTime(at(15, 23, 59))).toBe('vor 2 Tagen');
    expect(relativeTime(at(14, 12))).toBe('vor 3 Tagen');
    expect(relativeTime(at(11, 0, 1))).toBe('vor 6 Tagen');
    expect(relativeTime(at(10, 23, 59))).toBe('10.06.2026');
    vi.setSystemTime(new Date(2026, 5, 17, 0, 30));
    expect(relativeTime(at(16, 0, 10))).toBe('gestern');
    expect(relativeTime(at(15, 23))).toBe('vor 2 Tagen');
    expect(relativeTime(at(11, 0))).toBe('vor 6 Tagen');
    expect(relativeTime(at(10, 23, 59))).toBe('10.06.2026');
    // Calendar days, not 24-hour spans: late yesterday and early today.
    vi.setSystemTime(new Date(2026, 5, 17, 23, 59));
    expect(relativeTime(at(15, 0, 1))).toBe('vor 2 Tagen');
    expect(relativeTime(at(10, 23, 59))).toBe('10.06.2026');
  });
  it('reads future times as „gerade eben“ and invalid ones as empty', () => {
    expect(relativeTime(at(17, 12, 5))).toBe('gerade eben');
    expect(relativeTime('kein Datum')).toBe('');
  });
  it('formats the absolute local date and time', () => {
    expect(dateTime(new Date(2026, 5, 17, 9, 5))).toBe('17.06.2026, 09:05');
  });

  it('ticks one shared minute clock that stops with its last subscriber', () => {
    const seen: number[] = [];
    const first = minuteClock.subscribe((value) => seen.push(value));
    const second = minuteClock.subscribe(() => {});
    expect(vi.getTimerCount()).toBe(1);
    expect(seen.at(-1)).toBe(noon.getTime());
    vi.advanceTimersByTime(60_000);
    expect(seen.at(-1)).toBe(noon.getTime() + 60_000);
    first();
    expect(vi.getTimerCount()).toBe(1);
    second();
    expect(vi.getTimerCount()).toBe(0);
  });
  it('lets a view that joins a running clock catch up at once', async () => {
    const seen: number[] = [];
    const overview = minuteClock.subscribe((value) => seen.push(value));
    vi.setSystemTime(noon.getTime() + 45_000);
    const page = minuteClock.subscribe(() => {});
    // No tick is due yet; the new reader still gets the current time.
    expect(vi.getTimerCount()).toBe(1);
    await Promise.resolve();
    expect(seen.at(-1)).toBe(noon.getTime() + 45_000);
    // The next tick counts from the catch-up, still on one shared timer.
    expect(vi.getTimerCount()).toBe(1);
    vi.advanceTimersByTime(59_000);
    expect(seen.at(-1)).toBe(noon.getTime() + 45_000);
    vi.advanceTimersByTime(1_000);
    expect(seen.at(-1)).toBe(noon.getTime() + 105_000);
    overview();
    page();
  });
  it('moves relative times with each tick', () => {
    const started = at(17, 12);
    const stop = minuteClock.subscribe(() => {});
    expect(relativeTime(started, get(minuteClock))).toBe('gerade eben');
    vi.advanceTimersByTime(3 * 60_000);
    expect(relativeTime(started, get(minuteClock))).toBe('vor 3 Min.');
    stop();
  });
});

describe('compact times', () => {
  const noon = new Date(2026, 5, 17, 12, 0).getTime();
  const at = (day: number, hour: number, minute = 0) =>
    new Date(2026, 5, day, hour, minute).toISOString();
  const jan2 = new Date(2026, 0, 2, 12, 0).getTime();
  const seconds = (count: number) => noon - count * 1000;

  it.each([
    ['now', 'jetzt', 'now', seconds(0)],
    ['under a minute', 'jetzt', 'now', seconds(59)],
    ['a minute', '1 Min.', '1 min', seconds(60)],
    ['under an hour', '59 Min.', '59 min', seconds(3599)],
    ['an hour', '1 Std.', '1 h', seconds(3600)],
    ['under a day', '23 Std.', '23 h', at(16, 12, 1)],
    ['a day', 'gestern', 'yesterday', at(16, 12)],
    ['the start of yesterday', 'gestern', 'yesterday', at(16, 0)],
    ['two calendar days', '2 Tage', '2 days', at(15, 23, 59)],
    ['six calendar days', '6 Tage', '6 days', at(11, 0)],
    ['a week', '10.06.', '10 Jun', at(10, 23, 59)],
    ['this year', '01.01.', '1 Jan', new Date(2026, 0, 1)],
    ['another year', '31.12.25', '31 Dec 25', new Date(2025, 11, 31, 23, 59)],
    ['clock skew', 'jetzt', 'now', at(17, 12, 5)],
    ['an invalid date', '', '', 'kein Datum'],
  ])('%s: „%s“, “%s”', (_, german, english, value) => {
    expect(compactTime(value, noon)).toBe(german);
    setLang('en');
    expect(compactTime(value, noon)).toBe(english);
  });

  it('counts days over New Year and adds the year to the date before it', () => {
    expect(compactTime(new Date(2025, 11, 30, 9), jan2)).toBe('3 Tage');
    expect(compactTime(new Date(2025, 11, 15, 9), jan2)).toBe('15.12.25');
    setLang('en');
    expect(compactTime(new Date(2025, 11, 30, 9), jan2)).toBe('3 days');
    expect(compactTime(new Date(2025, 11, 15, 9), jan2)).toBe('15 Dec 25');
  });
});

describe('relative times across a daylight-saving switch', () => {
  // Node re-reads TZ on assignment; restore it for the rest of the file.
  const zone = process.env.TZ;
  beforeAll(() => {
    process.env.TZ = 'Europe/Berlin';
  });
  afterAll(() => {
    if (zone === undefined) delete process.env.TZ;
    else process.env.TZ = zone;
  });

  it('keeps hours for earlier the same day on the 25-hour day', () => {
    // 25.10.2026 23:30 CET; 00:10 that day was still CEST (24 h 20 min ago).
    const now = Date.parse('2026-10-25T22:30:00Z');
    expect(new Date(now).getHours()).toBe(23);
    expect(relativeTime('2026-10-24T22:10:00Z', now)).toBe('vor 24 Std.');
    // 24.10. 23:50 CEST is the previous calendar day.
    expect(relativeTime('2026-10-24T21:50:00Z', now)).toBe('gestern');
  });
  it('keeps „gestern“ and hours right on the 23-hour day', () => {
    // 29.03.2026 23:30 CEST; 00:10 that day was CET (22 h 20 min ago).
    const now = Date.parse('2026-03-29T21:30:00Z');
    expect(relativeTime('2026-03-28T23:10:00Z', now)).toBe('vor 22 Std.');
    // 28.03. 00:10 CET: 46 h 20 min ago, still the previous calendar day.
    expect(relativeTime('2026-03-27T23:10:00Z', now)).toBe('gestern');
    expect(relativeTime('2026-03-27T22:50:00Z', now)).toBe('vor 2 Tagen');
  });
  it('counts calendar days across both switches', () => {
    // 30.03.2026 00:30 CEST; 24.03. 00:10 CET is six calendar days back,
    // although the 23-hour day makes it 5 days 23 h 20 min.
    const spring = Date.parse('2026-03-29T22:30:00Z');
    expect(relativeTime('2026-03-23T23:10:00Z', spring)).toBe('vor 6 Tagen');
    expect(relativeTime('2026-03-23T22:50:00Z', spring)).toBe('23.03.2026');
    // 31.10.2026 23:30 CET; 25.10. 00:10 CEST is six calendar days back,
    // although the 25-hour day makes it 7 days 20 min.
    const autumn = Date.parse('2026-10-31T22:30:00Z');
    expect(relativeTime('2026-10-24T22:10:00Z', autumn)).toBe('vor 6 Tagen');
    expect(relativeTime('2026-10-24T21:50:00Z', autumn)).toBe('24.10.2026');
  });
});

describe('in English', () => {
  const noon = new Date(2026, 5, 17, 12, 0).getTime();
  const at = (day: number, hour: number, minute = 0) =>
    new Date(2026, 5, day, hour, minute).toISOString();
  beforeEach(() => setLang('en'));

  it('writes the fallback, times and dates in English', () => {
    expect(errorMessage(undefined)).toBe(
      'The operation could not be completed. Try again.',
    );
    expect(clockTime(new Date(2026, 4, 1, 21, 40))).toBe('21:40');
    expect(atTime(new Date(2026, 5, 17, 23, 59), noon)).toBe('at 23:59');
    expect(atTime(new Date(2026, 5, 18, 0, 5), noon)).toBe(
      'on 18 Jun at 00:05',
    );
    expect(dateTime(new Date(2026, 5, 17, 9, 5))).toBe('17 Jun 2026, 09:05');
  });
  it('counts relative times in English', () => {
    expect(relativeTime(noon - 30_000, noon)).toBe('just now');
    expect(relativeTime(at(17, 11, 57), noon)).toBe('3 min ago');
    expect(relativeTime(at(17, 10), noon)).toBe('2 h ago');
    expect(relativeTime(at(16, 11), noon)).toBe('yesterday');
    expect(relativeTime(at(14, 12), noon)).toBe('3 days ago');
    expect(relativeTime(at(10, 23, 59), noon)).toBe('10 Jun 2026');
  });
});
