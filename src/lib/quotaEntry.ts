/*
 * One cached quota reading of `agentQuotas.svelte.ts` and the rules that
 * need no cache: what counts as figures, when an unselected reading is too
 * old to keep, and the limits both share.
 */
import { t } from './i18n';
import type { QuotaContext } from './quotaContexts';
import { rateLimited } from './quotaSchedule';
import { quotaSourceEnv } from './quotaSource';
import type { AgentQuota } from './quotaTypes';
import type { AgentId } from './types';

// A provider that keeps reporting a reset moments away must not turn into a request loop.
export const MIN_INTERVAL = 30_000;
// A failed read keeps the last good windows this long from the first failure after a
// good read (later failures do not extend it): enough for a network blip, short enough
// that a signed-out account does not keep its old figures. A read the provider limited
// (429, #100) says nothing about the account: windows with a reset stay until it; only
// those without one follow this limit, counted from the last good read. A reading that
// was not shown when its next read fell due (another environment or agent selected)
// counts as unconfirmed from then on: the same limit bounds how long it is kept.
export const STALE_LIMIT = 15 * 60_000;
/** A read that failed without a reading, in the shown language. */
export const unavailable = (): AgentQuota => ({
  windows: {},
  detail: t().dashboard.quota.unavailable,
});

export const hasWindows = (quota?: AgentQuota) =>
  Object.keys(quota?.windows ?? {}).length > 0;

export const resets = (quota?: AgentQuota) =>
  Object.values(quota?.windows ?? {})
    .map((window) => Date.parse(window.resetAt ?? ''))
    .filter((reset) => !Number.isNaN(reset));

export const hidden = () => typeof document !== 'undefined' && document.hidden;

export interface Entry {
  /** The account: agent, source environment (`quotaSource.ts`), profile and sign-in. */
  key: string;
  /** What the read asks for; its `env` is the source environment. */
  context: QuotaContext;
  result?: AgentQuota;
  busy: boolean;
  /** Due, waiting for its provider to be free (#100). */
  queued: boolean;
  nextRead: number;
  lastRead?: number;
  goodAt?: number;
  /** Since when the figures are unconfirmed: the first failed or missed read. */
  failedAt?: number;
  staleUntil?: number;
}

/** Where an agent's profile sits among the shown readings. */
export const slot = (agent: AgentId, profile: string) =>
  JSON.stringify([agent, profile]);

/**
 * A new entry for `context`, keyed by the account its read uses: environments
 * that share a quota source share the entry, so switching between them reads
 * nothing.
 */
export function newEntry(context: QuotaContext): Entry {
  const env = quotaSourceEnv(context.agent, context.env);
  const { agent, profile, identity } = context;
  return {
    key: JSON.stringify([agent, env, profile, identity]),
    context: { ...context, env },
    busy: false,
    queued: false,
    nextRead: 0,
  };
}

/** The key `newEntry` gives `context`. */
export const entryKey = (context: QuotaContext) => newEntry(context).key;

/**
 * Whether an entry that is not shown may go: it was never read, or its next
 * read has been due for the stale limit — figures a shown entry would have
 * dropped by then.
 */
export const evictable = (entry: Entry, now: number) =>
  !entry.busy && now >= entry.nextRead + STALE_LIMIT;

/**
 * An entry shown again after its next read fell due while it was not shown:
 * its good figures count as unconfirmed since then, so the read that now runs
 * keeps them no longer than a shown entry's failed read would have.
 */
export function markMissedRead(entry: Entry, now: number) {
  if (
    entry.busy ||
    now < entry.nextRead ||
    entry.failedAt !== undefined ||
    !hasWindows(entry.result) ||
    rateLimited(entry.result)
  )
    return;
  entry.failedAt = entry.nextRead;
  entry.staleUntil = entry.nextRead + STALE_LIMIT;
}
