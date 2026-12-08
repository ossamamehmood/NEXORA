import { describe, expect, it } from 'vitest';
import { about, etaLeft, remainingFromFraction, remainingFromRate } from './eta';

describe('time estimates', () => {
  it('says plain things at every scale', () => {
    expect(etaLeft(Infinity)).toBe('Working out the time…');
    expect(etaLeft(4)).toBe('A few seconds left');
    expect(etaLeft(23)).toBe('About 25 s left');
    expect(etaLeft(130)).toBe('About 2 min left');
    expect(etaLeft(3 * 3600 + 600)).toBe('About 3 h 10 min left');
    expect(about(8)).toBe('a few seconds');
    expect(about(300)).toBe('about 5 min');
  });

  it('uses the last run until enough progress is measured', () => {
    expect(remainingFromFraction(1000, 0.05, 10_000)).toBe(9);
    expect(remainingFromFraction(1000, 0.05)).toBe(Infinity);
    expect(remainingFromFraction(5000, 0.5)).toBe(5);
    expect(remainingFromFraction(5000, 1)).toBe(0);
  });

  it('measures speed once there is enough data, and never divides by zero', () => {
    expect(remainingFromRate(1000, 3000, 2000, 1500)).toBe(4);
    expect(remainingFromRate(0, 3000, 0, 1500)).toBe(2);
    expect(remainingFromRate(3000, 3000, 2000, 1500)).toBe(0);
    expect(Number.isFinite(remainingFromRate(10, 100, 0, 0))).toBe(true);
  });
});
