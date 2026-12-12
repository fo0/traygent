import { MINUTE } from './clock';
import type { AgentQuota } from './quotaTypes';
import type { AgentId } from './types';

/*
 * Pacing of provider reads (#100, #183). HTTP providers see at most one read
 * of Traygent's at a time with a short pause between reads; local CLI
 * providers stagger concurrent profile reads; an account the provider limited
 * (HTTP 429) waits out a growing backoff.
 */

/** The least pause between the end of one HTTP provider read and the next. */
export const READ_GAP = 1_500;
/** The most random extra pause, so several accounts never line up again. */
export const READ_JITTER = 500;
/** Stagger between concurrent local CLI quota reads of the same agent (#183). */
export const CLI_STAGGER = 300;
/** The pause after the 1st, 2nd, … 429 in a row; the last one repeats. */
const BACKOFF = [5, 10, 20, 40, 60].map((minutes) => minutes * MINUTE);
/** The longest `Retry-After` honoured; Rust caps it the same. */
const MAX_RETRY_AFTER = 24 * 60 * MINUTE;

/** Agents whose quota reads run via isolated local CLI processes rather than shared HTTP endpoints. */
export const isCliQuotaAgent = (agent: AgentId): boolean =>
  agent === 'claude' || agent === 'antigravity';

/** A read the provider refused as too frequent. */
export const rateLimited = (
  quota?: AgentQuota,
): quota is AgentQuota & { retryAfterSecs: number } =>
  typeof quota?.retryAfterSecs === 'number';

/** The windows with a reset of their own: a 429 keeps them until it. */
export const withReset = (windows: AgentQuota['windows']) =>
  Object.fromEntries(
    Object.entries(windows).filter(([, window]) => window?.resetAt != null),
  );

/**
 * The wait after the `streak`-th 429 in a row (from 1): 5, 10, 20, 40, then
 * 60 minutes, and never shorter than the provider's `Retry-After`.
 */
export function backoffDelay(streak: number, retryAfterSecs = 0): number {
  const step = BACKOFF[Math.min(Math.max(streak, 1), BACKOFF.length) - 1]!;
  const asked = Number.isFinite(retryAfterSecs)
    ? Math.min(Math.max(retryAfterSecs, 0) * 1000, MAX_RETRY_AFTER)
    : 0;
  return Math.max(step, asked);
}

/** Per account (cache key): the 429 streak and when the next read may go. */
export class Backoff {
  #accounts = new Map<string, { streak: number; until: number }>();

  until(key: string) {
    return this.#accounts.get(key)?.until ?? 0;
  }

  /** Counts a 429 for `key` and returns when its next read may start. */
  limited(key: string, now: number, retryAfterSecs?: number) {
    const streak = (this.#accounts.get(key)?.streak ?? 0) + 1;
    const until = now + backoffDelay(streak, retryAfterSecs);
    this.#accounts.set(key, { streak, until });
    return until;
  }

  /** A good read ends the streak. */
  clear(key: string) {
    this.#accounts.delete(key);
  }

  /** Forgets the accounts that left the cache once their backoff has run out. */
  prune(cached: { has(key: string): boolean }, now: number) {
    for (const [key, { until }] of this.#accounts)
      if (until <= now && !cached.has(key)) this.#accounts.delete(key);
  }
}

/**
 * Per provider: HTTP providers run at most one read in flight, the next a gap
 * plus jitter later; local CLI providers stagger concurrent starts (#183).
 */
export class ProviderQueue {
  #busy = new Set<AgentId>();
  #freeAt = new Map<AgentId, number>();
  #random: () => number;

  constructor(random: () => number = Math.random) {
    this.#random = random;
  }

  /** When `agent`'s next read may start; `Infinity` while an HTTP read is in flight. */
  freeAt(agent: AgentId) {
    return this.#busy.has(agent) ? Infinity : (this.#freeAt.get(agent) ?? 0);
  }

  start(agent: AgentId, now: number) {
    if (isCliQuotaAgent(agent)) {
      this.#freeAt.set(agent, now + CLI_STAGGER);
      return;
    }
    this.#busy.add(agent);
  }

  finish(agent: AgentId, now: number) {
    if (isCliQuotaAgent(agent)) return;
    this.#busy.delete(agent);
    const jitter = Math.min(Math.max(this.#random(), 0), 1) * READ_JITTER;
    this.#freeAt.set(agent, now + READ_GAP + jitter);
  }
}
