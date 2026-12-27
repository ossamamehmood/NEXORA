import { useCallback, useEffect, useRef, useState } from 'react';
import { api, isDesktop } from '../services/api';
import { applyTheme } from '../lib/app-state';
import { lookOf, speak, DEFAULT_LOOK, type Look } from '../lib/look';
import { Buddy, type BuddyKind, type BuddyState } from './Buddy';
import { ShipGlass, ShipHull } from './Ship';
import { PHRASES, interpret } from '../lib/voice';
import { petListen, petSend, onTauri, type PetMsg } from '../services/petbus';
import {
  countReversals,
  flightSpeed,
  homePos,
  inertiaStep,
  nearHome,
  clampToArea,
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

type How = 'walk' | 'run' | 'dash' | 'ship' | 'glide';
type Ship = 'off' | 'in' | 'on' | 'out';

/**
 * The desktop buddy: a small transparent window with Nex or Mira in it. It sits on top of the
 * widget, wanders the desktop behind your apps, flies like a superhero to the widget button you
 * press and taps it with his hand, sweeps the desktop with a brush or scanner while a job runs,
 * rides his spaceship, and can be dragged, tossed, shaken, dropped (double-click) and teased.
 * Everything runs only while it is visible, the movement loop only exists during a trip, and
 * the window is destroyed when Game Mode starts.
 */
export function Pet() {
  const [kind, setKind] = useState<BuddyKind>('nex');
  const [base, setBase] = useState<BuddyState>('idle');
  const [walking, setWalking] = useState<How | null>(null);
  const [flip, setFlip] = useState(false);
  const [tilt, setTilt] = useState(0);
  const [said, setSaid] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);
  const [look, setLook] = useState<Look>(DEFAULT_LOOK);
  const [menu, setMenu] = useState(false);
  const [ship, setShip] = useState<Ship>('off');
  const [boarded, setBoarded] = useState(false);
  const svgRef = useRef<SVGSVGElement>(null);
  const envRef = useRef<Env | null>(null);
  const posRef = useRef<Pt>({ x: 0, y: 0 });
  const mode = useRef<'home' | 'roam' | 'busy' | 'drag'>('home');
  const trip = useRef(0);
  const epoch = useRef(0);
  const sweepOn = useRef(false);
  const stateTimer = useRef<number>();
  const sayTimer = useRef<number>();
  const lastActive = useRef(Date.now());
  const nextWander = useRef(Date.now() + 15_000);
  const roam = useRef(true);
  const voice = useRef(false);
  const stay = useRef(false);
  const menuOn = useRef(true);
  const kindRef = useRef<BuddyKind>('nex');
  const clickTimer = useRef<number>();
  const nextChat = useRef(Date.now() + 8 * 60_000);
  const still = useRef(false);
  const baseRef = useRef<BuddyState>('idle');
  baseRef.current = base;
  const samples = useRef<Sample[]>([]);
  const releaseTimer = useRef<number>();
  const eyeRaf = useRef(0);
  const flipRef = useRef(false);
  flipRef.current = flip;
  const lastClick = useRef(0);
  const pokes = useRef<number[]>([]);
  const holdTimer = useRef<number>();

  const play = useCallback((s: BuddyState, ms = 0) => {
    window.clearTimeout(stateTimer.current);
    setBase(s);
    if (ms > 0) stateTimer.current = window.setTimeout(() => setBase('idle'), ms);
  }, []);
  const say = useCallback((text: string, ms = 3200) => {
    window.clearTimeout(sayTimer.current);
    setSaid(text);
    if (voice.current) speak(text, kindRef.current === 'mira');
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

  /** Moves the window to a spot. Resolves true on arrival, false if something else took over. */
  const goTo = useCallback(
    (to: Pt, how: How) =>
      new Promise<boolean>((resolve) => {
        const e = envRef.current;
        if (!e) return resolve(false);
        const id = ++trip.current;
        let p = { ...posRef.current };
        const d = Math.hypot(to.x - p.x, to.y - p.y);
        const speed =
          how === 'walk' ? walkSpeed(d, e.scale, false) : how === 'run' ? walkSpeed(d, e.scale, true) : how === 'glide' ? 300 * e.scale : flightSpeed(d, e.scale, how === 'ship');
        setWalking(how === 'glide' ? null : how);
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
          if (Math.abs(st.dx) > 6) {
            setFlip(st.dx < 0);
            if (how === 'ship') setTilt(st.dx < 0 ? -9 : 9);
          }
          p = { x: st.x, y: st.y };
          posRef.current = p;
          void api.petMove(p.x, p.y);
          if (st.done) {
            window.clearInterval(timer);
            setWalking(null);
            setTilt(0);
            resolve(true);
          }
        }, 33);
      }),
    [],
  );

  /** Stops whatever he was doing (a trip, a sweep, a ride in progress). */
  const cancelTrip = useCallback(() => {
    trip.current++;
    epoch.current++;
    sweepOn.current = false;
    setWalking(null);
    setTilt(0);
  }, []);

  const goHome = useCallback(
    async (how: How = 'walk') => {
      const ep = epoch.current;
      const e = await refreshEnv();
      const h = e ? homePos(e) : null;
      if (!e || !h || ep !== epoch.current) return;
      if (still.current) {
        posRef.current = h;
        void api.petMove(h.x, h.y);
      } else if (!(await goTo(h, how))) return;
      mode.current = 'home';
      setFlip(false);
      nextWander.current = Date.now() + between(20_000, 45_000);
      void api.petRestack();
    },
    [goTo, refreshEnv],
  );

  // A job from the widget: fly to the button like a superhero, tap it with his hand, fly back.
  const errand = useCallback(
    async (m: Extract<PetMsg, { t: 'errand' }>) => {
      lastActive.current = Date.now();
      if (mode.current === 'drag') return void petSend({ t: 'pressed', rid: m.rid });
      cancelTrip();
      const ep = epoch.current;
      mode.current = 'busy';
      window.clearTimeout(stateTimer.current);
      setShip('off');
      setBoarded(false);
      const e = await refreshEnv();
      const spot = e ? standOn(e, { x: m.x, y: m.y, w: m.w, h: m.h }) : null;
      if (ep !== epoch.current) return;
      if (!e || !spot || still.current) {
        void petSend({ t: 'pressed', rid: m.rid });
        mode.current = 'home';
        return;
      }
      if (!(await goTo(spot, 'dash'))) return;
      setFlip(false);
      void api.petRestack();
      setBase('press');
      await wait(330);
      void petSend({ t: 'pressed', rid: m.rid });
      await wait(430);
      if (ep !== epoch.current) return;
      setBase('cheer');
      await wait(350);
      if (ep !== epoch.current) return;
      setBase('idle');
      await goHome('dash');
    },
    [cancelTrip, goHome, goTo, refreshEnv],
  );

  // While a scan or clean runs, he sweeps around the desktop with the scanner or the brush.
  const startSweep = useCallback(
    async (tool: 'scan' | 'clean') => {
      window.clearTimeout(stateTimer.current);
      if (mode.current === 'drag') return;
      cancelTrip();
      const ep = epoch.current;
      setShip('off');
      setBoarded(false);
      setBase(tool);
      if (!roam.current || still.current) return;
      sweepOn.current = true;
      mode.current = 'busy';
      const e = await refreshEnv();
      if (!e || ep !== epoch.current) return;
      const t0 = Date.now();
      while (ep === epoch.current && Date.now() - t0 < 20_000) {
        if (!(await goTo(randomSpot(e), 'glide'))) return;
      }
      if (ep === epoch.current) {
        sweepOn.current = false;
        await goHome('dash');
      }
    },
    [cancelTrip, goHome, goTo, refreshEnv],
  );

  const finishSweep = useCallback(async () => {
    cancelTrip();
    const ep = epoch.current;
    play('cheer', 1500);
    say('All done!', 1800);
    await wait(900);
    if (ep === epoch.current) await goHome('dash');
  }, [cancelTrip, goHome, play, say]);

  // Double-click: he falls to the bottom of the screen, lies there, gets up and walks back.
  const fall = useCallback(async () => {
    if (mode.current === 'drag') return;
    cancelTrip();
    const ep = epoch.current;
    mode.current = 'busy';
    window.clearTimeout(stateTimer.current);
    setShip('off');
    setBoarded(false);
    setSaid(null);
    const e = await refreshEnv();
    if (!e || ep !== epoch.current) return;
    const origin = { ...posRef.current };
    say('Whoa!', 1200);
    setBase('fly');
    if (!still.current) {
      const floor = e.area.y + e.area.h - e.pet.h;
      let y = origin.y;
      let vy = -420 * e.scale;
      let t = performance.now();
      await new Promise<void>((res) => {
        const timer = window.setInterval(() => {
          if (ep !== epoch.current) {
            window.clearInterval(timer);
            return res();
          }
          const n = performance.now();
          const dt = Math.min(0.05, (n - t) / 1000);
          t = n;
          vy += 2600 * e.scale * dt;
          y += vy * dt;
          if (y >= floor) {
            y = floor;
            if (vy > 700 * e.scale) vy = -vy * 0.28;
            else {
              window.clearInterval(timer);
              posRef.current = { x: origin.x, y };
              void api.petMove(origin.x, y);
              return res();
            }
          }
          posRef.current = { x: origin.x, y };
          void api.petMove(origin.x, y);
        }, 16);
      });
    }
    if (ep !== epoch.current) return;
    setBase('lie');
    say('Ouch…', 1600);
    await wait(1700);
    if (ep !== epoch.current) return;
    setBase('getup');
    await wait(900);
    if (ep !== epoch.current) return;
    play('cheer', 1200);
    say("I'm okay!", 1400);
    await wait(700);
    if (ep !== epoch.current) return;
    if (!still.current && (await goTo(origin, 'run'))) {
      const e2 = await refreshEnv();
      if (e2 && nearHome(e2, posRef.current)) await goHome();
      else mode.current = 'roam';
    } else if (ep === epoch.current) mode.current = 'roam';
    nextWander.current = Date.now() + between(15_000, 35_000);
    void api.petRestack();
  }, [cancelTrip, goHome, goTo, play, refreshEnv, say]);

  // Hop into the spaceship, fly to a spot, park and climb out.
  const rideShip = useCallback(
    async (to?: Pt) => {
      if (mode.current === 'drag') return;
      cancelTrip();
      const ep = epoch.current;
      mode.current = 'busy';
      window.clearTimeout(stateTimer.current);
      setBase('idle');
      const e = await refreshEnv();
      if (!e || ep !== epoch.current) return;
      const target = to ?? randomSpot(e);
      setShip('in');
      say('Ship time!', 1400);
      await wait(650);
      if (ep !== epoch.current) return;
      setBoarded(true);
      setBase('sit');
      await wait(650);
      if (ep !== epoch.current) return;
      if (!still.current && !(await goTo(target, 'ship'))) return;
      await wait(250);
      if (ep !== epoch.current) return;
      setBoarded(false);
      await wait(550);
      if (ep !== epoch.current) return;
      setShip('out');
      play('wave', 1500);
      say("Parked!", 1500);
      await wait(650);
      if (ep !== epoch.current) return;
      setShip('off');
      mode.current = 'roam';
      void api.petRestack();
      nextWander.current = Date.now() + between(12_000, 26_000);
    },
    [cancelTrip, goTo, play, refreshEnv, say],
  );

  const annoyed = useCallback(async () => {
    if (mode.current === 'drag' || mode.current === 'busy') return;
    say('Hey! Stop poking me!', 2400);
    play('annoyed', 2600);
  }, [play, say]);

  const huff = useCallback(async () => {
    if (mode.current === 'drag' || mode.current === 'busy') return;
    cancelTrip();
    const ep = epoch.current;
    mode.current = 'busy';
    pokes.current = [];
    say("That's it, I'm leaving!", 2000);
    play('annoyed');
    await wait(1700);
    const e = await refreshEnv();
    if (!e || ep !== epoch.current) return;
    if (!still.current && !(await goTo(randomSpot(e), 'dash'))) return;
    play('sit', 9000);
    say('Hmph.', 2200);
    await wait(9000);
    if (ep !== epoch.current) return;
    say('…okay, I forgive you.', 2200);
    await wait(1200);
    if (ep === epoch.current) await goHome('dash');
  }, [cancelTrip, goHome, goTo, play, refreshEnv, say]);

  // Now and then (every 9 to 14 minutes, only when nothing else is going on) he says something useful.
  const chatter = useCallback(async () => {
    const m = await api.metrics().catch(() => null);
    const ram = m ? (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100 : 0;
    if (ram >= 85) {
      play('wave', 1500);
      say(`Memory is ${Math.round(ram)}% full. Click me, then Free RAM.`, 5200);
      return;
    }
    const tips = [
      'Stretch your shoulders. I will wait.',
      'Tip: Game Mode puts everything back when you are done.',
      'Click me for shortcuts to Downloads, Desktop and more.',
      'Quick scan in the widget changes nothing until you press Clean.',
      'Drink some water!',
    ];
    play('cheer', 1500);
    say(tips[Math.floor(Math.random() * tips.length)], 4200);
  }, [play, say]);

  /** "Follow me": for about 25 seconds he trots after the mouse pointer and stands next to it. */
  const followMe = useCallback(async () => {
    cancelTrip();
    mode.current = 'busy';
    const ep = epoch.current;
    say('Lead the way!', 1500);
    const until = Date.now() + 25_000;
    while (Date.now() < until && ep === epoch.current) {
      const e = await refreshEnv();
      const c = await api.petCursor().catch(() => null);
      if (!e || !c) break;
      // Stand just to the right of the pointer, feet on its level.
      const goal = clampToArea({ x: c[0] + 28 * e.scale - e.feetX * e.scale, y: c[1] - e.feetY * e.scale + 12 * e.scale }, e);
      const far = Math.hypot(goal.x - posRef.current.x, goal.y - posRef.current.y) > 260 * e.scale;
      if (Math.hypot(goal.x - posRef.current.x, goal.y - posRef.current.y) > 14 * e.scale) {
        if (!(await goTo(goal, far ? 'run' : 'walk'))) return;
      } else {
        await new Promise((r) => window.setTimeout(r, 350));
      }
    }
    if (ep !== epoch.current) return;
    play('cheer', 1400);
    say('That was fun!', 1800);
    mode.current = 'roam';
    nextWander.current = Date.now() + between(8_000, 16_000);
  }, [cancelTrip, goTo, play, say]);

  const quick = useCallback(
    async (id: string, quiet = false) => {
      setMenu(false);
      lastActive.current = Date.now();
      if (id === 'ram') {
        const n = await api.freeMemoryNow().catch(() => null);
        play('cheer', 1500);
        say(n === null ? 'Could not free memory right now.' : n > 5_000_000 ? `Freed ${(n / 1_048_576).toFixed(0)} MB!` : 'Memory is already tidy.', 2800);
      } else if (id === 'app') {
        await api.widgetOpenApp().catch(() => undefined);
      } else if (id === 'follow') {
        void followMe();
      } else if (id === 'dance') {
        play('music', 6500);
        say('Watch this!', 1800);
      } else if (id === 'nap') {
        play('sleep', 9000);
        say('Zzz... wake me with a poke.', 2200);
      } else if (id === 'ship') {
        void rideShip();
      } else if (id === 'wave') {
        play('wave', 2200);
        say('Hi hi hi!', 1600);
      } else if (id === 'home') {
        say('Heading home.', 1600);
        void goHome();
      } else if (id === 'help') {
        say('Say: open explorer, lock the pc, volume down, show my devices...', 5200);
      } else if (id.startsWith('page:')) {
        await api.agentPage(id.slice(5)).catch(() => undefined);
      } else {
        const r = await api.agentOpen(id).then(() => true).catch(() => false);
        if (!r) say('I could not do that.', 1800);
        else if (!quiet) say('Done!', 1600);
      }
    },
    [play, say, followMe, rideShip, goHome],
  );

  // "Talk": listen once (offline Windows speech) and do what was asked from the fixed list.
  const listening = useRef(false);
  const listen = useCallback(async () => {
    if (listening.current) return;
    listening.current = true;
    setMenu(false);
    lastActive.current = Date.now();
    play('wave', 1200);
    // Stay silent while the microphone is open, so he doesn't hear himself.
    const wasTalking = voice.current;
    voice.current = false;
    say("I'm listening...", 9500);
    try {
      const heard = await api.voiceListen(PHRASES);
      voice.current = wasTalking;
      const cmd = heard ? interpret(heard) : null;
      if (!cmd) {
        play('idle', 0);
        say("Sorry, I didn't catch that. Try again?", 3000);
      } else {
        say(cmd.reply, 2600);
        await quick(cmd.id, true);
      }
    } catch (e) {
      say(String(e).replace(/^Error: /, '').slice(0, 110) || "I can't use the microphone right now.", 5200);
    } finally {
      voice.current = wasTalking;
      listening.current = false;
    }
  }, [play, quick, say]);

  const wander = useCallback(async () => {
    if (!roam.current || still.current) return;
    const e = await refreshEnv();
    if (!e || mode.current === 'drag' || mode.current === 'busy') return;
    const ep = epoch.current;
    const away = !nearHome(e, posRef.current);
    const r = Math.random();
    if (away && r < 0.4) return void goHome();
    if (r < 0.3) {
      mode.current = 'roam';
      if (!(await goTo(randomSpot(e), 'walk'))) return;
    } else if (r < 0.45) {
      return void rideShip();
    } else if (r < 0.6) {
      mode.current = 'roam';
      say('Patrol time!', 1400);
      if (!(await goTo(randomSpot(e), 'dash'))) return;
    } else if (r < 0.72) {
      play('music', 4200);
      nextWander.current = Date.now() + between(12_000, 26_000);
      return;
    } else {
      play(r < 0.86 ? 'wave' : 'cheer', 1400);
      nextWander.current = Date.now() + between(14_000, 32_000);
      return;
    }
    if (ep !== epoch.current) return;
    mode.current = 'roam';
    setFlip(false);
    void api.petRestack();
    const t = Math.random();
    if (t < 0.4) {
      const ms = between(12_000, 22_000);
      play('sit', ms);
      nextWander.current = Date.now() + ms + 4000;
    } else {
      if (t < 0.7) play('wave', 1400);
      nextWander.current = Date.now() + between(9_000, 24_000);
    }
  }, [goHome, goTo, play, refreshEnv, rideShip, say]);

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
    const ep = ++epoch.current;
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
          if (ep !== epoch.current) {
            window.clearInterval(timer);
            return res();
          }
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
      if (ep !== epoch.current) return;
      play('cheer', 1400);
      say('Wheee!', 1600);
      await wait(1200);
    } else {
      play('sit', 6000);
    }
    if (ep !== epoch.current) return;
    const e2 = await refreshEnv();
    if (stay.current) {
      void api.petSavePos(posRef.current.x, posRef.current.y);
      mode.current = 'roam';
    } else if (e2 && nearHome(e2, posRef.current)) await goHome();
    else mode.current = 'roam';
    setBase((b) => (b === 'fly' ? 'idle' : b));
    void api.petRestack();
  }, [goHome, play, refreshEnv, say]);

  // Settings, theme and first placement.
  const loadSettings = useCallback(async () => {
    const s = await api.settings().catch(() => null);
    if (!s) return;
    setKind(s.pet_kind === 'mira' ? 'mira' : 'nex');
    kindRef.current = s.pet_kind === 'mira' ? 'mira' : 'nex';
    setLook(lookOf(s));
    voice.current = s.pet_voice;
    stay.current = s.pet_stay;
    menuOn.current = s.pet_menu;
    roam.current = s.pet_roam && !s.pet_stay;
    still.current = s.widget_animated === false;
    document.documentElement.dataset.still = String(still.current);
    applyTheme(s.theme, false);
  }, []);

  useEffect(() => {
    document.documentElement.classList.add('widget', 'pet');
    void (async () => {
      await loadSettings();
      await refreshEnv();
      const s0 = await api.settings().catch(() => null);
      if (s0?.pet_stay && s0.pet_x != null) mode.current = 'roam';
      else await goHome();
      play('wave', 1600);
      const h = new Date().getHours();
      say(`${h < 5 ? 'Up late?' : h < 12 ? 'Good morning!' : h < 18 ? 'Good afternoon!' : 'Good evening!'} Click me for shortcuts.`, 4200);
    })();
    const offs: Array<() => void> = [];
    let dead = false;
    const keep = (p: Promise<() => void>) => p.then((o) => (dead ? o() : offs.push(o)));
    keep(
      petListen((m) => {
        if (m.t === 'play') {
          lastActive.current = Date.now();
          if (m.state && mode.current !== 'drag') {
            if (m.state === 'scan' || m.state === 'clean') void startSweep(m.state);
            else if (sweepOn.current) void finishSweep();
            else play(m.state, m.ms ?? 0);
          }
          if (m.say) say(m.say, m.sayMs);
        } else if (m.t === 'errand') void errand(m);
        else if (m.t === 'home') void goHome();
        else if (m.t === 'cmd') void quick(m.id);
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
      if (idle && now >= nextChat.current && mode.current !== 'busy' && mode.current !== 'drag') {
        nextChat.current = now + between(9, 14) * 60_000;
        void chatter();
        return;
      }
      if (idle && !stay.current && now >= nextWander.current && (mode.current === 'home' || mode.current === 'roam')) {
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

  // Eyes follow the cursor, and the whole figure tilts a little toward it for a soft 3D feel.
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
      const dx = c((clientX - (b.left + b.width / 2)) / 140);
      const dy = c((clientY - (b.top + b.height * 0.3)) / 140);
      el.style.setProperty('--ex', String(flipRef.current ? -dx : dx));
      el.style.setProperty('--ey', String(dy));
      el.style.transform = `perspective(420px) rotateY(${(flipRef.current ? -dx : dx) * 9}deg) rotateX(${-dy * 5}deg)`;
    });
  };

  // Press and move more than a few pixels = pick him up with the native window drag.
  const down = useRef<{ x: number; y: number } | null>(null);
  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    wake();
    down.current = { x: e.clientX, y: e.clientY };
    window.clearTimeout(holdTimer.current);
    holdTimer.current = window.setTimeout(() => {
      if (!down.current || mode.current === 'drag' || mode.current === 'busy') return;
      down.current = null;
      play('cheer', 1600);
      say('Hehe, that tickles!', 1800);
    }, 700);
  };
  const onMove = async (e: React.PointerEvent) => {
    const d = down.current;
    if (!d || Math.hypot(e.clientX - d.x, e.clientY - d.y) < 5) return;
    down.current = null;
    window.clearTimeout(holdTimer.current);
    if (!isDesktop) return;
    cancelTrip();
    setMenu(false);
    setShip('off');
    setBoarded(false);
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
    window.clearTimeout(holdTimer.current);
    if (!down.current) return;
    down.current = null;
    if (mode.current === 'busy' || mode.current === 'drag') return;
    const now = Date.now();
    if (now - lastClick.current < 420) {
      lastClick.current = 0;
      pokes.current = [];
      window.clearTimeout(clickTimer.current);
      setMenu(false);
      void fall();
      return;
    }
    lastClick.current = now;
    window.clearTimeout(clickTimer.current);
    pokes.current = [...pokes.current.filter((t) => now - t < 6000), now];
    if (pokes.current.length >= 7) void huff();
    else if (pokes.current.length >= 4) void annoyed();
    else {
      play('wave', 1200);
      void petSend({ t: 'clicked' });
      // A single click opens the shortcuts, unless a second click turns it into a double-click.
      if (menuOn.current) clickTimer.current = window.setTimeout(() => { if (mode.current !== 'busy' && mode.current !== 'drag') setMenu((m) => !m); }, 440);
    }
  };

  const shown: BuddyState = walking === 'ship' ? 'sit' : walking === 'dash' ? 'super' : walking === 'run' ? 'run' : walking === 'walk' ? 'walk' : base;
  const onShip = ship !== 'off';

  return (
    <div className="relative h-full w-full overflow-hidden" onMouseMove={onMouse} onContextMenu={(e) => { e.preventDefault(); if (mode.current !== 'busy' && mode.current !== 'drag') void rideShip(); }}>
      {menu && !said && <QuickMenu onPick={(id) => void quick(id)} onTalk={() => void listen()} onClose={() => setMenu(false)} />}
      {said && (
        <div className="pet-bubble absolute left-1/2 top-1 z-30 w-max max-w-[170px] -translate-x-1/2 rounded-2xl rounded-bl-sm border border-line/25 bg-surface px-2.5 py-1.5 text-center text-[11px] leading-tight text-ink shadow-md">
          {said}
        </div>
      )}
      <div className="absolute inset-0" style={{ transform: tilt ? `rotate(${tilt}deg)` : undefined, transformOrigin: '50% 92%', transition: 'transform .3s ease-out' }}>
        {onShip && (
          <div className={`absolute bottom-[2px] left-1/2 -ml-[75px] z-10 ${ship === 'in' ? 'ship-in' : ship === 'out' ? 'ship-out' : 'ship-bob'}`} style={{ width: 150, height: 92 }}>
            <ShipHull />
          </div>
        )}
        <div
          className="absolute bottom-[4px] left-1/2 -ml-[72px] z-20 touch-none"
          style={{
            width: 144,
            height: 106,
            transformOrigin: '50% 70%',
            transform: `${flip ? 'scaleX(-1) ' : ''}${boarded ? 'translateY(-8px) scale(0.42)' : ''}` || undefined,
            transition: 'transform .45s cubic-bezier(.3,1.3,.5,1)',
          }}
          onPointerDown={onDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
        >
          <Buddy kind={kind} look={look} state={shown} paused={paused} onClick={() => undefined} svgRef={svgRef} moving={walking !== null} />
        </div>
        {onShip && (
          <div className={`pointer-events-none absolute bottom-[2px] left-1/2 -ml-[75px] z-30 ${ship === 'in' ? 'ship-in' : ship === 'out' ? 'ship-out' : 'ship-bob'}`} style={{ width: 150, height: 92 }}>
            <ShipGlass />
          </div>
        )}
      </div>
    </div>
  );
}

const MENUS: Array<Array<[string, string]>> = [
  [
    ['ram', 'Free RAM'],
    ['downloads', 'Downloads'],
    ['desktop', 'Desktop'],
    ['taskmgr', 'Tasks'],
    ['recyclebin', 'Bin'],
    ['app', 'NEXORA'],
  ],
  [
    ['calc', 'Calculator'],
    ['notepad', 'Notepad'],
    ['snip', 'Screenshot'],
    ['startup', 'Startup'],
    ['storage', 'Storage'],
    ['updates', 'Updates'],
  ],
  [
    ['follow', 'Follow me'],
    ['dance', 'Dance'],
    ['ship', 'Ship ride'],
    ['nap', 'Nap'],
    ['wave', 'Wave'],
    ['bluetooth', 'Bluetooth'],
  ],
];

/** The shortcut bubble above the buddy. Fixed list, six buttons, nothing else. */
function QuickMenu({ onPick, onTalk, onClose }: { onPick: (id: string) => void; onTalk: () => void; onClose: () => void }) {
  const [page, setPage] = useState(0);
  return (
    <div className="pet-bubble absolute left-1/2 top-1 z-30 w-[206px] -translate-x-1/2 rounded-2xl border border-line/25 bg-surface p-1.5 shadow-md" role="menu" aria-label="Buddy shortcuts">
      <div className="grid grid-cols-3 gap-1">
        {MENUS[page].map(([id, label]) => (
          <button key={id} role="menuitem" className="pet-chip" onClick={() => onPick(id)}>{label}</button>
        ))}
      </div>
      <div className="mt-1 grid grid-cols-3 gap-1">
        <button className="pet-chip" onClick={onTalk}>Talk</button>
        <button className="pet-chip opacity-80" onClick={() => setPage((p) => (p + 1) % MENUS.length)}>More {page + 1}/{MENUS.length}</button>
        <button className="pet-chip opacity-70" onClick={onClose}>Close</button>
      </div>
    </div>
  );
}
