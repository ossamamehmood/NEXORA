import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Check, ChevronRight, Clock, Loader2, RotateCcw, ShieldAlert } from 'lucide-react';
import { api, onCleanProgress, onScanProgress } from '../services/api';
import { useApp } from '../lib/app-state';
import { onCare } from '../lib/care';
import { useElevated } from '../lib/admin';
import { clearBusy, setBusy } from '../lib/busy';
import { notifyAway } from '../lib/notify';
import { learn, learned } from '../lib/learn';
import { bytes, count, cx } from '../lib/format';
import { about, blendRemaining, etaLeft, remainingFromRate, soFar } from '../lib/eta';
import { Emblem, MODULES, type Module } from '../components/Emblem';
import { Orb } from '../components/Orb';
import type { Section, CleanupHandler, AppUpdate, CleanProgress, ClutterScan, DiagnosticCheckResult, ProtectionStatus, RecycleBinInfo, ScanProgress, ScanSummary } from '../types';

type Mode = 'smart' | 'full';
type Phase = 'idle' | 'scanning' | 'results' | 'running' | 'done';
type TaskId = 'cleanup' | 'recycle' | 'disk' | 'performance' | 'protection' | 'apps' | 'optimize' | 'repair' | 'clutter';
type TaskState = 'waiting' | 'running' | 'done' | 'skipped' | 'error';

interface Found {
  scan?: ScanSummary;
  protection?: ProtectionStatus;
  updates?: AppUpdate[];
  updatesError?: string;
  clutter?: ClutterScan;
  shortcuts?: number;
  recycle?: RecycleBinInfo | null;
  checks?: DiagnosticCheckResult[];
  startupApps?: number;
  disk?: CleanupHandler[];
}

const PERF_TASKS = ['trim_ram', 'flush_dns'];
/** Full scan's optional Windows repair: component store cleanup, then system file repair. */
const REPAIR_TASKS = ['clean_component_store', 'repair_system_files'];
/** Learned durations from this PC win over the built-in guesses after the first run. */
function taskEstimate(t: TaskId, found: Found, files: number): number {
  if (t === 'cleanup' || t === 'apps') return taskEstimateBase(t, found, files);
  return learned(`task.${t}`) ?? taskEstimateBase(t, found, files);
}

const RUN_ORDER: TaskId[] = ['cleanup', 'recycle', 'disk', 'performance', 'protection', 'apps', 'optimize', 'repair'];
const FULL_ONLY: TaskId[] = ['recycle', 'disk', 'optimize', 'repair'];

/** Seconds each read-only check usually takes, for the scan estimate. */
const CHECK_SECONDS: Record<string, number> = { protection: 3, apps: 15, clutter: 3, health: 4, recycle: 1, startup: 2, disk: 20 };

/** Starting estimates for each task before it reports its own progress. */
function taskEstimateBase(t: TaskId, f: Found, cleanupFiles: number): number {
  switch (t) {
    case 'cleanup':
      return 2 + cleanupFiles / 1500;
    case 'recycle':
      return 5;
    case 'performance':
      return 4;
    case 'protection':
      return (f.protection?.last_quick_scan_minutes ?? 5) * 60;
    case 'apps':
      return Math.max(1, f.updates?.length ?? 0) * 60;
    case 'repair':
      return 30 * 60;
    case 'disk':
      return 10 * 60;
    case 'optimize':
      return 5 * 60;
    default:
      return 0;
  }
}

export function SmartCareView() {
  const { go, toast, settings } = useApp();
  const elevated = useElevated();
  const [mode, setMode] = useState<Mode>('smart');
  const [phase, setPhase] = useState<Phase>('idle');
  const [found, setFound] = useState<Found>({});
  const [checked, setChecked] = useState<Record<TaskId, boolean>>({ cleanup: true, recycle: false, disk: false, performance: true, protection: false, apps: false, optimize: false, repair: false, clutter: false });
  const [state, setState] = useState<Partial<Record<TaskId, TaskState>>>({});
  const [pending, setPending] = useState<Set<string>>(new Set());
  const [scanProg, setScanProg] = useState<ScanProgress | null>(null);
  const [progress, setProgress] = useState<Record<string, CleanProgress>>({});
  const [summary, setSummary] = useState<{ freed: number; files: number; tasks: number; updated: number; notes: string[]; outcome: Partial<Record<TaskId, string>>; seconds: number } | null>(null);
  const [now, setNow] = useState(Date.now());
  const started = useRef(0);
  const taskStarted = useRef(0);
  const prevScanMs = useRef<number | undefined>(undefined);
  const stopped = useRef(false);
  // Live progress for long tasks: the Windows tool running now and what it reports.
  const liveTask = useRef<string | null>(null);
  const diskFreeStart = useRef(0);
  const [live, setLive] = useState<number | null>(null);
  const [onBattery, setOnBattery] = useState(false);

  // A one-second clock drives the time estimates, only while something runs.
  useEffect(() => {
    if (phase !== 'scanning' && phase !== 'running') return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [phase]);

  // While a long task runs, ask what its Windows tool reports (every 2 s, cheap).
  const runningTask = (Object.entries(state) as [TaskId, TaskState][]).find(([, v]) => v === 'running')?.[0];
  useEffect(() => {
    setLive(null);
    if (phase !== 'running' || !runningTask || !['repair', 'optimize', 'disk'].includes(runningTask)) return;
    const poll = async () => {
      try {
        if (runningTask === 'disk') {
          const expected = Math.max(1, (found.disk ?? []).filter((h) => h.default_on).reduce((a, h) => a + (h.size_bytes ?? 0), 0));
          const freed = (await api.systemDriveFree()) - diskFreeStart.current;
          if (diskFreeStart.current > 0 && freed > 0) setLive(Math.min(0.95, freed / expected));
        } else if (liveTask.current) {
          const f = await api.taskProgress(liveTask.current);
          if (f != null) {
            // Repair is two tools in a row: component cleanup (about a third), then DISM + SFC.
            setLive(runningTask === 'repair' ? (liveTask.current === 'clean_component_store' ? f * 0.35 : 0.35 + f * 0.65) : f);
          }
        }
      } catch {
        /* no progress available: the usual duration is used */
      }
    };
    const id = window.setInterval(poll, 2000);
    return () => window.clearInterval(id);
  }, [phase, runningTask, found.disk]);

  useEffect(() => {
    api.scanHistory().then((h) => (prevScanMs.current = h[0]?.duration_ms)).catch(() => undefined);
  }, []);

  // While Smart Care scans or works, other pages pause their buttons (see App).
  useEffect(() => {
    if (phase === 'scanning') setBusy({ owner: 'care', label: mode === 'full' ? 'Full scan is running.' : 'Smart scan is running.' });
    else if (phase === 'running') setBusy({ owner: 'care', label: 'Smart Care is taking care of your PC.' });
    else clearBusy('care');
  }, [phase, mode]);
  useEffect(() => () => clearBusy('care'), []);

  // Weekly care opened NEXORA: start a Smart scan straight away (results still wait for a click).
  const phaseRef = useRef(phase);
  phaseRef.current = phase;
  const scanRef = useRef<(full?: boolean) => void>(() => undefined);
  useEffect(
    () =>
      onCare((wantFull) => {
        if (phaseRef.current === 'idle' || phaseRef.current === 'done') {
          if (wantFull) setMode('full');
          window.setTimeout(() => scanRef.current(wantFull || undefined), 0);
        }
      }),
    [],
  );

  const quarantine = settings?.quarantine_enabled ?? true;
  const cleanupRules = (found.scan?.categories ?? []).filter((c) => c.enabled_by_default && c.file_count > 0);
  const cleanupBytes = cleanupRules.reduce((a, c) => a + c.total_size, 0);
  const cleanupFiles = cleanupRules.reduce((a, c) => a + c.file_count, 0);
  // Apps whose caches are being cleaned while they're open (their in-use files are skipped).
  const openApps = cleanupRules.filter((c) => c.app_open).map((c) => c.name.replace(/ (Cache|Logs.*|Leftovers|Web Cache)$/i, ''));
  const full = mode === 'full';
  const inMode = (t: TaskId) => full || !FULL_ONLY.includes(t);
  const diskDefaults = (found.disk ?? []).filter((h) => h.default_on);
  const diskKnown = diskDefaults.reduce((a, h) => a + (h.size_bytes ?? 0), 0);

  const scan = async (forceFull?: boolean) => {
    const full = forceFull ?? mode === 'full';
    const checks = full ? ['cleanup', 'protection', 'apps', 'clutter', 'health', 'recycle', 'startup', 'disk'] : ['cleanup', 'protection', 'apps', 'clutter'];
    started.current = Date.now();
    setNow(Date.now());
    setPending(new Set(checks));
    setScanProg(null);
    setFound({});
    setSummary(null);
    setState({});
    setPhase('scanning');
    const done = (k: string) =>
      setPending((p) => {
        const n = new Set(p);
        n.delete(k);
        return n;
      });
    const unlisten = await onScanProgress(setScanProg);
    const jobs: Promise<unknown>[] = [
      api.scan().then((s) => setFound((f) => ({ ...f, scan: s }))).catch((e) => toast(e.message, 'error')).finally(() => done('cleanup')),
      api
        .protection()
        .then((p) => {
          setFound((f) => ({ ...f, protection: p }));
          // Full scan includes a virus scan by default; Smart scan suggests one after a week.
          setChecked((c) => ({ ...c, protection: p.defender_available }));
        })
        .catch(() => undefined)
        .finally(() => done('protection')),
      api.updates().then((u) => { setFound((f) => ({ ...f, updates: u })); setChecked((c) => ({ ...c, apps: u.length > 0 })); }).catch((e) => setFound((f) => ({ ...f, updatesError: e.message }))).finally(() => done('apps')),
      Promise.all([
        api.clutter().then((c) => setFound((f) => ({ ...f, clutter: c }))).catch(() => undefined),
        api.brokenShortcuts().then((b) => setFound((f) => ({ ...f, shortcuts: b.items.length }))).catch(() => undefined),
      ]).finally(() => done('clutter')),
    ];
    if (full) {
      jobs.push(
        api.diagnostics().then((c) => setFound((f) => ({ ...f, checks: c }))).catch(() => undefined).finally(() => done('health')),
        api.recycleBin().then((r) => setFound((f) => ({ ...f, recycle: r }))).catch(() => undefined).finally(() => done('recycle')),
        api.diskCleanupList().then((d) => setFound((f) => ({ ...f, disk: d }))).catch(() => undefined).finally(() => done('disk')),
        api
          .startup()
          .then((s) => setFound((f) => ({ ...f, startupApps: s.filter((e) => e.enabled && !e.is_protected).length })))
          .catch(() => undefined)
          .finally(() => done('startup')),
      );
    }
    await Promise.all(jobs);
    unlisten();
    // Everything is ticked by default. Tasks that need administrator rights are ticked
    // when NEXORA has them. Emptying the Recycle Bin stays your call: it can't be undone.
    // On battery, the long jobs (deep disk cleanup, drive optimizing, repairs) wait for the charger.
    const battery = await api.batteryStatus().then((b) => b.on_battery).catch(() => false);
    setOnBattery(battery);
    const heavy = full && elevated && !battery;
    setChecked((c) => ({ ...c, cleanup: true, performance: true, recycle: false, repair: heavy, optimize: heavy, disk: heavy }));
    setPhase('results');
    learn(`scan.${full ? 'full' : 'smart'}`, (Date.now() - started.current) / 1000);
    notifyAway('Scan complete', 'Your results are ready to review in NEXORA. Nothing changes until you press Run.');
  };

  const run = async () => {
    stopped.current = false;
    started.current = Date.now();
    setNow(Date.now());
    setPhase('running');
    setProgress({});
    const order = RUN_ORDER.filter(inMode);
    setState(Object.fromEntries(order.map((t) => [t, checked[t] ? 'waiting' : 'skipped'])) as Record<TaskId, TaskState>);
    const result = { freed: 0, files: 0, tasks: 0, updated: 0, notes: [] as string[], outcome: {} as Partial<Record<TaskId, string>>, seconds: 0 };
    const unlisten = await onCleanProgress((p) => setProgress((x) => ({ ...x, [p.rule_id]: p })));
    try {
      for (const t of order) {
        if (!checked[t]) continue;
        if (stopped.current) {
          setState((s) => ({ ...s, [t]: 'skipped' }));
          continue;
        }
        taskStarted.current = Date.now();
        setState((s) => ({ ...s, [t]: 'running' }));
        try {
          if (t === 'cleanup' && found.scan && cleanupRules.length) {
            const r = await api.clean(found.scan.scan_id, cleanupRules.map((c) => c.rule_id), quarantine);
            result.freed += r.cleaned_bytes;
            result.files += r.cleaned_files;
            if (r.skipped_files) result.notes.push(`${count(r.skipped_files, 'file')} in use were left alone.`);
            if (r.cancelled) result.notes.push('Cleaning stopped early. Everything already cleaned stays restorable.');
            result.outcome.cleanup = `${bytes(r.cleaned_bytes)} cleaned from ${count(r.cleaned_files, 'file')}`;
          } else if (t === 'recycle') {
            const r = await api.runTask('empty_recycle_bin');
            if (r.success) {
              result.freed += found.recycle?.bytes ?? 0;
              result.tasks += 1;
              result.outcome.recycle = `${bytes(found.recycle?.bytes ?? 0)} emptied`;
            } else result.notes.push(r.message);
          } else if (t === 'performance') {
            for (const id of PERF_TASKS) {
              if (stopped.current) break;
              const r = await api.runTask(id);
              if (r.success) result.tasks += 1;
            }
            result.outcome.performance = 'Idle memory freed, DNS refreshed';
          } else if (t === 'protection') {
            const msg = await api.quickScan();
            result.outcome.protection = msg;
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
            result.outcome.apps = `${count(result.updated, 'app')} updated`;
          } else if (t === 'disk') {
            diskFreeStart.current = await api.systemDriveFree().catch(() => 0);
            const r = await api.runDiskCleanup(diskDefaults.map((h) => h.id));
            if (r.success) {
              result.freed += r.freed_bytes;
              result.tasks += 1;
              result.outcome.disk = r.freed_bytes > 0 ? `${bytes(r.freed_bytes)} freed by Windows Disk Cleanup` : 'Done. Little was left to remove';
            } else result.notes.push(r.message);
          } else if (t === 'optimize') {
            liveTask.current = 'optimize_drives';
            const r = await api.runTask('optimize_drives');
            if (r.success) {
              result.tasks += 1;
              result.outcome.optimize = 'Drives optimized (TRIM / defrag)';
            } else result.notes.push(r.message);
          } else if (t === 'repair') {
            for (const id of REPAIR_TASKS) {
              if (stopped.current) break;
              liveTask.current = id;
              const r = await api.runTask(id);
              if (r.success) result.tasks += 1;
              else {
                result.notes.push(r.message);
                if (/administrator/i.test(r.message)) break;
              }
            }
            result.outcome.repair = 'Windows files checked and repaired';
          }
          liveTask.current = null;
          setState((s) => ({ ...s, [t]: 'done' }));
          if (t !== 'cleanup' && t !== 'apps') learn(`task.${t}`, (Date.now() - taskStarted.current) / 1000);
        } catch (e) {
          result.notes.push((e as Error).message);
          setState((s) => ({ ...s, [t]: 'error' }));
        }
      }
    } finally {
      unlisten();
    }
    result.seconds = Math.round((Date.now() - started.current) / 1000);
    setSummary(result);
    setPhase('done');
    notifyAway(full ? 'Full scan complete' : 'Smart Care complete', result.freed > 0 ? `${bytes(result.freed)} freed and ${count(result.tasks, 'task')} done.` : `${count(result.tasks, 'task')} done. Your PC is in good shape.`);
  };

  const stop = () => {
    stopped.current = true;
    api.cancelClean().catch(() => undefined);
  };

  // ---- Time estimates ----
  const scanEta = (() => {
    if (phase !== 'scanning') return '';
    const elapsed = (now - started.current) / 1000;
    let left = 0;
    for (const k of pending) {
      if (k === 'cleanup') {
        const f = scanProg ? scanProg.rules_done / Math.max(1, scanProg.rules_total) : null;
        const usual = (prevScanMs.current ?? 0) / 1000 || learned(`scan.${full ? 'full' : 'smart'}`) || 30;
        left = Math.max(left, blendRemaining(elapsed, f, usual).left);
      } else {
        left = Math.max(left, blendRemaining(elapsed, null, CHECK_SECONDS[k] ?? 3).left);
      }
    }
    return etaLeft(left);
  })();

  // Time left for everything still to do, and how far along the whole run is.
  const runTiming = (() => {
    if (phase !== 'running') return { left: 0, late: false, fraction: 0 };
    let left = 0;
    let late = false;
    for (const t of RUN_ORDER) {
      const s = state[t];
      if (s === 'waiting') left += taskEstimate(t, found, cleanupFiles);
      if (s === 'running') {
        const inTask = (now - taskStarted.current) / 1000;
        if (t === 'cleanup') {
          const done = Object.values(progress).reduce((a, p) => a + p.files_done, 0);
          left += remainingFromRate(done, cleanupFiles, inTask * 1000, 1500);
        } else {
          const r = blendRemaining(inTask, live, taskEstimate(t, found, cleanupFiles));
          left += r.left;
          late = r.late;
        }
      }
    }
    const elapsed = (now - started.current) / 1000;
    return { left, late, fraction: elapsed / Math.max(1, elapsed + left) };
  })();
  const runElapsed = (now - started.current) / 1000;
  const runEta = phase === 'running'
    ? `${etaLeft(runTiming.left)} · ${Math.min(99, Math.round(runTiming.fraction * 100))}% done${runElapsed >= 60 ? ` · ${soFar(runElapsed)}` : ''}${runTiming.late ? ' · taking longer than usual' : ''}`
    : '';

  // Estimate shown under the Run button before anything starts.
  const plannedSeconds = RUN_ORDER.filter((t) => checked[t] && inMode(t)).reduce((a, t) => a + taskEstimate(t, found, cleanupFiles), 0);
  const canRun = RUN_ORDER.some((t) => checked[t] && inMode(t));

  const steps = (Object.values(state) as TaskState[]).filter((s) => s !== 'skipped');
  // Weighted by time, so a 30-minute repair isn't counted like a 5-second step.
  const overall = steps.length ? Math.max(steps.filter((s) => s === 'done' || s === 'error').length / steps.length / 4, runTiming.fraction) : 0;
  const scanFraction = phase === 'scanning' ? 1 - pending.size / (full ? 7 : 4) : 0;
  const warnings = found.checks?.filter((c) => c.status === 'Warning') ?? [];

  // Full scan does its best work with administrator rights (deep disk cleanup, drive
  // optimizing, repairs, cached memory). Pressing Scan asks Windows for them right away;
  // NEXORA restarts and starts the Full scan by itself. If you say no, it scans anyway.
  const startFromWelcome = async () => {
    if (mode === 'full' && !elevated) {
      try {
        await api.restartAsAdmin('care', 'full-scan');
        return;
      } catch {
        toast('Running the Full scan without administrator rights. Deep disk cleanup, drive optimizing and repairs are skipped.', 'info');
      }
    }
    scan();
  };

  if (phase === 'idle') return <Welcome mode={mode} setMode={setMode} onScan={startFromWelcome} elevated={elevated} />;

  const showRunning = phase === 'running' || phase === 'done';
  scanRef.current = scan;

  return (
    <div className="h-full flex flex-col">
      <div className="text-center mt-1 mb-6">
        <div className="eyebrow">{full ? 'Full scan' : 'Smart scan'}</div>
        <h1 className="font-display text-[28px] font-semibold tracking-[-0.02em] mt-1.5">
          {phase === 'scanning' && (full ? 'Looking through your whole PC…' : 'Looking around your PC…')}
          {phase === 'results' && 'Your tasks are ready. Here’s what we found:'}
          {phase === 'running' && 'Taking care of your PC…'}
          {phase === 'done' && `${full ? 'Full scan' : 'Smart Care'} complete.${summary && summary.freed > 0 ? ` ${bytes(summary.freed)} freed.` : ''}`}
        </h1>
        {phase === 'results' && onBattery && full && (
          <p className="text-[13px] text-ink-2 mt-2">You're on battery, so the long jobs (deep disk cleanup, drive optimizing and repairs) are unticked. Plug in to run them, or tick them yourself.</p>
        )}
      </div>

      {phase === 'done' && summary ? (
        <DoneReport summary={summary} state={state} full={full} onReview={go} />
      ) : showRunning ? (
        <div className="grid grid-cols-3 gap-4 flex-1 min-h-[420px] auto-rows-fr">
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
                        {fin ? <Check className="size-4 text-ok" /> : p ? <Loader2 className="size-4 animate-spin text-ink-2" /> : <span className="size-4 rounded-full border border-fg/25" />}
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
                  {count(summary.files, 'file')} cleaned{quarantine ? `, kept restorable for ${settings?.keep_quarantine_days ?? 14} days` : ''}.
                </p>
              )}
            </Tile>
          </div>
          <Tile module="protect" title="Protection">
            <Waiting state={state.protection} label={checked.protection ? 'Virus scan' : found.protection?.verdict === 'protected' ? 'Protected' : 'Checked'} />
          </Tile>
          <Tile module="perf" title="Performance">
            <Waiting state={state.performance} label={`${PERF_TASKS.length} tasks`} />
          </Tile>
          <Tile module="apps" title="Applications">
            <Waiting state={state.apps} label={summary?.updated ? `${summary.updated} updated` : `${found.updates?.length ?? 0} updates`} />
          </Tile>
          {full ? (
            <Tile module="health" title="Windows">
              <Waiting state={checked.repair ? state.repair : state.recycle ?? 'skipped'} label={checked.repair ? 'Repair' : checked.recycle ? 'Recycle Bin' : 'Checked'} />
            </Tile>
          ) : (
            <Tile module="clutter" title="My Clutter">
              <Waiting state="skipped" label="Review when you like" />
            </Tile>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-6 gap-4 flex-1 min-h-[420px] auto-rows-fr">
          <div className="col-span-2">
            <ResultTile
              module="clean"
              title="Cleanup"
              checked={checked.cleanup}
              onCheck={(v) => setChecked((c) => ({ ...c, cleanup: v }))}
              loading={!found.scan}
              value={found.scan ? bytes(cleanupBytes) : ''}
              sub={`${quarantine ? `of junk in ${count(cleanupFiles, 'file')}, restorable for ${settings?.keep_quarantine_days ?? 14} days.` : 'of junk to remove for good. Restorable copies are off in Settings.'}${openApps.length ? ` ${openApps.slice(0, 2).join(' and ')} ${openApps.length > 1 ? 'are' : 'is'} open: close ${openApps.length > 1 ? 'them' : 'it'} first for a full clean.` : ''}`}
              onReview={() => go('cleaner')}
            />
          </div>
          <div className="col-span-2">
            <ResultTile
              module="protect"
              title="Protection"
              checked={checked.protection}
              onCheck={found.protection?.defender_available ? (v) => setChecked((c) => ({ ...c, protection: v })) : undefined}
              loading={!found.protection}
              value={found.protection ? (found.protection.verdict === 'protected' ? 'Protected' : found.protection.verdict === 'attention' ? 'Check this' : 'Unknown') : ''}
              sub={found.protection ? (checked.protection ? `Virus scan with Microsoft Defender, ${about((found.protection.last_quick_scan_minutes ?? 5) * 60)}` : found.protection.summary) : ''}
              onReview={() => go('protection')}
              alert={found.protection?.verdict === 'attention'}
            />
          </div>
          <div className="col-span-2">
            <ResultTile
              module="perf"
              title="Performance"
              checked={checked.performance}
              onCheck={(v) => setChecked((c) => ({ ...c, performance: v }))}
              loading={full && pending.has('startup')}
              value={`${PERF_TASKS.length} tasks`}
              sub={full && found.startupApps ? `free idle memory, refresh DNS. ${count(found.startupApps, 'startup app')} to review.` : 'free idle memory, refresh DNS'}
              onReview={() => go('performance')}
            />
          </div>
          <div className={full ? 'col-span-2' : 'col-span-3'}>
            <ResultTile
              module="apps"
              title="Applications"
              checked={checked.apps}
              onCheck={found.updates?.length ? (v) => setChecked((c) => ({ ...c, apps: v })) : undefined}
              loading={!found.updates && !found.updatesError}
              value={found.updatesError ? 'Unavailable' : `${found.updates?.length ?? 0} updates`}
              sub={found.updatesError ? 'winget is not installed' : checked.apps ? `will install now, ${about(taskEstimate('apps', found, 0))}. Save your work in those apps first.` : 'to install. Off by default, since updating can close apps.'}
              onReview={() => go('apps')}
            />
          </div>
          {full && (
            <div className="col-span-2">
              <ResultTile
                module="history"
                title="Recycle Bin"
                checked={checked.recycle}
                onCheck={found.recycle?.items ? (v) => setChecked((c) => ({ ...c, recycle: v })) : undefined}
                loading={pending.has('recycle')}
                value={found.recycle?.items ? bytes(found.recycle.bytes) : 'Empty'}
                sub={found.recycle?.items ? `in ${count(found.recycle.items, 'item')} you already deleted. Emptying it is permanent.` : 'Nothing to empty'}
                onReview={() => go('health')}
              />
            </div>
          )}
          <div className={full ? 'col-span-2' : 'col-span-3'}>
            <ResultTile
              module="clutter"
              title="My Clutter"
              loading={!found.clutter}
              value={found.clutter ? (found.clutter.items.length ? bytes(found.clutter.total_bytes) : 'Tidy') : ''}
              sub={`${found.clutter?.items.length ? `in ${count(found.clutter.items.length, 'old installer')}.` : 'No old installers in Downloads.'}${found.shortcuts ? ` ${count(found.shortcuts, 'broken shortcut')} to tidy too.` : ''} You decide what goes.`}
              onReview={() => go('clutter')}
            />
          </div>
          {full && (
            <div className="col-span-3">
              <ResultTile
                module="clean"
                title="Deep disk cleanup"
                checked={checked.disk}
                onCheck={(v) => (elevated || !v) && setChecked((c) => ({ ...c, disk: v }))}
                loading={pending.has('disk')}
                value={diskKnown > 0 ? `${bytes(diskKnown)}+` : 'Ready'}
                sub={
                  elevated
                    ? `Windows' own Disk Cleanup: update leftovers, Delivery Optimization files, crash dumps and more. Takes ${about(taskEstimate('disk', found, 0))}.`
                    : "Windows' own Disk Cleanup for update leftovers and crash dumps. Needs administrator rights (Settings > Restart as administrator)."
                }
                onReview={() => go('cleaner')}
              />
            </div>
          )}
          {full && (
            <div className="col-span-3">
              <ResultTile
                module="perf"
                title="Optimize drives"
                loading={false}
                checked={checked.optimize}
                onCheck={(v) => (elevated || !v) && setChecked((c) => ({ ...c, optimize: v }))}
                value="TRIM / defrag"
                sub={elevated ? 'TRIM for SSDs and defragment for hard drives, the same as Windows does weekly. Safe for SSDs. About 1 to 10 min.' : 'TRIM for SSDs, defragment for hard drives. Needs administrator rights.'}
                onReview={() => go('health')}
              />
            </div>
          )}
          {full && (
            <div className="col-span-6">
              <ResultTile
                module="health"
                title="Windows health"
                wide
                checked={checked.repair}
                onCheck={(v) => (elevated || !v) && setChecked((c) => ({ ...c, repair: v }))}
                loading={!found.checks}
                value={found.checks ? (warnings.length ? `${count(warnings.length, 'thing')} to look at` : 'Healthy') : ''}
                sub={
                  checked.repair
                    ? 'Will clean up old Windows components and repair damaged system files. Needs administrator, about 20 to 40 min. You can keep working.'
                    : found.checks
                      ? `${found.checks.length - warnings.length} of ${found.checks.length} checks passed.${warnings[0] ? ` Needs a look: ${warnings[0].title}.` : ''}${elevated ? ' Tick to also repair Windows files (about 20 to 40 min).' : ' Repairing Windows files needs administrator rights (Settings > Restart as administrator).'}`
                      : ''
                }
                onReview={() => go('health')}
              />
            </div>
          )}
        </div>
      )}

      {phase === 'done' && summary && summary.notes.length > 0 && (
        <div className="mt-4 panel !rounded-2xl px-4 py-3 text-[13px] text-ink-2 space-y-1">
          {summary.notes.slice(0, 5).map((n, i) => (
            <p key={i} className="flex gap-2">
              <ShieldAlert className="size-3.5 mt-0.5 shrink-0 text-ink-3" />
              {n}
            </p>
          ))}
        </div>
      )}

      <div className="flex flex-col items-center gap-2 mt-5">
        {phase === 'done' ? (
          <div className="flex gap-3">
            <button className="btn-ghost" onClick={() => scan()}>
              <RotateCcw className="size-4" /> Scan again
            </button>
            <button className="btn-ghost" onClick={() => go('history')}>
              See report
            </button>
            <button className="btn-ghost" onClick={() => setPhase('idle')}>
              Choose scan type
            </button>
          </div>
        ) : (
          // One orb for scanning, results and running, so it never remounts or flashes.
          <Orb
            label={phase === 'scanning' ? 'Scanning' : phase === 'running' ? 'Stop' : 'Run'}
            busy={phase === 'scanning'}
            progress={phase === 'running' ? overall : phase === 'scanning' ? scanFraction : undefined}
            disabled={phase === 'scanning' || (phase === 'results' && !canRun)}
            onClick={phase === 'running' ? stop : phase === 'results' ? run : undefined}
          />
        )}
        <div className="h-5 text-[13px] text-ink-2 flex items-center gap-1.5" aria-live="polite">
          {phase === 'scanning' && (
            <>
              <Clock className="size-3.5" /> {scanEta}
              {scanProg && pending.has('cleanup') && (
                <span className="text-ink-3">
                  · {scanProg.rules_done} of {scanProg.rules_total} junk checks
                </span>
              )}
            </>
          )}
          {phase === 'results' && canRun && (
            <>
              <Clock className="size-3.5" /> Takes {about(plannedSeconds)}
            </>
          )}
          {phase === 'running' && (
            <>
              <Clock className="size-3.5" /> {runEta}
            </>
          )}
        </div>
      </div>
    </div>
  );
}

function Welcome({ mode, setMode, onScan, elevated }: { mode: Mode; setMode: (m: Mode) => void; onScan: () => void; elevated: boolean }) {
  return (
    <div className="h-full flex flex-col items-center justify-center text-center animate-fade-up pb-6">
      <div className="relative mb-7">
        <div className="absolute -inset-16 rounded-full opacity-50 pointer-events-none" style={{ background: 'radial-gradient(circle, rgba(255,95,198,.55) 0%, rgba(123,60,255,.35) 40%, transparent 70%)' }} aria-hidden />
        <CareHero />
      </div>
      <h1 className="font-display text-[40px] leading-[1.05] font-semibold tracking-[-0.03em]">Welcome to Smart Care</h1>
      <p className="text-ink-2 text-[16px] mt-3 max-w-[54ch]">
        {mode === 'smart'
          ? 'One read-only scan checks junk, protection, performance, app updates and clutter. Nothing changes until you press Run.'
          : 'Everything in a Smart scan, plus a virus scan, deep disk cleanup with Windows Disk Cleanup, drive optimizing, Windows health checks, the Recycle Bin, startup apps and optional Windows repair. Nothing changes until you press Run.'}
      </p>
      <div role="radiogroup" aria-label="Scan type" className="mt-6 inline-flex p-1 rounded-full bg-shade/25 border border-fg/10 gap-1">
        {(
          [
            ['smart', 'Smart scan', about(learned('scan.smart') ?? 30)],
            ['full', 'Full scan', about(learned('scan.full') ?? 60)],
          ] as const
        ).map(([id, label, time]) => (
          <button key={id} role="radio" aria-checked={mode === id} onClick={() => setMode(id)} className={cx('h-10 px-5 rounded-full text-[13px] flex items-center gap-2 transition-colors', mode === id ? 'bg-fg/15 text-ink' : 'text-ink-2 hover:text-ink')}>
            <span className="font-medium">{label}</span>
            <span className="text-ink-3 text-xs">{time}</span>
          </button>
        ))}
      </div>
      <div className="mt-7">
        <Orb label="Scan" onClick={onScan} size={104} />
      </div>
      {mode === 'full' && !elevated && <p className="text-xs text-ink-3 mt-4 max-w-[52ch]">Windows will ask to give NEXORA administrator rights, so the Full scan can also clean system files, optimize drives and repair Windows. Then it starts by itself.</p>}
    </div>
  );
}

/** Large glossy illustration for the Smart Care welcome: a PC display with a light sweep. */
function CareHero() {
  return (
    <svg viewBox="0 0 280 220" width="250" height="196" className="relative" aria-hidden>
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
      <rect className="hero-sweep" x="40" y="34" width="200" height="3" rx="1.5" fill="url(#ch-sweep)" />
      <path d="M140 64l6 17 17 6-17 6-6 17-6-17-17-6 17-6z" fill="#fff" opacity="0.95" />
      <path d="M186 46l3 8 8 3-8 3-3 8-3-8-8-3 8-3z" fill="#fff" opacity="0.8" />
    </svg>
  );
}

/** Soft colour wash in a tile's corner. A gradient, not a blur filter, so it costs nothing to redraw. */
function Wash({ module, size = 220 }: { module: Module; size?: number }) {
  return <div className="absolute -right-16 -top-16 rounded-full pointer-events-none" style={{ width: size, height: size, background: `radial-gradient(circle, ${MODULES[module].glow} 0%, transparent 68%)`, opacity: 0.55 }} aria-hidden />;
}

function Tile({ module, title, big, children }: { module: Module; title: string; big?: boolean; children: ReactNode }) {
  return (
    <section className="panel !rounded-2xl relative overflow-hidden h-full p-5 flex flex-col">
      <Wash module={module} />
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
      <div className="font-display text-[24px] font-semibold leading-tight">{label ?? ''}</div>
      <div className={cx('text-[13px] mt-1 flex items-center gap-1.5', state === 'done' ? 'text-ok' : state === 'error' ? 'text-warn' : 'text-ink-3')}>
        {state === 'running' && <Loader2 className="size-3.5 animate-spin" />}
        {state === 'done' && <Check className="size-3.5" />}
        {text}
      </div>
    </div>
  );
}

function ResultTile({ module, title, checked, onCheck, loading, value, sub, onReview, alert, wide }: { module: Module; title: string; checked?: boolean; onCheck?: (v: boolean) => void; loading: boolean; value: string; sub: string; onReview: () => void; alert?: boolean; wide?: boolean }) {
  return (
    <section className={cx('panel !rounded-2xl relative overflow-hidden h-full p-5 flex flex-col', wide ? 'min-h-[120px]' : 'min-h-[180px]')}>
      <Wash module={module} size={wide ? 260 : 220} />
      <div className="absolute right-4 top-4">
        <Emblem module={module} size={wide ? 48 : 56} />
      </div>
      <label className={cx('relative flex items-center gap-2.5 w-fit', onCheck ? 'cursor-pointer' : '')}>
        {onCheck ? <input type="checkbox" checked={!!checked} onChange={(e) => onCheck(e.target.checked)} aria-label={`Include ${title}`} /> : <span className="size-5" />}
        <span className="font-medium text-ink-2">{title}</span>
      </label>
      {/* Dimming goes on the content, never on the glass panel itself. */}
      <div className={cx('relative flex-1 flex items-end justify-between gap-3 mt-5 transition-opacity', onCheck && !checked && !loading && 'opacity-75')}>
        <div className="min-w-0">
          {loading ? (
            <>
              <div className="skeleton h-8 w-36" />
              <div className="skeleton h-4 w-48 mt-2" />
            </>
          ) : (
            <>
              <div className={cx('font-display text-[28px] font-semibold leading-none tracking-[-0.02em]', alert && 'text-warn')}>{value}</div>
              <div className={cx('text-[13px] text-ink-2 mt-2 leading-snug', wide ? 'max-w-[90ch]' : 'max-w-[34ch]')}>{sub}</div>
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

const DONE_CARDS: Array<{ id: TaskId; title: string; module: Module; page: Section }> = [
  { id: 'cleanup', title: 'Cleanup', module: 'clean', page: 'history' },
  { id: 'disk', title: 'Deep disk cleanup', module: 'clean', page: 'cleaner' },
  { id: 'recycle', title: 'Recycle Bin', module: 'history', page: 'history' },
  { id: 'performance', title: 'Performance', module: 'perf', page: 'performance' },
  { id: 'protection', title: 'Virus scan', module: 'protect', page: 'protection' },
  { id: 'apps', title: 'App updates', module: 'apps', page: 'apps' },
  { id: 'optimize', title: 'Optimize drives', module: 'perf', page: 'health' },
  { id: 'repair', title: 'Windows repair', module: 'health', page: 'health' },
];

/** What Smart Care actually did, one card per finished task, with totals on top. */
function DoneReport({
  summary,
  state,
  full,
  onReview,
}: {
  summary: { freed: number; files: number; tasks: number; updated: number; outcome: Partial<Record<TaskId, string>>; seconds: number };
  state: Partial<Record<TaskId, TaskState>>;
  full: boolean;
  onReview: (s: Section) => void;
}) {
  const cards = DONE_CARDS.filter((c) => state[c.id] === 'done' || state[c.id] === 'error');
  const mins = Math.max(1, Math.round(summary.seconds / 60));
  return (
    <div className="flex-1 flex flex-col gap-4">
      <div className="grid grid-cols-3 gap-4">
        {[
          [bytes(summary.freed), 'space freed'],
          [String(summary.tasks + (summary.files ? 1 : 0)), 'jobs done'],
          [summary.seconds < 60 ? `${summary.seconds}s` : `${mins} min`, full ? 'for the full scan' : 'from start to finish'],
        ].map(([v, l]) => (
          <div key={l} className="panel !rounded-2xl px-5 py-4">
            <div className="num font-display text-[30px] font-semibold leading-none">{v}</div>
            <div className="text-[13px] text-ink-2 mt-1.5">{l}</div>
          </div>
        ))}
      </div>
      <div className="grid grid-cols-2 gap-3">
        {cards.map((c) => {
          const ok = state[c.id] === 'done';
          return (
            <button key={c.id} onClick={() => onReview(c.page)} className="panel !rounded-2xl px-4 py-3.5 flex items-center gap-3 text-left hover:bg-fg/[0.04] transition-colors">
              <Emblem module={c.module} size={36} />
              <div className="flex-1 min-w-0">
                <div className="font-medium">{c.title}</div>
                <div className={cx('text-[13px] truncate', ok ? 'text-ink-2' : 'text-warn')}>{ok ? (summary.outcome[c.id] ?? 'Done') : 'Needs a look'}</div>
              </div>
              {ok ? <Check className="size-5 text-ok shrink-0" /> : <ShieldAlert className="size-5 text-warn shrink-0" />}
            </button>
          );
        })}
      </div>
    </div>
  );
}
