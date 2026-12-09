import { useEffect, useMemo, useState } from 'react';
import { Check, Gauge, Lock, Rocket, Search } from 'lucide-react';
import { api } from '../services/api';
import { useAction, usePoll } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { Chip, ConfirmButton, Empty, PageHeader, SkeletonRows, Tabs, Toggle } from '../components/ui';
import type { PowerPlan, StartupEntry } from '../types';
import { BatteryView } from './Battery';
import { SpeedTweaks } from './SpeedTweaks';
import { AdminButton } from '../components/AdminNotice';
import { useElevated } from '../lib/admin';

export function PerformanceView() {
  const [tab, setTab] = useState<'startup' | 'tweaks' | 'battery' | 'processes' | 'power'>('startup');
  return (
    <div className="animate-fade-up">
      <PageHeader module="perf" eyebrow="Performance" title="Make Windows start and run faster" description="Choose which apps start with Windows, see what's using your PC right now, and pick a power plan. Turning a startup app off never deletes it.">
        <Tabs value={tab} onChange={setTab} items={[{ id: 'startup', label: 'Startup apps' }, { id: 'tweaks', label: 'Speed tweaks' }, { id: 'battery', label: 'Battery' }, { id: 'processes', label: 'Processes' }, { id: 'power', label: 'Power plan' }]} />
      </PageHeader>
      {tab === 'startup' ? <Startup /> : tab === 'tweaks' ? <SpeedTweaks /> : tab === 'battery' ? <BatteryView onOpenTweaks={() => setTab('tweaks')} /> : tab === 'processes' ? <Processes /> : <Power />}
    </div>
  );
}

function Processes() {
  const [list, refresh] = usePoll(api.processes, 3000);
  const [q, setQ] = useState('');
  const [sort, setSort] = useState<'memory' | 'cpu'>('memory');
  const { busy, run } = useAction();
  const rows = useMemo(() => {
    const s = q.trim().toLowerCase();
    const v = (list ?? []).filter((p) => !s || p.name.toLowerCase().includes(s));
    return v.sort((a, b) => (sort === 'memory' ? b.memory_bytes - a.memory_bytes : b.cpu_usage - a.cpu_usage)).slice(0, 120);
  }, [list, q, sort]);

  return (
    <div className="panel">
      <div className="flex items-center gap-3 p-3 border-b hairline">
        <div className="relative flex-1">
          <Search className="size-4 text-ink-3 absolute left-3 top-1/2 -translate-y-1/2" />
          <input className="field pl-9" placeholder="Filter by name" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Filter processes" />
        </div>
        <Tabs value={sort} onChange={setSort} items={[{ id: 'memory', label: 'Memory' }, { id: 'cpu', label: 'CPU' }]} />
      </div>
      {!list ? (
        <div className="p-4"><SkeletonRows /></div>
      ) : (
        <div className="max-h-[calc(100vh-270px)] overflow-y-auto">
          <table className="w-full text-[13px]">
            <thead className="sticky top-0 bg-surface z-10">
              <tr className="text-left">
                <th className="eyebrow font-normal py-2.5 pl-4">Process</th>
                <th className="eyebrow font-normal py-2.5 text-right">PID</th>
                <th className="eyebrow font-normal py-2.5 text-right">Memory</th>
                <th className="eyebrow font-normal py-2.5 text-right">CPU</th>
                <th className="py-2.5 pr-4" />
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.pid} className="border-t hairline hover:bg-raised/50">
                  <td className="py-2 pl-4">
                    <span className="font-medium">{p.name}</span>
                    {p.is_system_critical && <span className="ml-2"><Chip>windows</Chip></span>}
                  </td>
                  <td className="py-2 num text-right text-ink-3">{p.pid}</td>
                  <td className="py-2 num text-right">{bytes(p.memory_bytes)}</td>
                  <td className={cx('py-2 num text-right', p.cpu_usage > 50 && 'text-warn')}>{p.cpu_usage.toFixed(1)}%</td>
                  <td className="py-2 pr-4 text-right w-28">
                    {p.is_system_critical ? (
                      <Lock className="size-3.5 text-ink-3 inline" aria-label="Protected" />
                    ) : (
                      <ConfirmButton confirmLabel="End it" disabled={busy === String(p.pid)} onConfirm={async () => { await run(String(p.pid), () => api.endProcess(p.pid, p.name), `Ended ${p.name}`); refresh(); }}>
                        End
                      </ConfirmButton>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function Startup() {
  const elevated = useElevated();
  const [list, refresh] = usePoll(api.startup, 30_000);
  const { busy, run } = useAction();
  const [local, setLocal] = useState<Record<string, boolean>>({});
  const flip = async (e: StartupEntry, v: boolean) => {
    setLocal((s) => ({ ...s, [e.id]: v }));
    const ok = await run(e.id, () => api.toggleStartup(e.id, v), `${e.name} ${v ? 'will start' : "won't start"} with Windows`);
    if (ok === undefined) setLocal((s) => ({ ...s, [e.id]: !v }));
    refresh();
  };
  if (!list) return <div className="panel p-4"><SkeletonRows /></div>;
  if (!list.length) return <div className="panel"><Empty icon={<Rocket className="size-5" />} title="No startup apps" body="Nothing is set to start with Windows." /></div>;
  const on = list.filter((e) => local[e.id] ?? e.enabled).length;
  const allUsers = list.filter((e) => e.requires_admin && !e.is_protected).length;
  return (
    <div className="panel">
      <div className="px-4 py-3 border-b hairline text-[13px] text-ink-2 flex items-center gap-3">
        <span className="flex-1"><span className="num text-ink">{on}</span> of <span className="num">{list.length}</span> apps start with Windows.{allUsers > 0 && !elevated && ` ${allUsers} start for all users and need administrator rights to change.`}</span>
        {allUsers > 0 && <AdminButton />}
      </div>
      <ul>
        {list.map((e) => {
          const enabled = local[e.id] ?? e.enabled;
          return (
            <li key={e.id} className="flex items-center gap-4 px-4 py-3 border-t hairline first:border-t-0">
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  <span className="font-medium">{e.name}</span>
                  {e.is_protected && <Chip tone="ok">driver/security</Chip>}
                  {e.requires_admin && <Chip>all users</Chip>}
                </div>
                <div className="num text-2xs text-ink-3 truncate mt-0.5" title={e.command} data-selectable>{e.command}</div>
              </div>
              <span className="text-xs text-ink-3 w-40 text-right">{e.location}</span>
              <Toggle checked={enabled} disabled={busy === e.id || (e.is_protected && enabled)} onChange={(v) => flip(e, v)} label={`Start ${e.name} with Windows`} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function Power() {
  const [plans, setPlans] = useState<PowerPlan[] | null>(null);
  const { busy, run } = useAction();
  const load = () => {
    api.powerPlans().then(setPlans).catch(() => setPlans([]));
  };
  useEffect(load, []);
  const pick = async (p: PowerPlan) => {
    const ok = await run(p.guid, () => api.setPowerPlan(p.guid), `Switched to ${p.name}`);
    if (ok !== undefined) load();
  };
  if (!plans) return <div className="panel p-4"><SkeletonRows rows={3} /></div>;
  if (!plans.length) return <div className="panel"><Empty icon={<Gauge className="size-5" />} title="No power plans found" body="This PC uses Windows power modes only. Change them in Settings › System › Power." /></div>;
  return (
    <div className="space-y-4">
      <div className="panel">
        <ul>
          {plans.map((p) => (
            <li key={p.guid} className="flex items-center gap-4 px-5 py-4 border-t hairline first:border-t-0">
              <Gauge className="size-4 text-ink-3" />
              <div className="flex-1 min-w-0">
                <div className="font-medium">{p.name}</div>
                <div className="num text-2xs text-ink-3">{p.guid}</div>
              </div>
              {p.active ? (
                <span className="text-xs text-ok flex items-center gap-1"><Check className="size-3.5" /> In use</span>
              ) : (
                <button className="btn-ghost btn-sm" disabled={!!busy} onClick={() => pick(p)}>Use this plan</button>
              )}
            </li>
          ))}
        </ul>
      </div>
      <p className="text-xs text-ink-3 max-w-[70ch]">High performance keeps the processor ready for work, which helps games and heavy apps on desktops and plugged-in laptops but uses more power. Balanced is best on battery. NEXORA only switches between plans already on your PC; Game Mode switches automatically while you play and switches back after.</p>
    </div>
  );
}
