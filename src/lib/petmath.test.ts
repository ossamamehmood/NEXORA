import { describe, expect, it } from 'vitest';
import { HAND, flightSpeed, clampToArea, countReversals, homePos, inertiaStep, nearHome, randomSpot, standOn, stepToward, velocityOf, walkSpeed, type Env } from './petmath';

const env: Env = {
  area: { x: 0, y: 0, w: 1920, h: 1040 },
  scale: 1.5,
  pet: { x: 0, y: 0, w: 252, h: 264 },
  widget: { x: 1500, y: 200, w: 348, h: 384 },
  feetX: 84,
  feetY: 172,
  seatOverlap: 22,
};

describe('pet maths', () => {
  it('sits centred on the widget with his feet just over its top edge', () => {
    const h = homePos(env)!;
    // feet = window + feet offset
    expect(h.x + env.feetX * env.scale).toBeCloseTo(1500 + 174);
    expect(h.y + env.feetY * env.scale).toBeCloseTo(200 + 22 * 1.5);
    expect(homePos({ ...env, widget: null })).toBeNull();
  });

  it('puts his fist in the middle of a button', () => {
    const p = standOn(env, { x: 20, y: 150, w: 40, h: 40 })!;
    expect(p.x + (env.feetX + HAND.x) * env.scale).toBeCloseTo(1500 + 40 * 1.5);
    expect(p.y + (env.feetY + HAND.y) * env.scale).toBeCloseTo(200 + 170 * 1.5);
  });

  it('flies fast, and the ship is slower than a dash', () => {
    expect(flightSpeed(1000, 1, false)).toBeGreaterThan(flightSpeed(1000, 1, true));
    expect(flightSpeed(10, 1, false)).toBe(760);
  });

  it('keeps the window on the desktop and picks wander spots inside it', () => {
    const c = clampToArea({ x: -50, y: 5000 }, env);
    expect(c.x).toBe(0);
    expect(c.y).toBe(1040 - 264);
    for (const r of [0, 0.5, 1]) {
      const s = randomSpot(env, () => r);
      expect(s.x).toBeGreaterThanOrEqual(0);
      expect(s.x + env.pet.w).toBeLessThanOrEqual(1920);
      expect(s.y + env.pet.h).toBeLessThanOrEqual(1040);
    }
  });

  it('walks toward a target and stops exactly on it', () => {
    let p = { x: 0, y: 0 };
    let done = false;
    for (let i = 0; i < 100 && !done; i++) {
      const r = stepToward(p, { x: 30, y: 40 }, 10);
      p = { x: r.x, y: r.y };
      done = r.done;
    }
    expect(done).toBe(true);
    expect(p).toEqual({ x: 30, y: 40 });
  });

  it('errands are brisk and never take much longer than about a second and a half', () => {
    const far = 2000;
    expect(far / walkSpeed(far, 1.5, true)).toBeLessThanOrEqual(1.5);
    expect(walkSpeed(far, 1.5, false)).toBeCloseTo(105);
  });

  it('spots a shake (several direction changes) but not a plain drag', () => {
    const shake = Array.from({ length: 12 }, (_, i) => ({ t: i * 60, x: (i % 2 ? 60 : 0) + 100, y: 0 }));
    const drag = Array.from({ length: 12 }, (_, i) => ({ t: i * 60, x: i * 40, y: 0 }));
    expect(countReversals(shake)).toBeGreaterThanOrEqual(4);
    expect(countReversals(drag)).toBe(0);
  });

  it('measures release velocity from the last moments', () => {
    const s = [{ t: 0, x: 0, y: 0 }, { t: 100, x: 10, y: 0 }, { t: 200, x: 60, y: 10 }];
    const v = velocityOf(s);
    expect(v.x).toBeCloseTo(500, 0);
    expect(velocityOf([])).toEqual({ x: 0, y: 0 });
  });

  it('a toss slows down, bounces off the edge and comes to rest', () => {
    let p = { x: 1500, y: 500 };
    let v = { x: 2500, y: 0 };
    let bounced = false;
    let done = false;
    for (let i = 0; i < 600 && !done; i++) {
      const r = inertiaStep(p, v, env, 1 / 30);
      if (r.v.x < 0) bounced = true;
      p = r.p;
      v = r.v;
      done = r.done;
      expect(p.x).toBeLessThanOrEqual(1920 - 252);
    }
    expect(bounced).toBe(true);
    expect(done).toBe(true);
  });

  it('snaps back onto the widget only when dropped close to it', () => {
    const h = homePos(env)!;
    expect(nearHome(env, { x: h.x + 40, y: h.y + 30 })).toBe(true);
    expect(nearHome(env, { x: h.x - 600, y: h.y })).toBe(false);
  });
});
