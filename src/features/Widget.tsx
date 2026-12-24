import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { ExternalLink, Gamepad2, Lock, Search, Sparkles, Unlock, X, Zap, Gauge, Trash2 } from 'lucide-react';
import { api, isDesktop, onGameModeChanged } from '../services/api';
import { applyTheme } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { Buddy, type BuddyState } from './Buddy';
import type { AppSettings, GamingModeState, PowerPlan, RecycleBinInfo } from '../types';

type Scan = { s: 'idle' } | { s: 'scanning' } | { s: 'found'; bytes: number; files: number } | { s: 'cleaning' };

const wait = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
const pctOf = (n: number, d: number) => (d > 0 ? Math.min(100, Math.max(0, (n / d) * 100)) : 0);

async function startDrag() {
  if (!isDesktop) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().startDragging();
}

/**
 * The desktop widget. It sits on the desktop behind your other windows, shows live
 * numbers, and gives one-tap Free RAM, Quick scan and clean, Game Mode, Recycle Bin
 * and power plan. Nex, the assistant on top, reacts to everything. It only polls
 * while visible, and the whole window goes away when Game Mode starts.
 */
export function Widget() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [cpu, setCpu] = useState(0);
  const [ram, setRam] = useState({ used: 0, total: 0 });
  const [disk, setDisk] = useState<[number, number]>([0, 0]);
  const [bin, setBin] = useState<RecycleBinInfo | null>(null);
  const [plans, setPlans] = useState<PowerPlan[]>([]);
  const [game, setGame] = useState<GamingModeState | null>(null);
  const [scan, setScan] = useState<Scan>({ s: 'idle' });
  const [busyRam, setBusyRam] = useState(false);
  const [locked, setLocked] = useState(false);
  const [buddy, setBuddy] = useState<BuddyState>('idle');
  const [said, setSaid] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [armBin, setArmBin] = useState(false);
  const [paused, setPaused] = useState(false);
  const lockedRef = useRef(false);
  lockedRef.current = locked;
  const buddyTimer = useRef<number>();
  const sayTimer = useRef<number>();
  const warned = useRef(false);

  const play = useCallback((s: BuddyState, ms = 0) => {
    window.clearTimeout(buddyTimer.current);
    setBuddy(s);
    if (ms > 0) buddyTimer.current = window.setTimeout(() => setBuddy('idle'), ms);
  }, []);
  const say = useCallback((text: string, ms = 3800) => {
    window.clearTimeout(sayTimer.current);
    setSaid(text);
    sayTimer.current = window.setTimeout(() => setSaid(null), ms);
  }, []);

  const loadSlow = useCallback(() => {
    api.widgetDiskSpace().then(setDisk).catch(() => undefined);
    api.recycleBin().then(setBin).catch(() => undefined);
    api.game().then(setGame).catch(() => undefined);
    api.powerPlans().then(setPlans).catch(() => undefined);
  }, []);

  useEffect(() => {
    document.documentElement.classList.add('widget');
    api.settings().then((s) => {
      setSettings(s);
      setLocked(s.widget_locked);
      applyTheme(s.theme, Boolean(s.lite_mode));
      document.documentElement.dataset.lite = String(Boolean(s.lite_mode || s.reduce_motion));
    }).catch(() => undefined);
    loadSlow();
    const hi = window.setTimeout(() => {
      play('wave', 1600);
      say("Hi, I'm Nex. Tap me for tips.", 3500);
    }, 500);
    return () => window.clearTimeout(hi);
  }, [loadSlow, play, say]);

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

  const emptyBin = async () => {
    if (!bin || bin.items === 0) return;
    if (!armBin) {
      setArmBin(true);
      say('Tap again to empty it for good.', 3500);
      window.setTimeout(() => setArmBin(false), 4000);
      return;
    }
    setArmBin(false);
    play('clean');
    try {
      const r = await api.runTask('empty_recycle_bin');
      setStatus(r.success ? 'Recycle Bin emptied' : r.message);
      say(r.success ? 'Bin emptied!' : "Couldn't empty it", 3000);
      api.recycleBin().then(setBin).catch(() => undefined);
      api.widgetDiskSpace().then(setDisk).catch(() => undefined);
    } catch {
      setStatus("Couldn't empty the Recycle Bin");
    }
    play('cheer', 1400);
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

  const tapBuddy = () => {
    const ramPct = pctOf(ram.used, ram.total);
    const tips = [
      ramPct >= 80 ? 'Memory is getting full. Free RAM helps.' : 'Memory looks healthy.',
      cpu >= 85 ? 'The processor is busy right now.' : 'Processor is calm.',
      disk[1] > 0 && pctOf(disk[0], disk[1]) < 10 ? 'Your drive is nearly full. Try Scan.' : 'Quick scan only touches safe junk.',
      'Cleaned files stay restorable.',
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
  const idleHint = ramPct >= 85 ? 'Memory is nearly full' : cpu >= 90 ? 'Processor is flat out' : 'Everything looks fine';

  return (
    <div className="h-full flex flex-col" style={{ width: '100%' }}>
      <svg width="0" height="0" className="absolute" aria-hidden>
        <defs>
          <linearGradient id="wg-ring" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor="#45e3f2" />
            <stop offset="1" stopColor="#9b7cff" />
          </linearGradient>
        </defs>
      </svg>

      <div className="relative z-10 flex justify-center h-[104px] shrink-0">
        <div className="relative" style={{ width: 180, height: 104 }}>
          <div className="absolute left-0 top-0">
            <Buddy state={buddy} paused={paused} onClick={tapBuddy} />
          </div>
        </div>
        {said && (
          <div className="absolute left-2 top-3 max-w-[92px] rounded-2xl rounded-br-sm border border-line/20 bg-surface px-2.5 py-1.5 text-[11px] leading-tight text-ink shadow-md">
            {said}
          </div>
        )}
      </div>

      <div className="relative -mt-0 mx-1 mb-1 flex-1 rounded-[22px] p-px" style={{ background: 'var(--brand)' }}>
        <div className="h-full rounded-[21px] flex flex-col" style={{ background: 'linear-gradient(165deg, rgb(var(--surface)), rgb(var(--canvas)) 70%)' }}>
          <div
            className={cx('flex items-center gap-1 pl-3.5 pr-2 h-9 shrink-0', !locked && 'cursor-move')}
            onMouseDown={(e) => {
              if (e.button === 0 && !lockedRef.current && !(e.target as HTMLElement).closest('button')) void startDrag();
            }}
          >
            <span className="size-1.5 rounded-full" style={{ background: 'rgb(var(--mint))' }} />
            <span className="font-display text-[12px] font-semibold tracking-[0.14em] flex-1">NEXORA</span>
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

          <div className="grid grid-cols-3 px-3 pt-0.5">
            <Ring pct={cpu} label="CPU" text={`${cpu}%`} />
            <Ring pct={ramPct} label="RAM" text={`${Math.round(ramPct)}%`} />
            <Ring pct={diskUsed} label="DISK" text={disk[0] ? bytes(disk[0], 0) : '…'} sub="free" />
          </div>

          <div className="h-[18px] mt-1 px-3 text-center text-[11px] text-ink-2 truncate">{status ?? idleHint}</div>

          <div className="flex items-end justify-center gap-5 pt-1.5">
            <Round label="Free RAM" busy={busyRam} onClick={freeRam} disabled={busyRam}>
              <Zap className="size-5" />
            </Round>
            {scan.s === 'found' ? (
              <Round label={`Clean ${bytes(scan.bytes)}`} big primary onClick={quickClean}>
                <Sparkles className="size-7" />
              </Round>
            ) : (
              <Round label={scan.s === 'cleaning' ? 'Cleaning' : scan.s === 'scanning' ? 'Scanning' : 'Quick scan'} big primary busy={scanning} onClick={quickScan} disabled={scanning}>
                <Search className="size-7" />
              </Round>
            )}
            <Round label={gameOn ? 'Game on' : 'Game Mode'} active={gameOn} onClick={toggleGame}>
              <Gamepad2 className="size-5" />
            </Round>
          </div>

          <div className="mt-auto grid grid-cols-2 gap-2 px-3 pb-3 pt-2.5">
            <Chip onClick={emptyBin} disabled={!bin || bin.items === 0} warn={armBin} title="Empty the Recycle Bin">
              <Trash2 className="size-3 shrink-0" />
              <span className="truncate">{armBin ? 'Tap to confirm' : bin && bin.items > 0 ? `Bin ${bytes(bin.bytes, 0)}` : 'Bin is empty'}</span>
            </Chip>
            <Chip onClick={cyclePlan} disabled={plans.length < 2} title="Switch power plan">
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
  const R = 24;
  const C = 2 * Math.PI * R;
  const p = Math.min(100, Math.max(0, pct));
  const tone = p >= 90 ? '#ff6680' : p >= 75 ? '#ffbe5c' : 'url(#wg-ring)';
  return (
    <div className="flex flex-col items-center">
      <div className="relative size-[62px]">
        <div
          className="absolute inset-[7px] rounded-full"
          style={{ background: 'radial-gradient(circle at 35% 28%, rgb(var(--raised)), rgb(var(--sunken)))', boxShadow: 'inset 0 2px 3px rgb(var(--fg) / .14), inset 0 -3px 5px rgb(var(--shade) / .4)' }}
        />
        <svg viewBox="0 0 62 62" className="absolute inset-0 -rotate-90">
          <circle cx="31" cy="31" r={R} fill="none" stroke="rgb(var(--fg) / .1)" strokeWidth="5" />
          <circle cx="31" cy="31" r={R} fill="none" stroke={tone} strokeWidth="5" strokeLinecap="round" strokeDasharray={C} strokeDashoffset={C * (1 - p / 100)} style={{ transition: 'stroke-dashoffset .6s ease' }} />
        </svg>
        <div className="absolute inset-0 grid place-items-center text-center leading-none">
          <div>
            <div className="num text-[12px] font-semibold">{text}</div>
            {sub && <div className="text-[8px] text-ink-3 mt-0.5">{sub}</div>}
          </div>
        </div>
      </div>
      <div className="font-mono text-[9px] tracking-[0.16em] text-ink-3 mt-0.5">{label}</div>
    </div>
  );
}

function Round({ children, label, onClick, big, primary, busy, active, disabled }: { children: ReactNode; label: string; onClick: () => void; big?: boolean; primary?: boolean; busy?: boolean; active?: boolean; disabled?: boolean }) {
  const size = big ? 68 : 50;
  return (
    <div className="flex flex-col items-center gap-1 w-[72px]">
      <button
        type="button"
        onClick={onClick}
        disabled={disabled}
        aria-label={label}
        className="relative grid place-items-center rounded-full text-white transition-transform active:scale-95 disabled:opacity-80"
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
            : '0 6px 12px -6px rgb(var(--shade) / .7), inset 0 1px 1px rgb(var(--fg) / .25), inset 0 -4px 6px rgb(var(--shade) / .3)',
          color: primary || active ? '#fff' : 'rgb(var(--ink))',
        }}
      >
        {busy && <span className="absolute -inset-[3px] rounded-full border-2 border-transparent animate-spin" style={{ borderTopColor: 'rgb(var(--mint))', borderRightColor: 'rgb(var(--mint) / .4)' }} />}
        {children}
      </button>
      <span className="text-[10px] text-ink-2 leading-none truncate max-w-full">{label}</span>
    </div>
  );
}

function Chip({ children, onClick, disabled, warn, title }: { children: ReactNode; onClick: () => void; disabled?: boolean; warn?: boolean; title: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={cx('flex items-center justify-center gap-1.5 h-7 rounded-full px-2.5 text-[11px] border transition-colors disabled:opacity-50', warn ? 'border-warn/60 text-warn bg-warn/10' : 'border-line/15 text-ink-2 hover:text-ink bg-fg/[0.06] hover:bg-fg/[0.12]')}
    >
      {children}
    </button>
  );
}
