import { describe, expect, it } from 'vitest';
import {
  Backoff,
  CLI_STAGGER,
  ProviderQueue,
  READ_GAP,
  READ_JITTER,
  backoffDelay,
  isCliQuotaAgent,
  rateLimited,
} from './quotaSchedule';

const MINUTE = 60_000;

describe('quota schedule (#100)', () => {
  it('doubles the backoff per 429 in a row up to an hour', () => {
    expect([1, 2, 3, 4, 5, 6, 12].map((n) => backoffDelay(n) / MINUTE)).toEqual(
      [5, 10, 20, 40, 60, 60, 60],
    );
    // A provider asking for longer wins; a day at most; nonsense is ignored.
    expect(backoffDelay(1, 2 * 3_600) / MINUTE).toBe(120);
    expect(backoffDelay(5, 600) / MINUTE).toBe(60);
    expect(backoffDelay(1, 10 ** 9) / MINUTE).toBe(24 * 60);
    expect(backoffDelay(1, -5) / MINUTE).toBe(5);
    expect(backoffDelay(1, Number.NaN) / MINUTE).toBe(5);
  });

  it('counts the streak per account and ends it on a good read', () => {
    const backoff = new Backoff();
    expect(backoff.until('a')).toBe(0);
    expect(backoff.limited('a', 0)).toBe(5 * MINUTE);
    expect(backoff.limited('a', 0, 0)).toBe(10 * MINUTE);
    expect(backoff.limited('b', 0)).toBe(5 * MINUTE);
    backoff.clear('a');
    expect(backoff.until('a')).toBe(0);
    expect(backoff.limited('a', 0)).toBe(5 * MINUTE);
  });

  it('forgets an account that left the cache only once its backoff ran out', () => {
    const backoff = new Backoff();
    backoff.limited('a', 0);
    backoff.limited('b', 0);
    // Still waiting: kept, so the streak goes on.
    backoff.prune(new Set(), MINUTE);
    expect(backoff.limited('a', MINUTE) - MINUTE).toBe(10 * MINUTE);
    // Run out: a still cached account keeps its streak, a gone one starts over.
    backoff.prune(new Set(['a']), 20 * MINUTE);
    expect(backoff.limited('a', 20 * MINUTE) - 20 * MINUTE).toBe(20 * MINUTE);
    expect(backoff.until('b')).toBe(0);
  });

  it('distinguishes local CLI quota agents from HTTP quota providers (#183)', () => {
    expect(isCliQuotaAgent('claude')).toBe(true);
    expect(isCliQuotaAgent('antigravity')).toBe(true);
    expect(isCliQuotaAgent('codex')).toBe(false);
    expect(isCliQuotaAgent('opencode')).toBe(false);
  });

  it('frees an HTTP provider a gap plus jitter after its read ends', () => {
    let draw = 0.5;
    const queue = new ProviderQueue(() => draw);
    expect(READ_GAP).toBe(1_500);
    expect(READ_JITTER).toBe(500);
    expect(queue.freeAt('codex')).toBe(0);
    queue.start('codex', 0);
    expect(queue.freeAt('codex')).toBe(Infinity);
    expect(queue.freeAt('opencode')).toBe(0);
    queue.finish('codex', 1_000);
    expect(queue.freeAt('codex')).toBe(1_000 + READ_GAP + READ_JITTER / 2);
    draw = 7;
    queue.start('codex', 0);
    queue.finish('codex', 0);
    expect(queue.freeAt('codex')).toBe(READ_GAP + READ_JITTER);
  });

  it('staggers local CLI quota agents concurrently without a post-finish pause (#183)', () => {
    const queue = new ProviderQueue(() => 0.5);
    expect(CLI_STAGGER).toBe(300);
    for (const agent of ['claude', 'antigravity'] as const) {
      expect(queue.freeAt(agent)).toBe(0);
      queue.start(agent, 1_000);
      expect(queue.freeAt(agent)).toBe(1_000 + CLI_STAGGER);
      queue.start(agent, 1_300);
      expect(queue.freeAt(agent)).toBe(1_300 + CLI_STAGGER);
      queue.finish(agent, 2_000);
      expect(queue.freeAt(agent)).toBe(1_300 + CLI_STAGGER);
    }
  });

  it('recognizes a limited read only by its Retry-After field', () => {
    expect(rateLimited({ windows: {}, detail: 'x', retryAfterSecs: 0 })).toBe(
      true,
    );
    expect(rateLimited({ windows: {}, detail: 'x' })).toBe(false);
    expect(rateLimited(undefined)).toBe(false);
  });
});
