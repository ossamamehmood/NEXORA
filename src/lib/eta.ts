import { useEffect, useState } from 'react';

/** Plain-language time estimates. Every estimate is labelled "about" and rounded. */

/** "About 3 min left", "A few seconds left". `sec` may be fractional or Infinity. */
export function etaLeft(sec: number): string {
  if (!Number.isFinite(sec)) return 'Working out the time…';
  if (sec < 10) return 'A few seconds left';
  if (sec < 55) return `About ${Math.ceil(sec / 5) * 5} s left`;
  if (sec < 3600) return `About ${Math.max(1, Math.round(sec / 60))} min left`;
  const h = Math.floor(sec / 3600);
  const m = Math.round((sec % 3600) / 60);
  return `About ${h} h${m ? ` ${m} min` : ''} left`;
}

/** "about 2 min", "under a minute", for estimates shown before something starts. */
export function about(sec: number): string {
  if (sec < 15) return 'a few seconds';
  if (sec < 50) return 'under a minute';
  if (sec < 3600) return `about ${Math.max(1, Math.round(sec / 60))} min`;
  const h = sec / 3600;
  return `about ${h < 1.5 ? 1 : Math.round(h)} h`;
}

/**
 * Remaining time for work measured as a fraction done. Early on the fraction is
 * noisy, so a previous run's duration (if known) is used until 15% is done.
 */
export function remainingFromFraction(elapsedMs: number, fraction: number, previousMs?: number): number {
  if (fraction >= 1) return 0;
  if (fraction >= 0.15) return (elapsedMs * (1 - fraction)) / fraction / 1000;
  if (previousMs) return Math.max(previousMs - elapsedMs, 1000) / 1000;
  return Infinity;
}

/** Remaining time from a measured rate (units per second), e.g. files cleaned. */
export function remainingFromRate(done: number, total: number, elapsedMs: number, fallbackPerSec: number): number {
  const left = Math.max(0, total - done);
  if (left === 0) return 0;
  const rate = done > 20 && elapsedMs > 800 ? done / (elapsedMs / 1000) : fallbackPerSec;
  return left / Math.max(rate, 1);
}


/** Current time, refreshed every second while `active`, for live estimates. */
export function useClock(active: boolean): number {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [active]);
  return now;
}
