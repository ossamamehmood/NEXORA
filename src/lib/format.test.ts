import { describe, expect, it } from 'vitest';
import { bytes, clock, count, duration, pct, relativeTime, shortPath } from './format';

describe('format', () => {
  it('bytes', () => {
    expect(bytes(0)).toBe('0 B');
    expect(bytes(-5)).toBe('0 B');
    expect(bytes(512)).toBe('512 B');
    expect(bytes(1536)).toBe('1.5 KB');
    expect(bytes(5 * 1024 ** 3)).toBe('5.0 GB');
    expect(bytes(250 * 1024 ** 2)).toBe('250 MB');
    expect(bytes(NaN)).toBe('0 B');
  });
  it('pct clamps', () => {
    expect(pct(150)).toBe('100%');
    expect(pct(-3)).toBe('0%');
    expect(pct(42.4)).toBe('42%');
  });
  it('durations', () => {
    expect(duration(59)).toBe('59s');
    expect(duration(3725)).toBe('1h 2m');
    expect(duration(90000)).toBe('1d 1h');
    expect(clock(3725)).toBe('01:02:05');
  });
  it('relative time', () => {
    const now = new Date('2026-12-08T12:00:00Z');
    expect(relativeTime('2026-12-08T11:59:50Z', now)).toBe('just now');
    expect(relativeTime('2026-12-08T11:00:00Z', now)).toBe('1 h ago');
    expect(relativeTime('bad', now)).toBe('');
  });
  it('count and paths', () => {
    expect(count(1, 'file')).toBe('1 file');
    expect(count(1200, 'file')).toBe('1,200 files');
    const p = 'C:\\Users\\Me\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache\\Cache_Data\\f_000123';
    expect(shortPath(p, 50).endsWith('f_000123')).toBe(true);
    expect(shortPath(p, 50).length).toBeLessThanOrEqual(50);
  });
});
