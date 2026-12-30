import { useEffect, useMemo, useRef, useState } from 'react';
import { ChevronRight, Lock, Search } from 'lucide-react';
import { api } from '../services/api';
import { useAction, usePoll } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { ConfirmButton, PageHeader, SkeletonRows, Tabs } from '../components/ui';
import type { ProcessItem } from '../types';

/** Built-in Task Manager: live CPU and memory, processes grouped by app, End task with the same
 *  safety checks as the Performance tab (protected Windows processes are locked). It polls only
 *  while this page is open. */

const KEEP = 60;

function Spark({ data, color }: { data: number[]; color: string }) {
  const pts = data.map((v, i) => `${(i / (KEEP - 1)) * 100},${100 - Math.min(100, v)}`).join(' ');
  return (
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="h-16 w-full" aria-hidden>
      <polyline points={`0,100 ${pts} 100,100`} fill={color} fillOpacity={0.18} stroke="none" />
      <polyline points={pts} fill="none" stroke={color} strokeWidth={2} vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

interface Group {
  name: string;
  rows: ProcessItem[];
  memory: number;
  cpu: number;
  locked: boolean;
}

export function TaskManagerView() {
  const [list, refresh] = usePoll(api.processes, 2500);
  const [m] = usePoll(api.metrics, 2500);
  const [q, setQ] = useState('');
  const [sort, setSort] = useState<'memory' | 'cpu' | 'name'>('memory');
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const { busy, run } = useAction();
  const cpuHist = useRef<number[]>(Array(KEEP).fill(0));
  const ramHist = useRef<number[]>(Array(KEEP).fill(0));
  const [, tick] = useState(0);

  useEffect(() => {
    if (!m) return;
    cpuHist.current = [...cpuHist.current.slice(1), m.cpu_usage_pct];
    ramHist.current = [...ramHist.current.slice(1), (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100];
    tick((n) => n + 1);
  }, [m]);

  const groups = useMemo(() => {
    const s = q.trim().toLowerCase();
    const map = new Map<string, Group>();
    for (const p of list ?? []) {
      if (s && !p.name.toLowerCase().includes(s)) continue;
      const key = p.name.toLowerCase();
      const g = map.get(key) ?? { name: p.name, rows: [], memory: 0, cpu: 0, locked: false };
      g.rows.push(p);
      g.memory += p.memory_bytes;
      g.cpu += p.cpu_usage;
      g.locked = g.locked || p.is_system_critical;
      map.set(key, g);
    }
    const v = [...map.values()];
    v.sort((a, b) => (sort === 'name' ? a.name.localeCompare(b.name) : sort === 'cpu' ? b.cpu - a.cpu : b.memory - a.memory));
    return v.slice(0, 150);
  }, [list, q, sort]);

  const ramPct = m ? (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100 : 0;

  return (
    <div>
      <PageHeader eyebrow="Tools" title="Task Manager" module="perf" description="Live CPU and memory, apps grouped together, and a safe End task. Windows' own protected processes are locked." />
      <div className="mb-4 grid gap-4 md:grid-cols-2">
        <div className="panel p-4">
          <div className="flex items-baseline justify-between">
            <span className="eyebrow">CPU</span>
            <span className="num text-[22px] font-semibold">{(m?.cpu_usage_pct ?? 0).toFixed(0)}%</span>
          </div>
          <Spark data={cpuHist.current} color="#B07CFF" />
        </div>
        <div className="panel p-4">
          <div className="flex items-baseline justify-between">
            <span className="eyebrow">Memory</span>
            <span className="num text-[22px] font-semibold">
              {ramPct.toFixed(0)}% <span className="text-[12px] font-normal text-ink-3">{m ? `${bytes(m.used_memory_bytes)} of ${bytes(m.total_memory_bytes)}` : ''}</span>
            </span>
          </div>
          <Spark data={ramHist.current} color="#34D8A0" />
        </div>
      </div>
      <div className="panel">
        <div className="flex items-center gap-3 border-b p-3 hairline">
          <div className="relative flex-1">
            <Search className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-ink-3" />
            <input className="field pl-9" placeholder="Filter by name" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Filter processes" />
          </div>
          <Tabs value={sort} onChange={setSort} items={[{ id: 'memory', label: 'Memory' }, { id: 'cpu', label: 'CPU' }, { id: 'name', label: 'Name' }]} />
        </div>
        {!list ? (
          <div className="p-4"><SkeletonRows /></div>
        ) : (
          <div className="max-h-[calc(100vh-430px)] min-h-[240px] overflow-y-auto">
            <table className="w-full text-[13px]">
              <thead className="sticky top-0 z-10 bg-surface">
                <tr className="text-left">
                  <th className="eyebrow py-2.5 pl-4 font-normal">App</th>
                  <th className="eyebrow py-2.5 text-right font-normal">Memory</th>
                  <th className="eyebrow py-2.5 text-right font-normal">CPU</th>
                  <th className="py-2.5 pr-4" />
                </tr>
              </thead>
              <tbody>
                {groups.map((g) => {
                  const key = g.name.toLowerCase();
                  const multi = g.rows.length > 1;
                  const expanded = open[key];
                  return [
                    <tr key={key} className="border-t hairline hover:bg-fg/[0.03]">
                      <td className="py-2 pl-4">
                        <button
                          className={cx('flex items-center gap-2 text-left', multi ? 'cursor-pointer' : 'cursor-default')}
                          onClick={() => multi && setOpen((o) => ({ ...o, [key]: !o[key] }))}
                          aria-expanded={multi ? Boolean(expanded) : undefined}
                        >
                          <ChevronRight className={cx('size-3.5 text-ink-3 transition-transform', expanded && 'rotate-90', !multi && 'opacity-0')} />
                          <span className="font-medium">{g.name}</span>
                          {multi && <span className="text-[11.5px] text-ink-3">{g.rows.length}</span>}
                        </button>
                      </td>
                      <td className="num py-2 text-right">{bytes(g.memory)}</td>
                      <td className="num py-2 text-right">{g.cpu.toFixed(1)}%</td>
                      <td className="py-2 pr-4 text-right">
                        {g.locked ? (
                          <span className="inline-flex items-center gap-1 text-[12px] text-ink-3"><Lock className="size-3.5" />Protected</span>
                        ) : !multi ? (
                          <End p={g.rows[0]} busy={busy} run={run} refresh={refresh} />
                        ) : null}
                      </td>
                    </tr>,
                    ...(expanded
                      ? g.rows.map((p) => (
                          <tr key={`${key}-${p.pid}`} className="bg-fg/[0.025]">
                            <td className="py-1.5 pl-11 text-ink-2">PID {p.pid}</td>
                            <td className="num py-1.5 text-right text-ink-2">{bytes(p.memory_bytes)}</td>
                            <td className="num py-1.5 text-right text-ink-2">{p.cpu_usage.toFixed(1)}%</td>
                            <td className="py-1.5 pr-4 text-right">{p.is_system_critical ? null : <End p={p} busy={busy} run={run} refresh={refresh} />}</td>
                          </tr>
                        ))
                      : []),
                  ];
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

function End({ p, busy, run, refresh }: { p: ProcessItem; busy: string | null; run: ReturnType<typeof useAction>['run']; refresh: () => void }) {
  return (
    <ConfirmButton
      confirmLabel="End it"
      disabled={busy === String(p.pid)}
      onConfirm={async () => {
        await run(String(p.pid), () => api.endProcess(p.pid, p.name), `Ended ${p.name}`);
        refresh();
      }}
    >
      End task
    </ConfirmButton>
  );
}
