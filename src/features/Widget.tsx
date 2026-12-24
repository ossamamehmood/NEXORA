import { useCallback, useEffect, useRef, useState } from 'react';
import { ExternalLink, Gamepad2, Lock, Pin, PinOff, Sparkles, Unlock, X, Zap } from 'lucide-react';
import { api, isDesktop } from '../services/api';
import { applyTheme } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { Meter, Spinner } from '../components/ui';
import type { AppSettings, GamingModeState, RealtimeMetrics } from '../types';

type Scan = { state: 'idle' } | { state: 'scanning' } | { state: 'found'; bytes: number; files: number } | { state: 'cleaning' } | { state: 'done'; text: string };

async function startDrag() {
  if (!isDesktop) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().startDragging();
}

const tone = (v: number) => (v >= 90 ? 'bad' : v >= 75 ? 'warn' : 'mint') as 'bad' | 'warn' | 'mint';

/**
 * The desktop widget: live numbers, memory freeing, a quick junk scan and clean, and
 * a Game Mode switch. It only asks for fresh numbers while it is on screen.
 */
export function Widget() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [m, setM] = useState<RealtimeMetrics | null>(null);
  const [free, setFree] = useState<number | null>(null);
  const [game, setGame] = useState<GamingModeState | null>(null);
  const [scan, setScan] = useState<Scan>({ state: 'idle' });
  const [ram, setRam] = useState<{ busy: boolean; text: string | null }>({ busy: false, text: null });
  const [pinned, setPinned] = useState(true);
  const [locked, setLocked] = useState(false);
  const lockedRef = useRef(false);
  lockedRef.current = locked;

  useEffect(() => {
    document.documentElement.classList.add('widget');
    api.settings().then((s) => {
      setSettings(s);
      setPinned(s.widget_on_top);
      setLocked(s.widget_locked);
      applyTheme(s.theme, false);
    }).catch(() => undefined);
    api.game().then(setGame).catch(() => undefined);
  }, []);

  // Fresh numbers every 2 s, but only while the widget is actually visible.
  useEffect(() => {
    let tick = 0;
    const poll = () => {
      if (document.visibilityState !== 'visible') return;
      api.metrics().then(setM).catch(() => undefined);
      if (tick++ % 15 === 0) {
        api.systemDriveFree().then(setFree).catch(() => undefined);
        api.game().then(setGame).catch(() => undefined);
      }
    };
    poll();
    const id = window.setInterval(poll, 2000);
    document.addEventListener('visibilitychange', poll);
    return () => {
      window.clearInterval(id);
      document.removeEventListener('visibilitychange', poll);
    };
  }, []);

  const ramPct = m ? (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100 : 0;
  const cpu = m?.cpu_usage_pct ?? 0;

  const freeRam = async () => {
    setRam({ busy: true, text: null });
    try {
      const n = await api.freeMemoryNow();
      setRam({ busy: false, text: n > 0 ? `Freed ${bytes(n)}` : 'Memory was already tidy' });
      api.metrics().then(setM).catch(() => undefined);
    } catch {
      setRam({ busy: false, text: "Couldn't free memory" });
    }
  };

  const quickScan = async () => {
    setScan({ state: 'scanning' });
    try {
      const [b, f] = await api.widgetQuickScan();
      setScan(f > 0 ? { state: 'found', bytes: b, files: f } : { state: 'done', text: 'Nothing to clean right now' });
    } catch {
      setScan({ state: 'done', text: "Couldn't scan" });
    }
  };

  const quickClean = async () => {
    setScan({ state: 'cleaning' });
    try {
      const [b, f] = await api.widgetQuickClean();
      setScan({ state: 'done', text: f > 0 ? `Freed ${bytes(b)} from ${f.toLocaleString()} files` : 'Nothing to clean right now' });
      api.systemDriveFree().then(setFree).catch(() => undefined);
    } catch {
      setScan({ state: 'done', text: "Couldn't clean" });
    }
  };

  const toggleGame = async () => {
    try {
      setGame(await api.setGameMode(!game?.is_enabled, settings?.game_preset ?? 'Performance'));
    } catch {
      api.game().then(setGame).catch(() => undefined);
    }
  };

  const togglePin = useCallback(() => {
    const next = !pinned;
    setPinned(next);
    api.widgetSetPinned(next).catch(() => undefined);
  }, [pinned]);
  const toggleLock = useCallback(() => {
    const next = !locked;
    setLocked(next);
    api.widgetSetLocked(next).catch(() => undefined);
  }, [locked]);

  const hint =
    ramPct >= 85 ? 'Memory is nearly full. Free some now?' : cpu >= 90 ? 'The processor is flat out right now.' : free !== null && free < 10e9 ? 'Your disk is getting full. Run a quick scan.' : 'Everything looks fine.';

  return (
    <div className="h-full p-1.5">
      <div className="h-full rounded-2xl panel flex flex-col overflow-hidden shadow-xl">
        <div
          className={cx('flex items-center gap-2 px-3.5 py-2.5 border-b hairline', !locked && 'cursor-move')}
          onMouseDown={(e) => {
            if (e.button === 0 && !lockedRef.current && !(e.target as HTMLElement).closest('button')) void startDrag();
          }}
        >
          <span className="size-2 rounded-full bg-mint" />
          <span className="font-display text-sm font-semibold tracking-wide flex-1">NEXORA</span>
          <button className="btn-ghost btn-sm !px-1.5" onClick={togglePin} title={pinned ? 'Stop keeping it on top' : 'Keep it on top of other windows'} aria-label="Keep on top">
            {pinned ? <Pin className="size-3.5" /> : <PinOff className="size-3.5" />}
          </button>
          <button className="btn-ghost btn-sm !px-1.5" onClick={toggleLock} title={locked ? 'Unlock so you can move it' : 'Lock it where it is'} aria-label="Lock position">
            {locked ? <Lock className="size-3.5" /> : <Unlock className="size-3.5" />}
          </button>
          <button className="btn-ghost btn-sm !px-1.5" onClick={() => api.widgetOpenApp()} title="Open NEXORA" aria-label="Open NEXORA">
            <ExternalLink className="size-3.5" />
          </button>
          <button className="btn-ghost btn-sm !px-1.5" onClick={() => api.widgetClose()} title="Close the widget" aria-label="Close widget">
            <X className="size-3.5" />
          </button>
        </div>

        <div className="px-3.5 pt-3 space-y-2.5">
          <Row label="Processor" value={`${Math.round(cpu)}%`} pct={cpu} />
          <Row label="Memory" value={m ? `${bytes(m.used_memory_bytes)} of ${bytes(m.total_memory_bytes, 0)}` : '…'} pct={ramPct} />
          <Row label="Disk free" value={free === null ? '…' : bytes(free, 0)} pct={null} />
          <p className="text-xs text-ink-2 pt-0.5">{hint}</p>
        </div>

        <div className="px-3.5 pt-3 grid grid-cols-2 gap-2">
          <button className="btn-ghost btn-sm justify-center" onClick={freeRam} disabled={ram.busy}>
            {ram.busy ? <Spinner className="size-3.5" /> : <Zap className="size-3.5" />} Free RAM
          </button>
          {scan.state === 'found' ? (
            <button className="btn-primary btn-sm justify-center" onClick={quickClean}>
              <Sparkles className="size-3.5" /> Clean {bytes(scan.bytes)}
            </button>
          ) : (
            <button className="btn-ghost btn-sm justify-center" onClick={quickScan} disabled={scan.state === 'scanning' || scan.state === 'cleaning'}>
              {scan.state === 'scanning' || scan.state === 'cleaning' ? <Spinner className="size-3.5" /> : <Sparkles className="size-3.5" />}
              {scan.state === 'cleaning' ? 'Cleaning' : scan.state === 'scanning' ? 'Scanning' : 'Quick scan'}
            </button>
          )}
        </div>
        <div className="px-3.5 pt-2 min-h-[2.6rem] text-xs text-ink-2 space-y-0.5">
          {ram.text && <p>{ram.text}</p>}
          {scan.state === 'found' && <p>Found {bytes(scan.bytes)} of safe junk in {scan.files.toLocaleString()} files.</p>}
          {scan.state === 'done' && <p>{scan.text}</p>}
          {(scan.state === 'found' || scan.state === 'done') && scan.state !== 'done' && <p className="text-ink-3">Cleaned files stay restorable.</p>}
        </div>

        <div className="mt-auto flex items-center gap-2.5 px-3.5 py-3 border-t hairline">
          <Gamepad2 className="size-4 text-ink-2" />
          <div className="flex-1 min-w-0">
            <div className="text-[13px] font-medium">Game Mode</div>
            <div className="text-2xs text-ink-3 truncate">{game?.is_enabled ? (game.active_game ? `On for ${game.active_game.name}` : 'On') : 'Off'}</div>
          </div>
          <button
            role="switch"
            aria-checked={!!game?.is_enabled}
            aria-label="Game Mode"
            onClick={toggleGame}
            className={cx('relative h-5 w-9 rounded-full transition-colors', game?.is_enabled ? 'bg-mint' : 'bg-fg/20')}
          >
            <span className={cx('absolute top-0.5 size-4 rounded-full bg-white transition-all', game?.is_enabled ? 'left-[18px]' : 'left-0.5')} />
          </button>
        </div>
      </div>
    </div>
  );
}

function Row({ label, value, pct }: { label: string; value: string; pct: number | null }) {
  return (
    <div>
      <div className="flex items-baseline justify-between text-[13px]">
        <span className="text-ink-2">{label}</span>
        <span className="num font-medium">{value}</span>
      </div>
      {pct !== null && <Meter value={pct} tone={tone(pct)} className="mt-1" />}
    </div>
  );
}
