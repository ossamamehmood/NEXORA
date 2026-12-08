import { useEffect, useRef, useState } from 'react';
import { ArrowRight, Gamepad2, HardDrive, ShieldCheck, Sparkles, TriangleAlert } from 'lucide-react';
import { api } from '../services/api';
import { useApp, usePoll } from '../lib/app-state';
import { bytes, duration, pct } from '../lib/format';
import { Dot, Meter, Ring } from '../components/ui';
import { requestAutoScan } from './Cleaner';
import type { DiagnosticCheckResult, SystemOverview } from '../types';

function Sparkline({ values, max = 100 }: { values: number[]; max?: number }) {
  const w = 320;
  const h = 64;
  if (values.length < 2) return <div style={{ height: h }} />;
  const step = w / (values.length - 1);
  const pts = values.map((v, i) => `${(i * step).toFixed(1)},${(h - (Math.min(max, v) / max) * (h - 4) - 2).toFixed(1)}`).join(' ');
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="w-full" style={{ height: h }} preserveAspectRatio="none" aria-hidden>
      <defs>
        <linearGradient id="spark-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="rgb(var(--mint))" stopOpacity="0.25" />
          <stop offset="1" stopColor="rgb(var(--mint))" stopOpacity="0" />
        </linearGradient>
      </defs>
      <polygon points={`0,${h} ${pts} ${w},${h}`} fill="url(#spark-fill)" />
      <polyline points={pts} fill="none" stroke="rgb(var(--mint))" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

export function HomeView() {
  const { go } = useApp();
  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [checks, setChecks] = useState<DiagnosticCheckResult[] | null>(null);
  const [m] = usePoll(api.metrics, 1500);
  const [game] = usePoll(api.game, 4000);
  const history = useRef<number[]>([]);
  const [, force] = useState(0);

  useEffect(() => {
    api.overview().then(setOverview).catch(() => undefined);
    api.diagnostics().then(setChecks).catch(() => setChecks([]));
  }, []);

  useEffect(() => {
    if (!m) return;
    history.current = [...history.current.slice(-59), m.cpu_usage_pct];
    force((x) => x + 1);
  }, [m]);

  const warnings = checks?.filter((c) => c.status === 'Warning') ?? [];
  const sys = overview?.drives.find((d) => d.mount_point.toUpperCase().startsWith('C')) ?? overview?.drives[0];
  const sysUsed = sys ? ((sys.total_bytes - sys.available_bytes) / Math.max(1, sys.total_bytes)) * 100 : 0;
  const passed = checks ? checks.filter((c) => c.status !== 'Warning').length : 0;
  const score = checks && checks.length ? (passed / checks.length) * 100 : 0;

  return (
    <div className="space-y-5 animate-fade-up">
      {/* Hero row: care core + live load */}
      <section className="panel relative overflow-hidden grid grid-cols-[1.25fr_1fr]">
        <div className="absolute inset-0 grid-texture opacity-60 pointer-events-none" />
        <div className="relative p-7 flex items-center gap-8">
          <div className="relative">
            <div className="absolute -inset-3 rounded-full brand-gradient opacity-25 blur-2xl" aria-hidden />
            <Ring value={score} size={148} stroke={9} tone={warnings.length ? 'warn' : 'mint'}>
              <div>
                <div className="num text-[34px] font-medium leading-none">{checks ? `${passed}/${checks.length}` : '—'}</div>
                <div className="eyebrow mt-1.5">checks ok</div>
              </div>
            </Ring>
          </div>
          <div className="min-w-0">
            <div className="eyebrow mb-2">{overview ? `${overview.computer_name} · ${overview.os_name} ${overview.os_version}` : 'Reading your PC'}</div>
            <h1 className="font-display text-[28px] leading-[1.1] tracking-[-0.02em] font-semibold">
              {warnings.length === 0 && checks ? 'Your PC is in good shape.' : warnings.length ? (warnings.length === 1 ? '1 thing needs attention.' : `${warnings.length} things need attention.`) : 'Checking your PC…'}
            </h1>
            <p className="text-ink-2 mt-2 max-w-[46ch]">
              Smart Care scans junk in about a minute. You see every file before anything moves, and it all goes to a quarantine you can restore from.
            </p>
            <div className="flex gap-2 mt-5">
              <button
                className="btn h-10 px-4 text-[#07080d] font-semibold brand-gradient hover:brightness-110"
                onClick={() => {
                  requestAutoScan();
                  go('cleaner');
                }}
              >
                <Sparkles className="size-4" /> Run Smart Care
              </button>
              <button className="btn-ghost h-10" onClick={() => go('maintenance')}>
                See health checks
              </button>
            </div>
          </div>
        </div>
        <div className="relative border-l hairline p-6 flex flex-col">
          <div className="flex items-baseline justify-between">
            <div className="eyebrow">Processor load</div>
            <div className="num text-2xl">{pct(m?.cpu_usage_pct)}</div>
          </div>
          <div className="flex-1 flex items-end mt-3">
            <Sparkline values={history.current} />
          </div>
          <div className="grid grid-cols-3 gap-4 pt-4 mt-3 border-t hairline">
            <div>
              <div className="eyebrow">Memory</div>
              <div className="num mt-1">{m ? `${bytes(m.used_memory_bytes)} / ${bytes(m.total_memory_bytes, 0)}` : '—'}</div>
            </div>
            <div>
              <div className="eyebrow">Processes</div>
              <div className="num mt-1">{m?.processes_count ?? '—'}</div>
            </div>
            <div>
              <div className="eyebrow">Uptime</div>
              <div className="num mt-1">{overview ? duration(overview.uptime_seconds) : '—'}</div>
            </div>
          </div>
        </div>
      </section>

      <section className="grid grid-cols-3 gap-5">
        {/* Storage */}
        <button onClick={() => go('storage')} className="panel p-5 text-left hover:bg-raised transition-colors group">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-ink-2"><HardDrive className="size-4" /> <span className="font-medium text-ink">Storage</span></div>
            <ArrowRight className="size-4 text-ink-3 group-hover:text-ink transition-colors" />
          </div>
          <div className="mt-5 space-y-3">
            {(overview?.drives ?? []).slice(0, 3).map((d) => {
              const used = ((d.total_bytes - d.available_bytes) / Math.max(1, d.total_bytes)) * 100;
              return (
                <div key={d.mount_point}>
                  <div className="flex justify-between text-xs mb-1.5">
                    <span className="num">{d.mount_point}</span>
                    <span className="num text-ink-3">{bytes(d.available_bytes, 0)} free</span>
                  </div>
                  <Meter value={used} tone={used > 90 ? 'bad' : used > 80 ? 'warn' : 'indigo'} />
                </div>
              );
            })}
            {!overview && <div className="skeleton h-14" />}
          </div>
          {sys && sysUsed > 85 && <p className="text-xs text-warn mt-3">System drive is {pct(sysUsed)} full. Windows updates need room.</p>}
        </button>

        {/* Game Mode */}
        <button onClick={() => go('game')} className="panel p-5 text-left hover:bg-raised transition-colors group relative overflow-hidden">
          {game?.is_enabled && <div className="absolute inset-x-0 top-0 h-0.5 brand-gradient" />}
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-ink-2"><Gamepad2 className="size-4" /> <span className="font-medium text-ink">Game Mode</span></div>
            <ArrowRight className="size-4 text-ink-3 group-hover:text-ink transition-colors" />
          </div>
          <div className="mt-5">
            <div className="flex items-center gap-2">
              <Dot tone={game?.is_enabled ? 'game' : 'muted'} />
              <span className="num text-xl">{game?.is_enabled ? game.preset : 'Off'}</span>
            </div>
            <p className="text-ink-2 text-[13px] mt-2">
              {game?.is_enabled
                ? game.active_game
                  ? `Boosting ${game.active_game.name}. ${game.managed_processes_count} changes, all reversible.`
                  : 'System tuned. Start your game.'
                : game?.system_tier.is_low_end
                  ? `This PC has ${game.system_tier.total_ram_gb} GB RAM. Maximum preset recommended.`
                  : 'Power plan, priorities and background apps tuned for play. Undone automatically.'}
            </p>
          </div>
        </button>

        {/* Health */}
        <button onClick={() => go('maintenance')} className="panel p-5 text-left hover:bg-raised transition-colors group">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-ink-2"><ShieldCheck className="size-4" /> <span className="font-medium text-ink">Health checks</span></div>
            <ArrowRight className="size-4 text-ink-3 group-hover:text-ink transition-colors" />
          </div>
          <ul className="mt-4 space-y-2.5">
            {(checks ?? []).slice(0, 4).map((c) => (
              <li key={c.id} className="flex items-start gap-2 text-[13px]">
                {c.status === 'Warning' ? <TriangleAlert className="size-3.5 text-warn mt-0.5 shrink-0" /> : <span className="mt-1.5"><Dot tone={c.status === 'Optimal' ? 'ok' : 'muted'} /></span>}
                <span className="text-ink-2 leading-snug"><span className="text-ink">{c.title}.</span> {c.details}</span>
              </li>
            ))}
            {!checks && <div className="skeleton h-16" />}
          </ul>
        </button>
      </section>

      {overview && (
        <section className="panel px-5 py-4 flex items-center gap-8 text-[13px]">
          <span className="eyebrow">This PC</span>
          <span className="text-ink-2 truncate">{overview.cpu_model}</span>
          <span className="num text-ink-2">{overview.cpu_cores} threads</span>
          <span className="num text-ink-2">{bytes(overview.total_memory_bytes, 0)} RAM</span>
        </section>
      )}
    </div>
  );
}
