/** Pure maths for the desktop buddy: where to stand, how to walk, how to toss. All screen units are physical pixels. */

export type Pt = { x: number; y: number };
export type Rect = { x: number; y: number; w: number; h: number };
export type Env = { area: Rect; scale: number; pet: Rect; widget: Rect | null; feetX: number; feetY: number; seatOverlap: number };

/** Window position that makes him sit on the widget's top edge. */
export function homePos(env: Env): Pt | null {
  const w = env.widget;
  if (!w) return null;
  return { x: w.x + w.w / 2 - env.feetX * env.scale, y: w.y + env.seatOverlap * env.scale - env.feetY * env.scale };
}

/** Where his fist is, relative to his feet, in CSS pixels, while he hovers and presses. */
export const HAND = { x: 18, y: -20 };

/** Window position that puts his fist on the middle of a widget button. `r` is the button's box in the widget's CSS pixels. */
export function standOn(env: Env, r: Rect): Pt | null {
  const w = env.widget;
  if (!w) return null;
  const bx = w.x + (r.x + r.w / 2) * env.scale;
  const by = w.y + (r.y + r.h / 2) * env.scale;
  return { x: bx - (env.feetX + HAND.x) * env.scale, y: by - (env.feetY + HAND.y) * env.scale };
}

/** Keeps the whole window inside the usable desktop. */
export function clampToArea(p: Pt, env: Env): Pt {
  const a = env.area;
  const maxX = a.x + a.w - env.pet.w;
  const maxY = a.y + a.h - env.pet.h;
  return { x: Math.min(Math.max(p.x, a.x), Math.max(a.x, maxX)), y: Math.min(Math.max(p.y, a.y), Math.max(a.y, maxY)) };
}

/** A random spot to wander to, away from the screen edges. `rnd` returns 0 to 1. */
export function randomSpot(env: Env, rnd: () => number = Math.random): Pt {
  const a = env.area;
  const padX = 24 * env.scale;
  const padY = 8 * env.scale;
  const x = a.x + padX + rnd() * Math.max(0, a.w - env.pet.w - padX * 2);
  const y = a.y + padY + rnd() * Math.max(0, a.h - env.pet.h - padY * 2);
  return clampToArea({ x, y }, env);
}

/** One step toward a target. `dist` is how far he may travel this tick. */
export function stepToward(from: Pt, to: Pt, dist: number): Pt & { dx: number; done: boolean } {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const d = Math.hypot(dx, dy);
  if (d <= dist || d < 0.5) return { x: to.x, y: to.y, dx, done: true };
  return { x: from.x + (dx / d) * dist, y: from.y + (dy / d) * dist, dx, done: false };
}

/** Speed of a superhero dash or a spaceship ride, px per second. */
export function flightSpeed(distance: number, scale: number, ship: boolean): number {
  return ship ? Math.max(380 * scale, distance / 1.7) : Math.max(760 * scale, distance / 0.9);
}

/** How long a trip should take: unhurried when wandering, brisk when running an errand. */
export function walkSpeed(distance: number, scale: number, errand: boolean): number {
  if (!errand) return 70 * scale;
  return Math.max(520 * scale, distance / 1.4);
}

export type Sample = { t: number; x: number; y: number };

/** How many times the x movement changed direction in the samples: a shake has several. */
export function countReversals(samples: Sample[], minSwing = 18): number {
  let dir = 0;
  let anchor = samples[0]?.x ?? 0;
  let reversals = 0;
  for (const s of samples) {
    const d = s.x - anchor;
    if (Math.abs(d) < minSwing) continue;
    const nd = d > 0 ? 1 : -1;
    if (dir !== 0 && nd !== dir) reversals++;
    dir = nd;
    anchor = s.x;
  }
  return reversals;
}

/** Release velocity in px per second from the last samples. */
export function velocityOf(samples: Sample[], windowMs = 140): Pt {
  const last = samples[samples.length - 1];
  if (!last) return { x: 0, y: 0 };
  const first = samples.find((s) => last.t - s.t <= windowMs) ?? last;
  const dt = (last.t - first.t) / 1000;
  if (dt <= 0) return { x: 0, y: 0 };
  return { x: (last.x - first.x) / dt, y: (last.y - first.y) / dt };
}

/** A toss: slide with friction and bounce softly off the edges of the desktop. */
export function inertiaStep(p: Pt, v: Pt, env: Env, dt: number): { p: Pt; v: Pt; done: boolean } {
  const friction = Math.pow(0.04, dt);
  let vx = v.x * friction;
  let vy = v.y * friction;
  let x = p.x + vx * dt;
  let y = p.y + vy * dt;
  const a = env.area;
  const maxX = a.x + a.w - env.pet.w;
  const maxY = a.y + a.h - env.pet.h;
  if (x < a.x) ((x = a.x), (vx = Math.abs(vx) * 0.6));
  if (x > maxX) ((x = maxX), (vx = -Math.abs(vx) * 0.6));
  if (y < a.y) ((y = a.y), (vy = Math.abs(vy) * 0.6));
  if (y > maxY) ((y = maxY), (vy = -Math.abs(vy) * 0.6));
  return { p: { x, y }, v: { x: vx, y: vy }, done: Math.hypot(vx, vy) < 30 * env.scale };
}

/** True when his feet are close to the widget's top edge (so he snaps back onto it). */
export function nearHome(env: Env, p: Pt): boolean {
  const h = homePos(env);
  if (!h) return false;
  return Math.hypot(p.x - h.x, p.y - h.y) < 70 * env.scale;
}
