import { useCallback, useEffect, useRef, useState } from 'react';
import { api, isDesktop } from '../services/api';
import { applyTheme } from '../lib/app-state';
import { Buddy, type BuddyKind, type BuddyState } from './Buddy';
import { petListen, petSend, onTauri, type PetMsg } from '../services/petbus';
import {
  clampToArea,
  countReversals,
  homePos,
  inertiaStep,
  nearHome,
  randomSpot,
  standOn,
  stepToward,
  velocityOf,
  walkSpeed,
  type Env,
  type Pt,
  type Sample,
} from '../lib/petmath';

const wait = (ms: number) => new Promise<void>((r) => window.setTimeout(r, ms));
const between = (a: number, b: number) => a + Math.random() * (b - a);

/**
 * The desktop buddy: a small transparent window with Nex or Mira in it. It sits on top of the
 * widget, wanders the desktop (behind your apps), runs to whichever widget button you press,
 * and can be dragged, tossed and shaken. Everything runs only while it is visible, the walking
 * loop only exists during a trip, and the window is destroyed when Game Mode starts.
 */
export function Pet() {
  const [kind, setKind] = useState<BuddyKind>('nex');
  const [base, setBase] = useState<BuddyState>('idle');
  const [walking, setWalking] = useState<'walk' | 'run' | null>(null);
  const [flip, setFlip] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);
  const svgRef = useRef<SVGSVGElement>(null);
  const envRef = useRef<Env | null>(null);
  const posRef = useRef<Pt>({ x: 0, y: 0 });
  const mode = useRef<'home' | 'roam' | 'busy' | 'drag'>('home');
  const trip = useRef(0);
  const stateTimer = useRef<number>();
  const sayTimer = useRef<number>();
  const lastActive = useRef(Date.now());
  const nextWander = useRef(Date.now() + 20_000);
  const roam = useRef(true);
  const still = useRef(false);
  const baseRef = useRef<BuddyState>('idle');
  baseRef.current = base;
  const samples = useRef<Sample[]>([]);
  const releaseTimer = useRef<number>();
  const eyeRaf = useRef(0);
  const flipRef = useRef(false);
  flipRef.current = flip;

  const play = useCallback((s: BuddyState, ms = 0) => {
    window.clearTimeout(stateTimer.current);
    setBase(s);
    if (ms > 0) stateTimer.current = window.setTimeout(() => setBase('idle'), ms);
  }, []);
  const say = useCallback((text: string, ms = 3200) => {
    window.clearTimeout(sayTimer.current);
    setSaid(text);
    sayTimer.current = window.setTimeout(() => setSaid(null), ms);
  }, []);

  const refreshEnv = useCallback(async () => {
    const e = await api.petEnv().catch(() => null);
    if (e) {
      envRef.current = e;
      posRef.current = { x: e.pet.x, y: e.pet.y };
    }
    return e;
  }, []);

  /** Walk (or run) to a spot. Resolves true on arrival, false if something else took over. */
  const goTo = useCallback(
    (to: Pt, errand: boolean) =>
      new Promise<boolean>((resolve) => {
        const e = envRef.current;
        if (!e) return resolve(false);
        const id = ++trip.current;
        let p = { ...posRef.current };
        const speed = walkSpeed(Math.hypot(to.x - p.x, to.y - p.y), e.scale, errand);
        setWalking(errand ? 'run' : 'walk');
        let last = performance.now();
        const timer = window.setInterval(() => {
          if (trip.current !== id) {
            window.clearInterval(timer);
            return resolve(false);
          }
          const now = performance.now();
          const dt = Math.min(0.1, (now - last) / 1000);
          last = now;
          const st = stepToward(p, to, speed * dt);
          if (Math.abs(st.dx) > 6) setFlip(st.dx < 0);
          p = { x: st.x, y: st.y };
          posRef.current = p;
          void api.petMove(p.x, p.y);
          if (st.done) {
            window.clearInterval(timer);
            setWalking(null);
            resolve(true);
          }
        }, 33);
      }),
    [],
  );

  const cancelTrip = useCallback(() => {
    trip.current++;
    setWalking(null);
  }, []);

  const goHome = useCallback(
    async (errand = false) => {
      const e = await refreshEnv();
      const h = e ? homePos(e) : null;
      if (!e || !h) return;
      if (still.current) {
        posRef.current = h;
        void api.petMove(h.x, h.y);
      } else if (!(await goTo(h, errand))) return;
      mode.current = 'home';
      setFlip(false);
      nextWander.current = Date.now() + between(20_000, 45_000);
      void api.petRestack();
    },
    [goTo, refreshEnv],
  );

  // A job from the widget: run to the button, stomp it, tell the widget, go back.
  const errand = useCallback(
    async (m: Extract<PetMsg, { t: 'errand' }>) => {
      lastActive.current = Date.now();
      if (mode.current === 'drag') return void petSend({ t: 'pressed', rid: m.rid });
      cancelTrip();
      mode.current = 'busy';
      window.clearTimeout(stateTimer.current);
      const e = await refreshEnv();
      const spot = e ? standOn(e, { x: m.x, y: m.y, w: m.w, h: m.h }) : null;
      if (!e || !spot || still.current) {
        void petSend({ t: 'pressed', rid: m.rid });
        mode.current = 'home';
        return;
      }
      const target = clampToArea(spot, e);
      if (!(await goTo(target, true))) return;
      void api.petRestack();
      setBase('press');
      await wait(190);
      void petSend({ t: 'pressed', rid: m.rid });
      await wait(260);
      setBase('idle');
      await goHome(true);
    },
    [cancelTrip, goHome, goTo, refreshEnv],
  );

  const wander = useCallback(async () => {
    if (!roam.current || still.current) return;
    const e = await refreshEnv();
    if (!e || mode.current === 'drag' || mode.current === 'busy') return;
    const away = !nearHome(e, posRef.current);
    const r = Math.random();
    if (away && r < 0.45) return void goHome();
    if (r < 0.7) {
      mode.current = 'roam';
      const ok = await goTo(randomSpot(e), false);
      if (!ok) return;
      mode.current = 'roam';
      void api.petRestack();
      const t = Math.random();
      if (t < 0.4) play('wave', 1400);
      else if (t < 0.65) play('cheer', 1300);
      nextWander.current = Date.now() + between(9_000, 24_000);
    } else {
      play(r < 0.85 ? 'wave' : 'cheer', 1400);
      nextWander.current = Date.now() + between(14_000, 32_000);
    }
  }, [goHome, goTo, play, refreshEnv]);

  const endDrag = useCallback(async () => {
    const pts = samples.current;
    samples.current = [];
    const e = await refreshEnv();
    if (!e) return void (mode.current = 'roam');
    const last = pts[pts.length - 1];
    if (last) posRef.current = { x: last.x, y: last.y };
    const reversals = countReversals(pts, 18 * e.scale);
    const v = velocityOf(pts);
    const speed = Math.hypot(v.x, v.y);
    lastActive.current = Date.now();
    nextWander.current = Date.now() + between(15_000, 35_000);
    if (reversals >= 4) {
      mode.current = 'busy';
      play('dizzy', 2300);
      say('Woah… dizzy!', 2300);
      await wait(2300);
    } else if (speed > 350 * e.scale && !still.current) {
      mode.current = 'busy';
      setBase('fly');
      let st = { p: { ...posRef.current }, v, done: false };
      let t = performance.now();
      await new Promise<void>((res) => {
        const timer = window.setInterval(() => {
          const n = performance.now();
          const dt = Math.min(0.05, (n - t) / 1000);
          t = n;
          st = { ...inertiaStep(st.p, st.v, e, dt) };
          posRef.current = st.p;
          void api.petMove(st.p.x, st.p.y);
          if (st.done) {
            window.clearInterval(timer);
            res();
          }
        }, 16);
      });
      play('cheer', 1400);
      say('Wheee!', 1600);
      await wait(1200);
    }
    const e2 = await refreshEnv();
    if (e2 && nearHome(e2, posRef.current)) await goHome();
    else mode.current = 'roam';
    setBase((b) => (b === 'fly' ? 'idle' : b));
    void api.petRestack();
  }, [goHome, play, refreshEnv, say]);

  // Settings, theme and first placement.
  const loadSettings = useCallback(async () => {
    const s = await api.settings().catch(() => null);
    if (!s) return;
    setKind(s.pet_kind === 'mira' ? 'mira' : 'nex');
    roam.current = s.pet_roam;
    still.current = s.widget_animated === false;
    document.documentElement.dataset.still = String(still.current);
    applyTheme(s.theme, false);
  }, []);

  useEffect(() => {
    document.documentElement.classList.add('widget', 'pet');
    void (async () => {
      await loadSettings();
      await refreshEnv();
      await goHome();
      play('wave', 1600);
      say('Hi! Drag me anywhere.', 3000);
    })();
    const offs: Array<() => void> = [];
    let dead = false;
    const keep = (p: Promise<() => void>) => p.then((o) => (dead ? o() : offs.push(o)));
    keep(
      petListen((m) => {
        if (m.t === 'play') {
          lastActive.current = Date.now();
          if (m.state && mode.current !== 'drag') play(m.state, m.ms ?? 0);
          if (m.say) say(m.say, m.sayMs);
        } else if (m.t === 'errand') void errand(m);
        else if (m.t === 'home') void goHome();
      }),
    );
    let movedTimer = 0;
    keep(
      onTauri('widget-moved', () => {
        if (mode.current !== 'home') return;
        window.clearTimeout(movedTimer);
        movedTimer = window.setTimeout(async () => {
          const e = await refreshEnv();
          const h = e && homePos(e);
          if (e && h && mode.current === 'home') {
            posRef.current = h;
            void api.petMove(h.x, h.y);
          }
        }, 40);
      }),
    );
    keep(
      onTauri('pet-refresh', async () => {
        await loadSettings();
        if (!roam.current && mode.current !== 'drag') void goHome();
      }),
    );
    if (isDesktop) {
      keep(
        import('@tauri-apps/api/window').then(({ getCurrentWindow }) =>
          getCurrentWindow().onMoved((e) => {
            if (mode.current !== 'drag') return;
            samples.current.push({ t: performance.now(), x: e.payload.x, y: e.payload.y });
            if (samples.current.length > 40) samples.current.shift();
            window.clearTimeout(releaseTimer.current);
            releaseTimer.current = window.setTimeout(() => void endDrag(), 160);
          }),
        ),
      );
    }
    const vis = () => setPaused(document.visibilityState !== 'visible');
    document.addEventListener('visibilitychange', vis);
    // One slow timer: wander now and then, nap after a quiet minute.
    const slow = window.setInterval(() => {
      if (document.visibilityState !== 'visible') return;
      const now = Date.now();
      const idle = baseRef.current === 'idle';
      if (idle && now - lastActive.current > 70_000 && (mode.current === 'home' || mode.current === 'roam')) {
        setBase('sleep');
        return;
      }
      if (baseRef.current === 'sleep') return;
      if (idle && now >= nextWander.current && (mode.current === 'home' || mode.current === 'roam')) {
        nextWander.current = now + 60_000;
        void wander();
      }
    }, 3000);
    return () => {
      dead = true;
      offs.forEach((o) => o());
      window.clearInterval(slow);
      document.removeEventListener('visibilitychange', vis);
      window.clearTimeout(releaseTimer.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const wake = () => {
    lastActive.current = Date.now();
    if (baseRef.current === 'sleep') {
      play('wave', 1300);
      say('Oh, hi! I was resting.', 2400);
    }
  };

  const onMouse = (e: React.MouseEvent) => {
    wake();
    if (eyeRaf.current) return;
    const { clientX, clientY } = e;
    eyeRaf.current = requestAnimationFrame(() => {
      eyeRaf.current = 0;
      const el = svgRef.current;
      if (!el) return;
      const b = el.getBoundingClientRect();
      const c = (v: number) => Math.max(-1, Math.min(1, v));
      const dx = c((clientX - (b.left + b.width / 2)) / 120);
      el.style.setProperty('--ex', String(flipRef.current ? -dx : dx));
      el.style.setProperty('--ey', String(c((clientY - (b.top + b.height * 0.3)) / 120)));
    });
  };

  // Press and move more than a few pixels = pick him up with the native window drag.
  const down = useRef<{ x: number; y: number } | null>(null);
  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    wake();
    down.current = { x: e.clientX, y: e.clientY };
  };
  const onMove = async (e: React.PointerEvent) => {
    const d = down.current;
    if (!d || Math.hypot(e.clientX - d.x, e.clientY - d.y) < 5) return;
    down.current = null;
    if (!isDesktop) return;
    cancelTrip();
    window.clearTimeout(stateTimer.current);
    mode.current = 'drag';
    samples.current = [];
    setBase('fly');
    setSaid(null);
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().startDragging().catch(() => undefined);
    // If the window never moved, nothing will call endDrag, so settle by ourselves.
    window.clearTimeout(releaseTimer.current);
    releaseTimer.current = window.setTimeout(() => void endDrag(), 400);
  };
  const onUp = () => {
    if (down.current) {
      down.current = null;
      play('wave', 1200);
      void petSend({ t: 'clicked' });
    }
  };

  const shown: BuddyState = walking ?? base;

  return (
    <div className="relative h-full w-full" onMouseMove={onMouse} onMouseLeave={() => undefined}>
      {said && (
        <div
          className="pet-bubble absolute left-1/2 top-1 z-10 w-max max-w-[150px] -translate-x-1/2 rounded-2xl rounded-bl-sm border border-line/25 bg-surface px-2.5 py-1.5 text-center text-[11px] leading-tight text-ink shadow-md"
        >
          {said}
        </div>
      )}
      <div
        className="absolute bottom-[4px] left-1/2 -ml-[72px] touch-none"
        style={{ width: 144, height: 106, transform: flip ? 'scaleX(-1)' : undefined }}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
      >
        <Buddy kind={kind} state={shown} paused={paused} onClick={() => undefined} svgRef={svgRef} />
      </div>
    </div>
  );
}
