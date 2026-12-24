import { describe, expect, it } from 'vitest';
import { quotaIntervals } from './quotaInterval';

describe('the quota intervals', () => {
  it('offers the usual ones once each', () => {
    expect(quotaIntervals(15, 60)).toEqual([1, 5, 10, 15, 30, 60]);
  });

  it('puts another stored value in its numeric place', () => {
    expect(quotaIntervals(12, 15)).toEqual([1, 5, 10, 12, 15, 30, 60]);
    expect(quotaIntervals(2)).toEqual([1, 2, 5, 10, 15, 30, 60]);
    expect(quotaIntervals(45)).toEqual([1, 5, 10, 15, 30, 45, 60]);
  });
});
