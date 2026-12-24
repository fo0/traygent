/** The poll intervals „Kontingente alle … Min.“ offers, in minutes. */
const QUOTA_INTERVALS = [1, 5, 10, 15, 30, 60];

/**
 * The offered intervals plus the ones in use, each in its numeric place, so
 * a value stored before the choice was a row of segments stays selectable.
 */
export function quotaIntervals(...inUse: number[]): number[] {
  return [...new Set([...QUOTA_INTERVALS, ...inUse])].sort((a, b) => a - b);
}
