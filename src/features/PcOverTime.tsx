import { useEffect, useState } from 'react';
import { TrendingDown, TrendingUp } from 'lucide-react';
import { api } from '../services/api';
import { bytes, cx } from '../lib/format';
import { SectionTitle } from '../components/ui';
import type { TrendSnapshot } from '../types';

/** A small line chart with no axes: just the shape, first and last values. */
function Spark({ values, tone }: { values: number[]; tone: string }) {
  const pts = values.filter((v) => Number.isFinite(v));
  if (pts.length < 2) return <div className="h-14 grid place-items-center text-2xs text-ink-3">Builds up over the next few days</div>;
  const min = Math.min(...pts);
  const max = Math.max(...pts);
  const span = max - min || 1;
  const w = 240;
  const h = 56;
  const d = pts.map((v, i) => `${i === 0 ? 'M' : 'L'}${((i / (pts.length - 1)) * w).toFixed(1)},${(h - 4 - ((v - min) / span) * (h - 8)).toFixed(1)}`).join(' ');
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="w-full h-14" preserveAspectRatio="none" aria-hidden>
      <path d={d} fill="none" stroke={`rgb(var(--${tone}))`} strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

function Card({ title, now, change, better, values, tone }: { title: string; now: string; change: string | null; better: boolean | null; values: number[]; tone: string }) {
  return (
    <div className="panel !rounded-2xl p-4">
      <div className="eyebrow">{title}</div>
      <div className="flex items-baseline gap-2 mt-1.5">
        <span className="num font-display text-[24px] font-semibold">{now}</span>
        {change && (
          <span className={cx('text-xs flex items-center gap-1', better === null ? 'text-ink-3' : better ? 'text-ok' : 'text-warn')}>
            {change.startsWith('+') ? <TrendingUp className="size-3" /> : <TrendingDown className="size-3" />} {change}
          </span>
        )}
      </div>
      <div className="mt-2">
        <Spark values={values} tone={tone} />
      </div>
    </div>
  );
}

/** "Your PC over time": daily snapshots, so the difference is shown, not claimed. */
export function PcOverTime() {
  const [t, setT] = useState<TrendSnapshot[] | null>(null);
  useEffect(() => {
    api.trends().then(setT).catch(() => setT([]));
  }, []);
  if (!t || t.length === 0) return null;
  const first = t[0];
  const last = t[t.length - 1];
  const boots = t.filter((s) => s.boot_seconds).map((s) => s.boot_seconds as number);
  const diskDelta = last.disk_free - first.disk_free;
  const ramDelta = last.ram_used_pct - first.ram_used_pct;
  const bootDelta = boots.length > 1 ? boots[boots.length - 1] - boots[0] : null;
  const startupDelta = last.startup_apps - first.startup_apps;
  const days = t.length;
  return (
    <section>
      <SectionTitle action={<span className="text-xs text-ink-3">{days > 1 ? `since ${first.date}` : 'first snapshot today'}</span>}>Your PC over time</SectionTitle>
      <div className="grid grid-cols-4 gap-4">
        <Card title="Free space" now={bytes(last.disk_free)} change={days > 1 ? `${diskDelta >= 0 ? '+' : '−'}${bytes(Math.abs(diskDelta))}` : null} better={days > 1 ? diskDelta >= 0 : null} values={t.map((s) => s.disk_free)} tone="mint" />
        <Card title="Memory in use" now={`${Math.round(last.ram_used_pct)}%`} change={days > 1 ? `${ramDelta <= 0 ? '−' : '+'}${Math.abs(ramDelta).toFixed(0)} pts` : null} better={days > 1 ? ramDelta <= 0 : null} values={t.map((s) => s.ram_used_pct)} tone="indigo" />
        <Card title="Boot time" now={boots.length ? `${boots[boots.length - 1].toFixed(0)} s` : '–'} change={bootDelta !== null ? `${bootDelta <= 0 ? '−' : '+'}${Math.abs(bootDelta).toFixed(0)} s` : null} better={bootDelta !== null ? bootDelta <= 0 : null} values={boots} tone="magenta" />
        <Card title="Startup apps" now={String(last.startup_apps)} change={days > 1 && startupDelta !== 0 ? `${startupDelta < 0 ? '−' : '+'}${Math.abs(startupDelta)}` : null} better={days > 1 && startupDelta !== 0 ? startupDelta < 0 : null} values={t.map((s) => s.startup_apps)} tone="warn" />
      </div>
      {!boots.length && <p className="text-xs text-ink-3 mt-2">Boot time comes from Windows' own measurement, which needs NEXORA to run as administrator now and then.</p>}
    </section>
  );
}
