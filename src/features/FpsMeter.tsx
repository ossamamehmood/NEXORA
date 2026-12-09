import { useEffect, useState } from 'react';
import { Activity, Gauge, Trash2 } from 'lucide-react';
import { api } from '../services/api';
import { notifyAway } from '../lib/notify';
import { useApp, usePoll } from '../lib/app-state';
import { useElevated } from '../lib/admin';
import { cx, relativeTime } from '../lib/format';
import { AdminButton } from '../components/AdminNotice';
import { Chip, Meter, Spinner } from '../components/ui';
import type { FpsMeasurement } from '../types';

const DELAY = 5;

function pct(a: number, b: number) {
  if (!b) return 0;
  return ((a - b) / b) * 100;
}

function Delta({ value, label }: { value: number; label: string }) {
  const up = value >= 0.5;
  const flat = Math.abs(value) < 0.5;
  return (
    <div className={cx('text-[13px]', flat ? 'text-ink-2' : up ? 'text-ok' : 'text-warn')}>
      <span className="num font-semibold">{flat ? '±0' : `${up ? '+' : ''}${value.toFixed(1)}%`}</span> {label}
    </div>
  );
}

function Column({ title, m, tone }: { title: string; m?: FpsMeasurement; tone: 'muted' | 'game' }) {
  return (
    <div className={cx('rounded-2xl border p-4', tone === 'game' ? 'border-magenta/35 bg-magenta/[0.06]' : 'border-fg/10 bg-shade/10')}>
      <div className="eyebrow">{title}</div>
      {m ? (
        <>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="num font-display text-[34px] font-semibold leading-none">{Math.round(m.stats.avg_fps)}</span>
            <span className="text-ink-2 text-[13px]">FPS average</span>
          </div>
          <div className="mt-3 grid grid-cols-2 gap-2 text-[13px]">
            <div><span className="num text-ink">{Math.round(m.stats.low1_fps)}</span> <span className="text-ink-3">1% low</span></div>
            <div><span className="num text-ink">{m.stats.hitches}</span> <span className="text-ink-3">hitches</span></div>
          </div>
          <div className="text-2xs text-ink-3 mt-2">{relativeTime(m.taken_at)} · {m.stats.seconds}s{m.preset ? ` · ${m.preset}` : ''}</div>
        </>
      ) : (
        <p className="text-[13px] text-ink-3 mt-2">Not measured yet.</p>
      )}
    </div>
  );
}

/** Real before-and-after numbers for Game Mode, recorded on this PC with PresentMon. */
export function FpsMeter({ gameModeOn }: { gameModeOn: boolean }) {
  const { toast } = useApp();
  const elevated = useElevated();
  const [list, setList] = useState<FpsMeasurement[] | null>(null);
  const [game] = usePoll(api.detectGame, 5000);
  const [seconds, setSeconds] = useState(30);
  const [phase, setPhase] = useState<'idle' | 'running'>('idle');
  const [started, setStarted] = useState(0);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    api.fpsMeasurements().then(setList).catch(() => setList([]));
  }, []);
  useEffect(() => {
    if (phase !== 'running') return;
    const t = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(t);
  }, [phase]);

  const measure = async () => {
    setPhase('running');
    setStarted(Date.now());
    setNow(Date.now());
    try {
      const m = await api.measureFps(DELAY, seconds);
      setList((l) => [m, ...(l ?? [])]);
      notifyAway('FPS measured', `${m.game}: ${Math.round(m.stats.avg_fps)} FPS average, ${Math.round(m.stats.low1_fps)} 1% low.`);
      toast(`${m.game}: ${Math.round(m.stats.avg_fps)} FPS average, ${Math.round(m.stats.low1_fps)} 1% low`);
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setPhase('idle');
    }
  };

  const latestGame = list?.[0]?.executable;
  const forGame = (list ?? []).filter((m) => m.executable === latestGame);
  const off = forGame.find((m) => !m.game_mode);
  const on = forGame.find((m) => m.game_mode);
  const elapsed = (now - started) / 1000;
  const counting = phase === 'running' && elapsed < DELAY;
  const progress = phase === 'running' ? Math.min(100, (Math.max(0, elapsed - DELAY) / seconds) * 100) : 0;

  return (
    <section className="panel p-6">
      <div className="flex items-start gap-4">
        <div className="size-11 rounded-lg grid place-items-center border hairline text-ink-2"><Gauge className="size-5" /></div>
        <div className="flex-1 min-w-0">
          <div className="font-display text-xl font-semibold tracking-[-0.01em]">Measured FPS</div>
          <p className="text-[13px] text-ink-2 mt-0.5 max-w-[70ch]">
            See what Game Mode does on your PC instead of taking anyone's word for it. Measure the same spot in your game with Game Mode off, then on. NEXORA uses Microsoft's open-source PresentMon, which reads Windows' own frame timings. Nothing is injected into the game, so it's safe with anti-cheat.
          </p>
        </div>
      </div>

      <div className="grid grid-cols-[1fr_1fr_220px] gap-4 mt-5">
        <Column title="Game Mode off" m={off} tone="muted" />
        <Column title="Game Mode on" m={on} tone="game" />
        <div className="rounded-2xl border border-fg/10 p-4 flex flex-col">
          <div className="eyebrow">Difference</div>
          {off && on ? (
            <div className="mt-2 space-y-1.5">
              <Delta value={pct(on.stats.avg_fps, off.stats.avg_fps)} label="average FPS" />
              <Delta value={pct(on.stats.low1_fps, off.stats.low1_fps)} label="1% lows" />
              <div className="text-[13px] text-ink-2"><span className="num font-semibold text-ink">{on.stats.hitches - off.stats.hitches >= 0 ? '+' : ''}{on.stats.hitches - off.stats.hitches}</span> hitches</div>
              <p className="text-2xs text-ink-3 pt-1">{on.game}. A few percent either way is normal run-to-run noise.</p>
            </div>
          ) : (
            <p className="text-[13px] text-ink-3 mt-2">Measure once with Game Mode off and once with it on to compare.</p>
          )}
        </div>
      </div>

      <div className="mt-5 flex items-center gap-3 flex-wrap">
        {!elevated ? (
          <>
            <AdminButton label="Restart as administrator to measure" />
            <span className="text-xs text-ink-3">Windows only lets frame timing tools run with administrator rights.</span>
          </>
        ) : phase === 'running' ? (
          <div className="flex-1 min-w-[260px]">
            <div className="flex items-center gap-2 text-[13px]">
              <Spinner className="size-3.5" />
              {counting ? `Switch to your game now. Recording starts in ${Math.ceil(DELAY - elapsed)}…` : `Recording ${game?.name ?? 'your game'}… ${Math.max(0, Math.ceil(seconds - (elapsed - DELAY)))}s left. Keep playing.`}
            </div>
            <Meter value={progress} tone="magenta" className="mt-2" />
          </div>
        ) : (
          <>
            <button className="btn-primary" onClick={measure} disabled={!game}>
              <Activity className="size-4" /> Measure {seconds}s
            </button>
            <div className="inline-flex p-1 rounded-full bg-shade/25 border border-fg/10 gap-1">
              {[30, 60].map((s) => (
                <button key={s} onClick={() => setSeconds(s)} className={cx('h-7 px-3 rounded-full text-xs', seconds === s ? 'bg-fg/15 text-ink' : 'text-ink-2 hover:text-ink')}>
                  {s}s
                </button>
              ))}
            </div>
            <span className="text-xs text-ink-3">
              {game ? `${game.name} is running. Game Mode is ${gameModeOn ? 'on' : 'off'}, so this counts as "${gameModeOn ? 'on' : 'off'}".` : 'Start your game first, then come back here.'}
            </span>
          </>
        )}
        {list && list.length > 0 && phase === 'idle' && (
          <button className="btn-ghost btn-sm ml-auto" onClick={async () => { await api.clearFps().catch(() => undefined); setList([]); }}>
            <Trash2 className="size-3.5" /> Clear results
          </button>
        )}
      </div>

      {list && list.length > 2 && (
        <ul className="mt-5 border-t hairline pt-3 grid grid-cols-2 gap-x-8 gap-y-1.5 text-[13px]">
          {list.slice(0, 8).map((m) => (
            <li key={m.id} className="flex items-center gap-2">
              <span className="truncate flex-1">{m.game}</span>
              {m.game_mode ? <Chip tone="game">on</Chip> : <Chip>off</Chip>}
              <span className="num w-20 text-right">{Math.round(m.stats.avg_fps)} fps</span>
              <span className="num w-20 text-right text-ink-3">{Math.round(m.stats.low1_fps)} low</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
