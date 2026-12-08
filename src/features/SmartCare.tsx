import { useRef, useState, type ReactNode } from 'react';
import { Check, ChevronRight, Loader2, RotateCcw, ShieldAlert } from 'lucide-react';
import { api, onCleanProgress } from '../services/api';
import { useApp } from '../lib/app-state';
import { bytes, count, cx } from '../lib/format';
import { Emblem, MODULES, type Module } from '../components/Emblem';
import { Orb } from '../components/Orb';
import type { AppUpdate, CleanProgress, ClutterScan, ProtectionStatus, ScanSummary } from '../types';

type Phase = 'idle' | 'scanning' | 'results' | 'running' | 'done';
type TaskId = 'cleanup' | 'protection' | 'performance' | 'apps' | 'clutter';
type TaskState = 'waiting' | 'running' | 'done' | 'skipped' | 'error';

interface Found {
  scan?: ScanSummary;
  protection?: ProtectionStatus;
  updates?: AppUpdate[];
  updatesError?: string;
  clutter?: ClutterScan;
}

const PERF_TASKS = ['trim_ram', 'flush_dns'];

export function SmartCareView() {
  const { go, toast, settings } = useApp();
  const [phase, setPhase] = useState<Phase>('idle');
  const [found, setFound] = useState<Found>({});
  const [checked, setChecked] = useState<Record<TaskId, boolean>>({ cleanup: true, protection: false, performance: true, apps: false, clutter: false });
  const [state, setState] = useState<Partial<Record<TaskId, TaskState>>>({});
  const [progress, setProgress] = useState<Record<string, CleanProgress>>({});
  const [summary, setSummary] = useState<{ freed: number; files: number; tasks: number; updated: number; notes: string[] } | null>(null);
  const stopped = useRef(false);

  const cleanupBytes = (found.scan?.categories ?? []).filter((c) => c.enabled_by_default).reduce((a, c) => a + c.total_size, 0);
  const cleanupRules = (found.scan?.categories ?? []).filter((c) => c.enabled_by_default && c.file_count > 0);

  const scan = async () => {
    setPhase('scanning');
    setFound({});
    setState({ cleanup: 'running', protection: 'running', performance: 'done', apps: 'running', clutter: 'running' });
    const mark = (id: TaskId, s: TaskState) => setState((x) => ({ ...x, [id]: s }));
    await Promise.all([
      api.scan().then((s) => setFound((f) => ({ ...f, scan: s }))).catch((e) => toast(e.message, 'error')).finally(() => mark('cleanup', 'done')),
      api.protection().then((p) => {
        setFound((f) => ({ ...f, protection: p }));
        setChecked((c) => ({ ...c, protection: (p.quick_scan_age_days ?? 99) > 7 && p.defender_available }));
      }).catch(() => undefined).finally(() => mark('protection', 'done')),
      api.updates().then((u) => setFound((f) => ({ ...f, updates: u }))).catch((e) => setFound((f) => ({ ...f, updatesError: e.message }))).finally(() => mark('apps', 'done')),
      api.clutter().then((c) => setFound((f) => ({ ...f, clutter: c }))).catch(() => undefined).finally(() => mark('clutter', 'done')),
    ]);
    setState({});
    setPhase('results');
  };

  const run = async () => {
    stopped.current = false;
    setPhase('running');
    setProgress({});
    const order: TaskId[] = ['cleanup', 'performance', 'protection', 'apps'];
    const plan = Object.fromEntries(order.map((t) => [t, checked[t] ? 'waiting' : 'skipped'])) as Record<TaskId, TaskState>;
    setState(plan);
    const result = { freed: 0, files: 0, tasks: 0, updated: 0, notes: [] as string[] };
    const unlisten = await onCleanProgress((p) => setProgress((x) => ({ ...x, [p.rule_id]: p })));
    try {
      for (const t of order) {
        if (!checked[t]) continue;
        if (stopped.current) {
          setState((s) => ({ ...s, [t]: 'skipped' }));
          continue;
        }
        setState((s) => ({ ...s, [t]: 'running' }));
        try {
          if (t === 'cleanup' && found.scan && cleanupRules.length) {
            const r = await api.clean(found.scan.scan_id, cleanupRules.map((c) => c.rule_id), settings?.quarantine_enabled ?? true);
            result.freed += r.cleaned_bytes;
            result.files += r.cleaned_files;
            if (r.skipped_files) result.notes.push(`${count(r.skipped_files, 'file')} in use were left alone.`);
            if (r.cancelled) result.notes.push('Cleaning stopped early. Everything already cleaned stays in quarantine.');
          } else if (t === 'performance') {
            for (const id of PERF_TASKS) {
              if (stopped.current) break;
              const r = await api.runTask(id);
              if (r.success) result.tasks += 1;
            }
          } else if (t === 'protection') {
            result.notes.push(await api.quickScan());
            result.tasks += 1;
          } else if (t === 'apps') {
            for (const u of found.updates ?? []) {
              if (stopped.current) break;
              try {
                await api.upgrade(u.id);
                result.updated += 1;
              } catch (e) {
                result.notes.push(`${u.name}: ${(e as Error).message}`);
              }
            }
          }
          setState((s) => ({ ...s, [t]: 'done' }));
        } catch (e) {
          result.notes.push((e as Error).message);
          setState((s) => ({ ...s, [t]: 'error' }));
        }
      }
    } finally {
      unlisten();
    }
    setSummary(result);
    setPhase('done');
  };

  const stop = () => {
    stopped.current = true;
    api.cancelClean().catch(() => undefined);
  };

  // Overall progress for the orb ring.
  const steps = (Object.values(state) as TaskState[]).filter((s) => s !== 'skipped');
  const overall = steps.length ? steps.filter((s) => s === 'done' || s === 'error').length / steps.length : 0;

  return (
    <div className="h-full flex flex-col">
      {phase === 'idle' && <Welcome onScan={scan} />}

      {phase !== 'idle' && (
        <div className="flex-1 flex flex-col animate-fade-up">
          <h1 className="font-display text-[28px] text-center font-semibold tracking-[-0.02em] mt-2 mb-7">
            {phase === 'scanning' && 'Looking around your PC…'}
            {phase === 'results' && 'Your tasks are ready. Here’s what we found:'}
            {phase === 'running' && 'Taking care of your PC…'}
            {phase === 'done' && (summary && summary.freed > 0 ? `All done. ${bytes(summary.freed)} freed.` : 'All done.')}
          </h1>

          {phase === 'running' || phase === 'done' ? (
            <div className="grid grid-cols-[1.6fr_1fr_1fr] grid-rows-[1fr_1fr] gap-4 flex-1 min-h-[420px]">
              <div className="row-span-2">
                <Tile module="clean" title="Cleanup" big>
                  {checked.cleanup ? (
                    <ul className="space-y-3 mt-2">
                      {cleanupRules.slice(0, 7).map((c) => {
                        const p = progress[c.rule_id];
                        const fin = p?.finished || (phase === 'done' && state.cleanup === 'done');
                        return (
                          <li key={c.rule_id} className="flex items-center gap-3 text-[14px]">
                            <span className="flex-1 truncate">{c.name}</span>
                            <span className="num text-ink-2">{bytes(p ? p.bytes_done : c.total_size)}</span>
                            {fin ? <Check className="size-4 text-ok" /> : p ? <Loader2 className="size-4 animate-spin text-ink-2" /> : <span className="size-4 rounded-full border border-white/25" />}
                          </li>
                        );
                      })}
                      {cleanupRules.length > 7 && <li className="text-ink-3 text-xs">and {cleanupRules.length - 7} more</li>}
                    </ul>
                  ) : (
                    <Waiting state="skipped" />
                  )}
                  {phase === 'done' && summary && (
                    <p className="text-ink-2 text-[13px] mt-4">
                      {count(summary.files, 'file')} cleaned{(settings?.quarantine_enabled ?? true) ? `, kept restorable for ${settings?.keep_quarantine_days ?? 14} days` : ''}.
                    </p>
                  )}
                </Tile>
              </div>
              <Tile module="protect" title="Protection"><Waiting state={state.protection} label={found.protection?.verdict === 'protected' ? 'Protected' : 'Checked'} /></Tile>
              <Tile module="perf" title="Performance"><Waiting state={state.performance} label={`${PERF_TASKS.length} tasks`} /></Tile>
              <Tile module="apps" title="Applications"><Waiting state={state.apps} label={summary?.updated ? `${summary.updated} updated` : `${found.updates?.length ?? 0} updates`} /></Tile>
              <Tile module="clutter" title="My Clutter"><Waiting state="skipped" label="Review when you like" /></Tile>
            </div>
          ) : (
            <div className="grid grid-cols-6 gap-4 flex-1 min-h-[420px]">
              <div className="col-span-2">
                <ResultTile module="clean" title="Cleanup" checked={checked.cleanup} onCheck={(v) => setChecked((c) => ({ ...c, cleanup: v }))} loading={!found.scan} value={found.scan ? bytes(cleanupBytes) : ''} sub={(settings?.quarantine_enabled ?? true) ? 'of junk to clean, restorable for ' + (settings?.keep_quarantine_days ?? 14) + ' days' : 'of junk to remove for good. Restorable copies are off in Settings.'} onReview={() => go('cleaner')} />
              </div>
              <div className="col-span-2">
                <ResultTile
                  module="protect"
                  title="Protection"
                  checked={checked.protection}
                  onCheck={found.protection?.defender_available ? (v) => setChecked((c) => ({ ...c, protection: v })) : undefined}
                  loading={!found.protection}
                  value={found.protection ? (found.protection.verdict === 'protected' ? 'Protected' : found.protection.verdict === 'attention' ? 'Check this' : 'Unknown') : ''}
                  sub={found.protection ? (checked.protection ? 'quick scan with Microsoft Defender' : found.protection.summary) : ''}
                  onReview={() => go('protection')}
                  alert={found.protection?.verdict === 'attention'}
                />
              </div>
              <div className="col-span-2">
                <ResultTile module="perf" title="Performance" checked={checked.performance} onCheck={(v) => setChecked((c) => ({ ...c, performance: v }))} loading={false} value={`${PERF_TASKS.length} tasks`} sub="free idle memory, refresh DNS" onReview={() => go('performance')} />
              </div>
              <div className="col-span-3">
                <ResultTile
                  module="apps"
                  title="Applications"
                  checked={checked.apps}
                  onCheck={found.updates?.length ? (v) => setChecked((c) => ({ ...c, apps: v })) : undefined}
                  loading={!found.updates && !found.updatesError}
                  value={found.updatesError ? 'Unavailable' : `${found.updates?.length ?? 0} updates`}
                  sub={found.updatesError ? 'winget is not installed' : checked.apps ? 'will install now. Save your work in those apps first.' : 'to install. Off by default, since updating can close apps.'}
                  onReview={() => go('apps')}
                />
              </div>
              <div className="col-span-3">
                <ResultTile module="clutter" title="My Clutter" loading={!found.clutter} value={found.clutter ? (found.clutter.items.length ? bytes(found.clutter.total_bytes) : 'Tidy') : ''} sub={found.clutter?.items.length ? `in ${count(found.clutter.items.length, 'old installer')}. You decide what goes.` : 'No old installers in Downloads'} onReview={() => go('clutter')} />
              </div>
            </div>
          )}

          {phase === 'done' && summary && summary.notes.length > 0 && (
            <div className="mt-4 panel !rounded-2xl px-4 py-3 text-[13px] text-ink-2 space-y-1">
              {summary.notes.slice(0, 4).map((n, i) => (
                <p key={i} className="flex gap-2"><ShieldAlert className="size-3.5 mt-0.5 shrink-0 text-ink-3" />{n}</p>
              ))}
            </div>
          )}

          <div className="flex justify-center items-center gap-6 mt-4">
            {phase === 'scanning' && <Orb label="Scanning" busy disabled />}
            {phase === 'results' && <Orb label="Run" onClick={run} disabled={!Object.entries(checked).some(([k, v]) => v && k !== 'clutter')} />}
            {phase === 'running' && <Orb label="Stop" onClick={stop} progress={overall} />}
            {phase === 'done' && (
              <>
                <button className="btn-ghost" onClick={scan}><RotateCcw className="size-4" /> Scan again</button>
                <button className="btn-ghost" onClick={() => go('history')}>See report</button>
              </>
            )}
          </div>
        </div>
      )}

    </div>
  );
}

function Welcome({ onScan }: { onScan: () => void }) {
  return (
    <div className="flex-1 flex flex-col items-center justify-center text-center animate-fade-up pb-6">
      <div className="relative mb-8">
        <div className="absolute -inset-16 rounded-full blur-3xl opacity-50 animate-drift" style={{ background: 'radial-gradient(circle, #ff5fc6 0%, #7b3cff 45%, transparent 70%)' }} aria-hidden />
        <CareHero />
      </div>
      <h1 className="font-display text-[40px] leading-[1.05] font-semibold tracking-[-0.03em]">Welcome to Smart Care</h1>
      <p className="text-ink-2 text-[16px] mt-3 max-w-[48ch]">One read-only scan checks junk, protection, performance, app updates and clutter. Nothing changes until you press Run.</p>
      <div className="mt-8">
        <Orb label="Scan" onClick={onScan} size={104} />
      </div>
    </div>
  );
}

/** Large glossy illustration for the Smart Care welcome: a PC display with a light sweep. */
function CareHero() {
  return (
    <svg viewBox="0 0 280 220" width="280" height="220" className="relative" aria-hidden>
      <defs>
        <linearGradient id="ch-scr" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ffb0ea" />
          <stop offset="0.5" stopColor="#d84bd6" />
          <stop offset="1" stopColor="#6a24c8" />
        </linearGradient>
        <linearGradient id="ch-body" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f3e9ff" />
          <stop offset="1" stopColor="#a99bd6" />
        </linearGradient>
        <linearGradient id="ch-gloss" x1="0" y1="0" x2="0.6" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity="0.6" />
          <stop offset="0.45" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <linearGradient id="ch-sweep" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#7df7f0" stopOpacity="0" />
          <stop offset="0.5" stopColor="#7df7f0" stopOpacity="0.9" />
          <stop offset="1" stopColor="#7df7f0" stopOpacity="0" />
        </linearGradient>
      </defs>
      <ellipse cx="140" cy="206" rx="90" ry="10" fill="#000" opacity="0.35" />
      <path d="M120 168h40l8 34h-56z" fill="url(#ch-body)" />
      <rect x="96" y="198" width="88" height="8" rx="4" fill="url(#ch-body)" />
      <rect x="20" y="12" width="240" height="160" rx="22" fill="url(#ch-body)" />
      <rect x="30" y="22" width="220" height="140" rx="14" fill="url(#ch-scr)" />
      <rect x="30" y="22" width="220" height="140" rx="14" fill="url(#ch-gloss)" />
      <rect x="40" y="86" width="200" height="3" rx="1.5" fill="url(#ch-sweep)">
        <animate attributeName="y" values="34;150;34" dur="4s" repeatCount="indefinite" />
      </rect>
      <path d="M140 64l6 17 17 6-17 6-6 17-6-17-17-6 17-6z" fill="#fff" opacity="0.95" />
      <path d="M186 46l3 8 8 3-8 3-3 8-3-8-8-3 8-3z" fill="#fff" opacity="0.8" />
    </svg>
  );
}

function Tile({ module, title, big, children }: { module: Module; title: string; big?: boolean; children: ReactNode }) {
  const m = MODULES[module];
  return (
    <section className="panel !rounded-2xl relative overflow-hidden h-full p-5 flex flex-col">
      <div className="absolute -right-10 -top-10 size-40 rounded-full blur-3xl opacity-40" style={{ background: m.glow }} aria-hidden />
      <div className="relative flex items-center justify-between">
        <span className="font-medium text-ink-2">{title}</span>
        <Emblem module={module} size={big ? 64 : 44} />
      </div>
      <div className="relative flex-1 flex flex-col justify-end">{children}</div>
    </section>
  );
}

function Waiting({ state, label }: { state?: TaskState; label?: string }) {
  const text = { waiting: 'waiting…', running: 'working…', done: 'done', skipped: 'not selected', error: 'needs a look' }[state ?? 'skipped'];
  return (
    <div>
      <div className="font-display text-[26px] font-semibold leading-tight">{label ?? ''}</div>
      <div className={cx('text-[13px] mt-1 flex items-center gap-1.5', state === 'done' ? 'text-ok' : state === 'error' ? 'text-warn' : 'text-ink-3')}>
        {state === 'running' && <Loader2 className="size-3.5 animate-spin" />}
        {state === 'done' && <Check className="size-3.5" />}
        {text}
      </div>
    </div>
  );
}

function ResultTile({ module, title, checked, onCheck, loading, value, sub, onReview, alert }: { module: Module; title: string; checked?: boolean; onCheck?: (v: boolean) => void; loading: boolean; value: string; sub: string; onReview: () => void; alert?: boolean }) {
  const m = MODULES[module];
  return (
    <section className={cx('panel !rounded-2xl relative overflow-hidden h-full p-5 flex flex-col min-h-[190px] transition-colors', onCheck && !checked && 'opacity-[0.88]')}>
      <div className="absolute -right-12 -top-12 size-48 rounded-full blur-3xl opacity-45" style={{ background: m.glow }} aria-hidden />
      <div className="absolute right-4 top-4"><Emblem module={module} size={60} /></div>
      <label className={cx('relative flex items-center gap-2.5 w-fit', onCheck ? 'cursor-pointer' : '')}>
        {onCheck ? (
          <input type="checkbox" className="size-4" checked={!!checked} onChange={(e) => onCheck(e.target.checked)} aria-label={`Include ${title}`} />
        ) : (
          <span className="size-4" />
        )}
        <span className="font-medium text-ink-2">{title}</span>
      </label>
      <div className="relative flex-1 flex items-end justify-between gap-3 mt-6">
        <div className="min-w-0">
          {loading ? (
            <>
              <div className="skeleton h-8 w-36" />
              <div className="skeleton h-4 w-48 mt-2" />
            </>
          ) : (
            <>
              <div className={cx('font-display text-[30px] font-semibold leading-none tracking-[-0.02em]', alert && 'text-warn')}>{value}</div>
              <div className="text-[13px] text-ink-2 mt-2 leading-snug max-w-[34ch]">{sub}</div>
            </>
          )}
        </div>
        <button className="btn-ghost btn-sm shrink-0" onClick={onReview}>
          Review <ChevronRight className="size-3.5" />
        </button>
      </div>
    </section>
  );
}


