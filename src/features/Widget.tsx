import { useCallback, useEffect, useRef, useState, type ReactNode, type Ref } from 'react';
import { ExternalLink, Gamepad2, Lock, Search, Sparkles, Unlock, X, Zap, Gauge, Mic } from 'lucide-react';
import { api, isDesktop, onGameModeChanged } from '../services/api';
import { applyTheme } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { petListen, petSend } from '../services/petbus';
import type { BuddyState } from './Buddy';
import { listenAndRun, runAgent } from '../lib/agentrun';
import type { AppSettings, GamingModeState, PowerPlan } from '../types';

type Scan = { s: 'idle' } | { s: 'scanning' } | { s: 'found'; bytes: number; files: number } | { s: 'cleaning' };

const wait = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
const pctOf = (n: number, d: number) => (d > 0 ? Math.min(100, Math.max(0, (n / d) * 100)) : 0);

let errandId = 0;

async function startDrag() {
  if (!isDesktop) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().startDragging();
}

/**
 * The desktop widget. It sits on the desktop behind your other windows, shows live
 * numbers, and gives one-tap Free RAM, Quick scan and clean, Game Mode, Recycle Bin
 * and power plan. The desktop buddy (its own little window) runs to the button you press and
 * reacts to everything. It only polls while visible, and the whole window goes away when Game Mode starts.
 */
/** The dock's glass look for the widget: a see-through tint driven by the one Transparency slider, with the
 *  light-on-dark ink of the dark themes so it reads on any wallpaper. */
function glassPanel(opacity: number): React.CSSProperties {
  const level = Math.min(1, Math.max(0, opacity / 100));
  const base = 0.12 + 0.34 * level;
  return {
    background: `radial-gradient(130% 55% at 18% 0%, rgba(255,255,255,.34), transparent 62%), radial-gradient(90% 50% at 100% 100%, rgba(150,170,255,.16), transparent 70%), linear-gradient(180deg, rgba(255,255,255,.17), rgba(150,160,230,.09) 45%, rgba(18,22,46,${base.toFixed(2)}))`,
    boxShadow: 'inset 0 1.5px 0 rgba(255,255,255,.8), inset 0 -1px 0 rgba(255,255,255,.24), inset 1px 0 0 rgba(255,255,255,.2), inset -1px 0 0 rgba(255,255,255,.2), inset 0 0 30px rgba(255,255,255,.1)',
    '--fg': '255 255 255',
    '--ink': '247 244 255',
    '--ink-2': '212 204 238',
    '--ink-3': '170 160 206',
    '--line': '255 255 255',
    '--panel': '255 255 255',
    color: '#fff',
  } as React.CSSProperties;
}

export function Widget() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [cpu, setCpu] = useState(0);
  const [ram, setRam] = useState({ used: 0, total: 0 });
  const [disk, setDisk] = useState<[number, number]>([0, 0]);
  const [plans, setPlans] = useState<PowerPlan[]>([]);
  const [game, setGame] = useState<GamingModeState | null>(null);
  const [scan, setScan] = useState<Scan>({ s: 'idle' });
  const [busyRam, setBusyRam] = useState(false);
  const [locked, setLocked] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [listening, setListening] = useState(false);
  // When the microphone is not available, a small box takes the same commands as text.
  const [typing, setTyping] = useState(false);
  const [typed, setTyped] = useState('');
  const [paused, setPaused] = useState(false);
  const [version, setVersion] = useState('');
  const [ripple, setRipple] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const trip = useRef(false);
  const tapBuddyRef = useRef<() => void>(() => undefined);
  const refRam = useRef<HTMLButtonElement>(null);
  const refScan = useRef<HTMLButtonElement>(null);
  const refGame = useRef<HTMLButtonElement>(null);
  const refSpeak = useRef<HTMLButtonElement>(null);
  const refPlan = useRef<HTMLButtonElement>(null);
  const lockedRef = useRef(false);
  lockedRef.current = locked;
  const warned = useRef(false);

  // The buddy lives in its own window; these just send it a mood and a line.
  const play = useCallback((state: BuddyState, ms = 0) => void petSend({ t: 'play', state, ms }), []);
  const say = useCallback((text: string, ms = 3800, aloud = false) => void petSend({ t: 'play', say: text, sayMs: ms, aloud }), []);

  const loadSlow = useCallback(() => {
    api.widgetDiskSpace().then(setDisk).catch(() => undefined);
    api.game().then(setGame).catch(() => undefined);
    api.powerPlans().then(setPlans).catch(() => undefined);
  }, []);

  useEffect(() => {
    document.documentElement.classList.add('widget');
    api.settings().then((s) => {
      setSettings(s);
      setLocked(s.widget_locked);
      applyTheme(s.theme, false);
      document.documentElement.dataset.still = String(s.widget_animated === false);
    }).catch(() => undefined);
    api.version().then(setVersion).catch(() => undefined);
    loadSlow();
  }, [loadSlow]);

  // Fresh numbers every 3 s, but only while the widget is actually visible.
  useEffect(() => {
    let tick = 0;
    const poll = () => {
      const hidden = document.visibilityState !== 'visible';
      setPaused(hidden);
      if (hidden) return;
      api.metrics().then((m) => {
        const c = Math.round(m.cpu_usage_pct);
        setCpu((p) => (p === c ? p : c));
        setRam((p) => (Math.abs(p.used - m.used_memory_bytes) < 5e7 && p.total === m.total_memory_bytes ? p : { used: m.used_memory_bytes, total: m.total_memory_bytes }));
        const pct = pctOf(m.used_memory_bytes, m.total_memory_bytes);
        if (pct >= 88 && !warned.current) {
          warned.current = true;
          say('Memory is nearly full. Want me to free some?', 5000);
          play('wave', 1200);
        } else if (pct < 80) warned.current = false;
      }).catch(() => undefined);
      if (++tick % 10 === 0) loadSlow();
    };
    poll();
    const id = window.setInterval(poll, 3000);
    document.addEventListener('visibilitychange', poll);
    return () => {
      window.clearInterval(id);
      document.removeEventListener('visibilitychange', poll);
    };
  }, [loadSlow, play, say]);

  // Game Mode started somewhere else (a game launched, or the tray menu): celebrate, then leave.
  useEffect(() => {
    let off: (() => void) | undefined;
    onGameModeChanged(async () => {
      const g = await api.game().catch(() => null);
      if (g?.is_enabled) {
        play('game');
        say('Game Mode is on. Good luck!', 1800);
        await wait(1500);
        api.widgetClose().catch(() => undefined);
      } else if (g) setGame(g);
    }).then((u) => (off = u));
    return () => off?.();
  }, [play, say]);

  // The buddy runs to the button you pressed, stomps it, and only then does the job runs.
  // If the buddy is off or animations are off, the job just runs right away.
  const via = async (el: HTMLElement | null, fn: () => void | Promise<unknown>) => {
    const root = rootRef.current;
    if (trip.current) return;
    trip.current = true;
    const live = el && root ? await api.settings().catch(() => null) : null;
    if (!el || !root || !live?.pet_on || document.documentElement.dataset.still === 'true') {
      void fn();
      window.setTimeout(() => (trip.current = false), 300);
      return;
    }
    const r = el.getBoundingClientRect();
    const rid = ++errandId;
    const pressed = new Promise<void>((res) => {
      let off: (() => void) | undefined;
      const done = () => {
        off?.();
        res();
      };
      void petListen((m) => {
        if (m.t === 'pressed' && m.rid === rid) done();
      }).then((u) => (off = u));
      window.setTimeout(done, 3500);
    });
    void petSend({ t: 'errand', rid, x: r.left, y: r.top, w: r.width, h: r.height });
    await pressed;
    setRipple(el.dataset.rid ?? null);
    window.setTimeout(() => setRipple(null), 600);
    void fn();
    window.setTimeout(() => (trip.current = false), 700);
  };

  // Tapping the buddy gets a tip from here, since only the widget knows the numbers.
  useEffect(() => {
    let off: (() => void) | undefined;
    void petListen((m) => {
      if (m.t === 'clicked') tapBuddyRef.current();
    }).then((u) => (off = u));
    return () => off?.();
  }, []);

  const freeRam = async () => {
    if (busyRam) return;
    setBusyRam(true);
    play('cheer');
    say('Freeing memory…', 3000);
    try {
      const n = await api.freeMemoryNow();
      const t = n > 5e6 ? `Freed ${bytes(n)} of RAM` : 'Memory was already tidy';
      setStatus(t);
      say(n > 5e6 ? `Freed ${bytes(n)}!` : 'Already tidy!', 3500);
      api.metrics().then((m) => setRam({ used: m.used_memory_bytes, total: m.total_memory_bytes })).catch(() => undefined);
    } catch {
      setStatus("Couldn't free memory");
    }
    setBusyRam(false);
    play('cheer', 1400);
  };

  const quickScan = async () => {
    setScan({ s: 'scanning' });
    setStatus(null);
    play('scan');
    say('Scanning for safe junk…', 6000);
    try {
      const [b, f] = await api.widgetQuickScan();
      play('idle');
      if (f > 0) {
        setScan({ s: 'found', bytes: b, files: f });
        setStatus(`${f.toLocaleString()} files, safe to clean`);
        say(`Found ${bytes(b)}. Ready to clean?`, 5000);
      } else {
        setScan({ s: 'idle' });
        setStatus('Nothing to clean right now');
        say('All clean already!', 3000);
        play('cheer', 1200);
      }
    } catch {
      setScan({ s: 'idle' });
      setStatus("Couldn't scan");
      play('idle');
    }
  };

  const quickClean = async () => {
    setScan({ s: 'cleaning' });
    play('clean');
    say('Cleaning up…', 8000);
    try {
      const [b, f] = await api.widgetQuickClean();
      setStatus(f > 0 ? `Freed ${bytes(b)}. Restorable for a while.` : 'Nothing to clean right now');
      say(f > 0 ? `Freed ${bytes(b)}!` : 'Nothing to clean', 4000);
      api.widgetDiskSpace().then(setDisk).catch(() => undefined);
    } catch {
      setStatus("Couldn't clean");
    }
    setScan({ s: 'idle' });
    play('cheer', 1800);
  };

  const toggleGame = async () => {
    if (game?.is_enabled) {
      setGame(await api.setGameMode(false, settings?.game_preset ?? 'Performance').catch(() => game));
      return;
    }
    play('game');
    say('Game Mode on. Good luck!', 1600);
    await wait(1200);
    try {
      const g = await api.setGameMode(true, settings?.game_preset ?? 'Performance');
      setGame(g);
      if (g.is_enabled) {
        await wait(400);
        api.widgetClose().catch(() => undefined);
        return;
      }
    } catch {
      setStatus("Couldn't start Game Mode");
    }
    play('idle');
  };

  // Speak: the microphone opens only now, listens once, and the agent does what was said.
  const speakNow = async () => {
    if (listening) return;
    setListening(true);
    play('wave', 1200);
    say("I'm listening. Tell me what to do.", 12000);
    try {
      const r = await listenAndRun();
      if (!r) {
        say("I didn't catch that. Press Speak and try again.", 3800);
      } else if (r.kind === 'buddy') {
        say(r.reply, 2600, true);
        void petSend({ t: 'cmd', id: r.cmd.id });
      } else {
        setStatus(`"${r.heard}"`);
        say(r.reply, 5200, true);
        play(r.ok ? 'cheer' : 'idle', 1400);
      }
    } catch (e) {
      say(String(e).replace(/^Error: /, '').slice(0, 150) || "I can't use the microphone right now.", 7000);
      setTyping(true);
    } finally {
      setListening(false);
    }
  };

  const sendTyped = async () => {
    const text = typed.trim();
    if (!text) return;
    setTyped('');
    const r = await runAgent(text).catch(() => null);
    if (!r) return say('Something went wrong. Try again.', 3000);
    if (r.kind === 'buddy') {
      say(r.reply, 2600);
      void petSend({ t: 'cmd', id: r.cmd.id });
    } else {
      setStatus(r.reply.slice(0, 60));
      say(r.reply, 5200);
      play(r.ok ? 'cheer' : 'idle', 1400);
    }
  };

  const cyclePlan = async () => {
    if (plans.length < 2) return;
    const i = plans.findIndex((p) => p.active);
    const next = plans[(i + 1) % plans.length];
    try {
      await api.setPowerPlan(next.guid);
      setPlans(plans.map((p) => ({ ...p, active: p.guid === next.guid })));
      say(`Power plan: ${next.name}`, 3000);
    } catch {
      setStatus("Couldn't change the power plan");
    }
  };

  tapBuddyRef.current = () => {
    const ramPct = pctOf(ram.used, ram.total);
    const tips = [
      ramPct >= 80 ? 'Memory is getting full. Free RAM helps.' : 'Memory looks healthy.',
      cpu >= 85 ? 'The processor is busy right now.' : 'Processor is calm.',
      disk[1] > 0 && pctOf(disk[0], disk[1]) < 10 ? 'Your drive is nearly full. Try Scan.' : 'Quick scan only touches safe junk.',
      'Cleaned files stay restorable.',
      'Try double-clicking me. I dare you.',
      'Right-click me for a spaceship ride.',
      'Shake me, and I get dizzy.',
      'Game Mode closes me so your game gets everything.',
    ];
    play(Math.random() < 0.5 ? 'wave' : 'cheer', 1500);
    say(tips[Math.floor(Math.random() * tips.length)], 4200);
  };

  const toggleLock = () => {
    const next = !locked;
    setLocked(next);
    api.widgetSetLocked(next).catch(() => undefined);
    say(next ? 'Locked in place.' : 'Drag me anywhere.', 2200);
  };

  const ramPct = pctOf(ram.used, ram.total);
  const diskUsed = disk[1] > 0 ? 100 - pctOf(disk[0], disk[1]) : 0;
  const plan = plans.find((p) => p.active);
  const gameOn = Boolean(game?.is_enabled);
  const scanning = scan.s === 'scanning' || scan.s === 'cleaning';
  const statusTone = ramPct >= 90 || cpu >= 95 ? '#ff6680' : ramPct >= 75 || cpu >= 85 ? '#ffbe5c' : '#45e3f2';
  const idleHint = ramPct >= 85 ? 'Memory is nearly full' : cpu >= 90 ? 'Processor is flat out' : 'Everything looks fine';

  return (
    <div ref={rootRef} className={cx('relative h-full flex flex-col', paused && 'w-paused')} style={{ width: '100%' }}>
      <svg width="0" height="0" className="absolute" aria-hidden>
        <defs>
          <linearGradient id="wg-ring" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor="#45e3f2" />
            <stop offset="1" stopColor="#9b7cff" />
          </linearGradient>
        </defs>
      </svg>

      <div className="relative mx-1 my-1 flex-1 rounded-[22px] p-px" style={{ background: 'linear-gradient(160deg, rgba(255,255,255,.7), rgba(255,255,255,.14) 40%, rgba(180,150,255,.4))', boxShadow: '0 14px 38px rgba(0,0,0,.36)' }}>
        <div className="relative h-full rounded-[21px] flex flex-col overflow-hidden" style={glassPanel(settings?.bar_opacity ?? 55)}>
          {/* static backdrop: soft aurora in the theme colours, a faint grid and a top sheen. No animation. */}
          <div
            className="pointer-events-none absolute inset-0 opacity-25"
            style={{
              background:
                'radial-gradient(120% 70% at 0% 0%, rgb(var(--magenta) / .34), transparent 56%), radial-gradient(90% 70% at 100% 10%, rgb(var(--indigo) / .3), transparent 60%), radial-gradient(110% 80% at 100% 100%, rgb(var(--mint) / .28), transparent 58%), radial-gradient(70% 50% at 0% 100%, rgb(var(--indigo) / .22), transparent 60%)',
            }}
          />
          <div
            className="pointer-events-none absolute inset-0 opacity-[0.06]"
            style={{
              backgroundImage: 'linear-gradient(rgb(var(--fg)) 1px, transparent 1px), linear-gradient(90deg, rgb(var(--fg)) 1px, transparent 1px)',
              backgroundSize: '14px 14px',
              WebkitMaskImage: 'radial-gradient(circle at 50% 45%, #000, transparent 78%)',
              maskImage: 'radial-gradient(circle at 50% 45%, #000, transparent 78%)',
            }}
          />
          <div className="pointer-events-none absolute inset-x-3 top-0 h-px" style={{ background: 'linear-gradient(90deg, transparent, rgb(255 255 255 / .55), transparent)' }} />

          <div
            className={cx('relative flex items-center gap-1 pl-3 pr-1.5 h-7 shrink-0 border-b border-line/10', !locked && 'cursor-move')}
            onMouseDown={(e) => {
              if (e.button === 0 && !lockedRef.current && !(e.target as HTMLElement).closest('button')) void startDrag();
            }}
          >
            <span className="size-1.5 rounded-full" style={{ background: 'rgb(var(--mint))', boxShadow: '0 0 6px rgb(var(--mint))' }} />
            <span className="font-display text-[11px] font-semibold tracking-[0.16em] flex-1" title={version ? `NEXORA ${version}` : 'NEXORA'}>NEXORA</span>
            <IconBtn label={locked ? 'Unlock so you can move it' : 'Lock it where it is'} onClick={toggleLock}>
              {locked ? <Lock className="size-3" /> : <Unlock className="size-3" />}
            </IconBtn>
            <IconBtn label="Open NEXORA" onClick={() => api.widgetOpenApp()}>
              <ExternalLink className="size-3" />
            </IconBtn>
            <IconBtn label="Close the widget" onClick={() => api.widgetClose()}>
              <X className="size-3" />
            </IconBtn>
          </div>

          <div className="relative mx-2 mt-1.5 grid grid-cols-3 rounded-2xl border border-line/10 bg-fg/[0.045] px-0.5 py-1" style={{ boxShadow: 'inset 0 1px 0 rgb(255 255 255 / .08)' }}>
            <Ring pct={cpu} label="CPU" text={`${cpu}%`} />
            <Ring pct={ramPct} label="RAM" text={`${Math.round(ramPct)}%`} />
            <Ring pct={diskUsed} label="DISK" text={disk[0] ? bytes(disk[0], 0) : '…'} sub="free" />
          </div>

          {typing ? (
            <form
              className="relative mx-2 mt-1 flex h-[22px] items-center gap-1 rounded-full border border-line/20 bg-fg/[0.08] pl-2.5 pr-1"
              onSubmit={(e) => {
                e.preventDefault();
                void sendTyped();
              }}
            >
              <input
                autoFocus
                value={typed}
                onChange={(e) => setTyped(e.target.value)}
                onKeyDown={(e) => e.key === 'Escape' && setTyping(false)}
                placeholder="Type: open chrome..."
                aria-label="Type a command for the agent"
                className="min-w-0 flex-1 bg-transparent text-[10.5px] text-ink outline-none placeholder:text-ink-3"
              />
              <button
                type="button"
                title="Windows voice typing (Win+H): say it and it is typed here"
                onClick={(e) => {
                  (e.currentTarget.parentElement?.querySelector('input') as HTMLInputElement | null)?.focus();
                  window.setTimeout(() => void api.voiceTyping().catch(() => undefined), 120);
                }}
                className="shrink-0 rounded-full px-1 text-ink-2 hover:text-ink"
              >
                <Mic className="size-3" />
              </button>
              <button type="submit" className="shrink-0 rounded-full px-1.5 text-[10px] text-accent hover:text-ink">Go</button>
            </form>
          ) : (
          <div className="relative mx-auto mt-1 flex h-[18px] max-w-[176px] items-center gap-1.5 rounded-full border border-line/15 bg-fg/[0.05] px-2.5 text-[10px] text-ink-2">
              <span className="size-1.5 shrink-0 rounded-full" style={{ background: statusTone, boxShadow: `0 0 6px ${statusTone}` }} />
              <span className="truncate">{status ?? idleHint}</span>
            </div>
          )}

          <div className="relative flex items-end justify-center gap-1 pt-1.5">
            <Round rid="ram" btnRef={refRam} ripple={ripple} label="Free RAM" busy={busyRam} onClick={() => via(refRam.current, freeRam)} disabled={busyRam}>
              <Zap className="size-3.5" />
            </Round>
            {scan.s === 'found' ? (
              <Round rid="scan" btnRef={refScan} ripple={ripple} label={`Clean ${bytes(scan.bytes)}`} big primary onClick={() => via(refScan.current, quickClean)}>
                <Sparkles className="size-5" />
              </Round>
            ) : (
              <Round rid="scan" btnRef={refScan} ripple={ripple} label={scan.s === 'cleaning' ? 'Cleaning' : scan.s === 'scanning' ? 'Scanning' : 'Quick scan'} big primary busy={scanning} onClick={() => via(refScan.current, quickScan)} disabled={scanning}>
                <Search className="size-5" />
              </Round>
            )}
            <Round rid="game" btnRef={refGame} ripple={ripple} label={gameOn ? 'Game on' : 'Game Mode'} active={gameOn} onClick={() => via(refGame.current, toggleGame)}>
              <Gamepad2 className="size-3.5" />
            </Round>
          </div>

          <div className="relative mt-auto grid grid-cols-2 gap-1.5 px-2 pb-2 pt-1.5">
            <Chip btnRef={refSpeak} onClick={() => via(refSpeak.current, speakNow)} disabled={listening} warn={listening} title="Press, then say what you want: open Chrome, open Notepad and write hello...">
              <Mic className="size-3 shrink-0" />
              <span className="truncate">{listening ? 'Listening...' : 'Speak'}</span>
            </Chip>
            <Chip btnRef={refPlan} onClick={() => via(refPlan.current, cyclePlan)} disabled={plans.length < 2} title="Switch power plan">
              <Gauge className="size-3 shrink-0" />
              <span className="truncate">{plan ? plan.name : 'Power plan'}</span>
            </Chip>
          </div>
        </div>
      </div>
    </div>
  );
}

function IconBtn({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" title={label} aria-label={label} onClick={onClick} className="grid place-items-center size-6 rounded-full text-ink-2 hover:text-ink hover:bg-fg/[0.12] transition-colors">
      {children}
    </button>
  );
}

function Ring({ pct, label, text, sub }: { pct: number; label: string; text: string; sub?: string }) {
  const R = 23;
  const C = 2 * Math.PI * R;
  const p = Math.min(100, Math.max(0, pct));
  const tone = p >= 90 ? '#ff6680' : p >= 75 ? '#ffbe5c' : 'url(#wg-ring)';
  const halo = p >= 90 ? '#ff6680' : p >= 75 ? '#ffbe5c' : '#9b7cff';
  const off = C * (1 - p / 100);
  return (
    <div className="flex flex-col items-center">
      <div className="relative size-[48px]">
        <div
          className="absolute inset-[6px] rounded-full"
          style={{ background: 'radial-gradient(circle at 35% 28%, rgb(var(--raised)), rgb(var(--sunken)))', boxShadow: 'inset 0 2px 3px rgb(var(--fg) / .16), inset 0 -3px 5px rgb(var(--shade) / .45), 0 0 0 1px rgb(var(--line) / .12)' }}
        />
        <svg viewBox="0 0 64 64" className="absolute inset-0 -rotate-90">
          {/* tick marks, a faint halo, the track and the value */}
          <circle cx="32" cy="32" r="29.5" fill="none" stroke="rgb(var(--fg) / .28)" strokeWidth="2" strokeDasharray="1 5.1" />
          <circle cx="32" cy="32" r={R} fill="none" stroke="rgb(var(--fg) / .09)" strokeWidth="5" />
          <circle cx="32" cy="32" r={R} fill="none" stroke={halo} strokeOpacity="0.2" strokeWidth="9" strokeLinecap="round" strokeDasharray={C} strokeDashoffset={off} style={{ transition: 'stroke-dashoffset .6s ease' }} />
          <circle cx="32" cy="32" r={R} fill="none" stroke={tone} strokeWidth="5" strokeLinecap="round" strokeDasharray={C} strokeDashoffset={off} style={{ transition: 'stroke-dashoffset .6s ease' }} />
        </svg>
        <div className="absolute inset-0 grid place-items-center text-center leading-none">
          <div>
            <div className="num text-[10px] font-semibold">{text}</div>
            {sub && <div className="text-[7px] text-ink-3 mt-px">{sub}</div>}
          </div>
        </div>
      </div>
      <div className="font-mono text-[8px] tracking-[0.2em] text-ink-3 mt-0.5">{label}</div>
    </div>
  );
}

function Round({ children, label, onClick, big, primary, busy, active, disabled, rid, btnRef, ripple }: { children: ReactNode; label: string; onClick: () => void; big?: boolean; primary?: boolean; busy?: boolean; active?: boolean; disabled?: boolean; rid: string; btnRef: Ref<HTMLButtonElement>; ripple: string | null }) {
  const size = big ? 50 : 37;
  return (
    <div className="flex flex-col items-center gap-0.5 w-[58px]">
      <div className="relative" style={{ width: size, height: size }}>
        {primary && !busy && <span className="w-ring-slow absolute -inset-[4px] rounded-full border border-transparent" style={{ borderTopColor: 'rgb(var(--mint) / .7)', borderRightColor: 'rgb(var(--magenta) / .45)' }} />}
        {ripple === rid && <span className="w-ripple absolute inset-0 rounded-full" style={{ background: 'rgb(var(--mint) / .45)' }} />}
        <button
          ref={btnRef}
          data-rid={rid}
          type="button"
          onClick={onClick}
          disabled={disabled}
          aria-label={label}
          className="relative grid place-items-center rounded-full transition-transform active:scale-95 disabled:opacity-80"
          style={{
            width: size,
            height: size,
            background: primary
              ? 'var(--brand)'
              : active
                ? 'linear-gradient(135deg, rgb(var(--m-game)), rgb(var(--indigo)))'
                : 'radial-gradient(circle at 35% 28%, rgb(var(--raised)), rgb(var(--surface)) 75%)',
            boxShadow: primary
              ? '0 8px 18px -8px rgb(var(--magenta) / .85), inset 0 2px 2px rgb(255 255 255 / .4), inset 0 -5px 8px rgb(0 0 0 / .25)'
              : '0 6px 12px -6px rgb(var(--shade) / .7), inset 0 1px 1px rgb(var(--fg) / .25), inset 0 -4px 6px rgb(var(--shade) / .3), 0 0 0 1px rgb(var(--line) / .14)',
            color: primary || active ? '#fff' : 'rgb(var(--ink))',
          }}
        >
          {/* glass highlight */}
          <span className="pointer-events-none absolute left-[18%] top-[8%] h-[34%] w-[64%] rounded-full" style={{ background: 'linear-gradient(180deg, rgb(255 255 255 / .32), transparent)' }} />
          {busy && <span className="absolute -inset-[3px] rounded-full border-2 border-transparent animate-spin" style={{ borderTopColor: 'rgb(var(--mint))', borderRightColor: 'rgb(var(--mint) / .4)' }} />}
          <span className="relative">{children}</span>
        </button>
      </div>
      <span className="text-[9.5px] text-ink-2 leading-none truncate max-w-full">{label}</span>
    </div>
  );
}

function Chip({ children, onClick, disabled, warn, title, btnRef }: { children: ReactNode; onClick: () => void; disabled?: boolean; warn?: boolean; title: string; btnRef: Ref<HTMLButtonElement> }) {
  return (
    <button
      ref={btnRef}
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={cx('flex items-center justify-center gap-1.5 h-6 rounded-full px-2 text-[10.5px] border transition-colors disabled:opacity-50', warn ? 'border-warn/60 text-warn bg-warn/10' : 'border-line/15 text-ink-2 hover:text-ink bg-fg/[0.06] hover:bg-fg/[0.12]')}
    >
      {children}
    </button>
  );
}
