import { useEffect, useMemo, useRef, useState } from 'react';
import { Archive, CheckCircle2, ChevronDown, ChevronRight, RotateCcw, ShieldAlert, Sparkles, Square, TriangleAlert, Users } from 'lucide-react';
import { DiskCleanupPanel } from './DiskCleanup';
import { api, onCleanProgress, onScanProgress } from '../services/api';
import { etaLeft, remainingFromFraction, remainingFromRate, useClock } from '../lib/eta';
import { useApp } from '../lib/app-state';
import { bytes, count, cx, shortPath } from '../lib/format';
import { Chip, Empty, Meter, PageHeader, SelectBar, Spinner, Toggle } from '../components/ui';
import { Orb } from '../components/Orb';
import { clearBusy, setBusy } from '../lib/busy';
import { notifyAway } from '../lib/notify';
import type { CleanProgress, CleanResult, ScanCategoryResult, ScanProgress, ScanSummary } from '../types';

let autoScanRequested = false;
/** Lets another screen start a scan as soon as Cleanup opens. */
export function requestAutoScan() {
  autoScanRequested = true;
  window.dispatchEvent(new Event('nexora:cleaner-scan'));
}

type Phase = 'idle' | 'scanning' | 'results' | 'cleaning' | 'done';

const CATEGORY_ORDER = ['System', 'Browsers', 'Applications', 'Gaming', 'Diagnostics', 'Developer'];
const orderOf = (g: string) => (g.startsWith('Community') ? 100 : CATEGORY_ORDER.indexOf(g) < 0 ? 50 : CATEGORY_ORDER.indexOf(g));

export function CleanerView() {
  const { settings, go, toast } = useApp();
  const [phase, setPhase] = useState<Phase>('idle');
  const [scan, setScan] = useState<ScanSummary | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<string | null>(null);
  const [useQuarantine, setUseQuarantine] = useState(true);
  const [result, setResult] = useState<CleanResult | null>(null);
  const [progress, setProgress] = useState<Record<string, CleanProgress>>({});
  const [stopping, setStopping] = useState(false);
  const unlisten = useRef<(() => void) | null>(null);
  useEffect(() => () => unlisten.current?.(), []);

  useEffect(() => {
    if (settings) setUseQuarantine(settings.quarantine_enabled);
  }, [settings?.quarantine_enabled]);

  const [scanProg, setScanProg] = useState<ScanProgress | null>(null);
  const scanStarted = useRef(0);
  const prevScanMs = useRef<number | undefined>(undefined);
  useEffect(() => {
    api.scanHistory().then((h) => (prevScanMs.current = h[0]?.duration_ms)).catch(() => undefined);
  }, []);
  const now = useClock(phase === 'scanning');

  const startScan = async () => {
    setPhase('scanning');
    setResult(null);
    setScanProg(null);
    scanStarted.current = Date.now();
    const stopListening = await onScanProgress(setScanProg);
    try {
      const s = await api.scan();
      prevScanMs.current = s.scan_duration_ms;
      setScan(s);
      setSelected(new Set(s.categories.filter((c) => c.enabled_by_default && c.file_count > 0).map((c) => c.rule_id)));
      setPhase('results');
      notifyAway('Scan complete', `${bytes(s.categories.reduce((a, c) => a + (c.enabled_by_default ? c.total_size : 0), 0))} of junk found. Review it in NEXORA.`);
    } catch (e) {
      toast((e as Error).message, 'error');
      setPhase('idle');
    } finally {
      stopListening();
    }
  };

  // Cleanup stays open in the background, so a request can also arrive later.
  const startRef = useRef(startScan);
  startRef.current = startScan;
  useEffect(() => {
    const go = () => {
      if (!autoScanRequested) return;
      autoScanRequested = false;
      startRef.current();
    };
    go();
    window.addEventListener('nexora:cleaner-scan', go);
    return () => window.removeEventListener('nexora:cleaner-scan', go);
  }, []);

  // While scanning or cleaning, other pages pause their buttons.
  useEffect(() => {
    if (phase === 'scanning') setBusy({ owner: 'cleaner', label: 'Cleanup is scanning.' });
    else if (phase === 'cleaning') setBusy({ owner: 'cleaner', label: 'Cleanup is removing files.' });
    else clearBusy('cleaner');
  }, [phase]);

  const groups = useMemo(() => {
    const m = new Map<string, ScanCategoryResult[]>();
    for (const c of scan?.categories ?? []) {
      if (!m.has(c.category)) m.set(c.category, []);
      m.get(c.category)!.push(c);
    }
    return [...m.entries()].sort((a, b) => orderOf(a[0]) - orderOf(b[0]) || a[0].localeCompare(b[0]));
  }, [scan]);

  const chosen = (scan?.categories ?? []).filter((c) => selected.has(c.rule_id));
  const chosenBytes = chosen.reduce((a, c) => a + c.total_size, 0);
  const chosenFiles = chosen.reduce((a, c) => a + c.file_count, 0);

  const clean = async () => {
    if (!scan) return;
    setPhase('cleaning');
    setProgress({});
    setStopping(false);
    unlisten.current = await onCleanProgress((p) => setProgress((x) => ({ ...x, [p.rule_id]: p })));
    try {
      // Send ids in display order so progress walks down the list.
      const ids = scan.categories.filter((c) => selected.has(c.rule_id)).map((c) => c.rule_id);
      const r = await api.clean(scan.scan_id, ids, useQuarantine);
      setResult(r);
      setPhase('done');
      notifyAway('Cleanup finished', `${bytes(r.cleaned_bytes)} cleaned from ${r.cleaned_files.toLocaleString()} files.`);
    } catch (e) {
      toast((e as Error).message, 'error');
      setPhase('results');
    } finally {
      unlisten.current?.();
      unlisten.current = null;
    }
  };

  const stop = () => {
    setStopping(true);
    api.cancelClean().catch(() => undefined);
  };

  const toggle = (id: string) =>
    setSelected((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  return (
    <div className="animate-fade-up">
      <PageHeader
        module="clean"
        eyebrow="Cleanup"
        title={phase === 'done' ? (result?.cancelled ? 'Cleaning stopped' : 'Clean-up finished') : 'Clear junk without touching your files'}
        description="NEXORA only looks in known cache and temp locations. Documents, passwords and browser logins are never touched, and temp files in use are left alone."
      >
        {(phase === 'idle' || phase === 'results' || phase === 'done') && (
          <button className="btn-ghost" onClick={startScan}>
            <RotateCcw className="size-4" /> {scan ? 'Scan again' : 'Scan'}
          </button>
        )}
      </PageHeader>

      {phase === 'idle' && (
        <div className="panel">
          <Empty
            icon={<Sparkles className="size-5" />}
            title="Ready when you are"
            body="Scanning only reads file sizes and dates. Nothing is removed until you review the list and choose Clean."
            action={
              <button className="btn-primary h-10 px-5" onClick={startScan}>
                Start scan
              </button>
            }
          />
        </div>
      )}

      {phase === 'scanning' && (
        <div className="panel p-10 flex flex-col items-center text-center">
          <div className="mb-4"><Orb label="Scanning" busy disabled size={92} /></div>
          <div className="font-medium">{scanProg ? `Checked ${scanProg.current}` : 'Scanning caches, temp folders and logs'}</div>
          <p className="text-ink-2 mt-1" aria-live="polite">
            Read-only. {etaLeft(remainingFromFraction(now - scanStarted.current, scanProg ? scanProg.rules_done / Math.max(1, scanProg.rules_total) : 0, prevScanMs.current))}
            {scanProg && <span className="text-ink-3"> · {scanProg.rules_done} of {scanProg.rules_total} checks</span>}
          </p>
        </div>
      )}

      {phase === 'cleaning' && scan && <Cleaning scan={scan} selected={selected} progress={progress} onStop={stop} stopping={stopping} />}

      {phase === 'results' && scan && (
        <div className="grid grid-cols-[1fr_300px] gap-5 items-start">
          <div className="space-y-5">
            {scan.total_files === 0 && (
              <div className="panel">
                <Empty icon={<CheckCircle2 className="size-5" />} title="Nothing to clean" body="Your caches and temp folders are already tidy." />
              </div>
            )}
            {scan.categories.filter((c) => c.file_count > 0).length > 1 && (
              <SelectBar
                total={scan.categories.filter((c) => c.file_count > 0).length}
                picked={scan.categories.filter((c) => c.file_count > 0 && selected.has(c.rule_id)).length}
                onAll={() => setSelected(new Set(scan.categories.filter((c) => c.file_count > 0).map((c) => c.rule_id)))}
                onNone={() => setSelected(new Set())}
              />
            )}
            {groups.map(([group, cats]) => {
              const nonEmpty = cats.filter((c) => c.file_count > 0);
              if (!nonEmpty.length) return null;
              return (
                <section key={group}>
                  <div className="eyebrow mb-2 px-1">{group}</div>
                  <div className="panel divide-y hairline [&>*]:hairline">
                    {nonEmpty.map((c) => (
                      <CategoryRow key={c.rule_id} c={c} checked={selected.has(c.rule_id)} onToggle={() => toggle(c.rule_id)} open={open === c.rule_id} onOpen={() => setOpen(open === c.rule_id ? null : c.rule_id)} />
                    ))}
                  </div>
                </section>
              );
            })}
          </div>

          <aside className="panel p-5 sticky top-0 space-y-5">
            <div>
              <div className="eyebrow">Selected</div>
              <div className="num text-[34px] leading-none mt-2 font-medium">{bytes(chosenBytes)}</div>
              <div className="text-ink-2 text-[13px] mt-1.5">{count(chosenFiles, 'file')} in {count(chosen.length, 'category', 'categories')}</div>
            </div>
            <label className="flex items-start gap-3 cursor-pointer">
              <Toggle checked={useQuarantine} onChange={setUseQuarantine} label="Keep a restorable copy" />
              <span className="text-[13px] leading-snug">
                <span className="font-medium">Keep a restorable copy</span>
                <span className="block text-ink-3 text-xs mt-0.5">Files move to quarantine for {settings?.keep_quarantine_days ?? 14} days. Turn off to free space immediately.</span>
              </span>
            </label>
            <button className="btn-primary w-full h-10" disabled={!chosen.length} onClick={clean}>
              <Sparkles className="size-4" />
              {useQuarantine ? 'Clean and keep copy' : 'Clean now'}
            </button>
            {chosen.some((c) => c.warning) && (
              <p className="text-xs text-warn flex gap-2">
                <TriangleAlert className="size-3.5 shrink-0 mt-0.5" /> Some selected rules come with a warning. Open them to read it first.
              </p>
            )}
            {chosen.some((c) => c.requires_admin) && (
              <p className="text-xs text-ink-3 flex gap-2">
                <ShieldAlert className="size-3.5 shrink-0 mt-0.5" /> Some system locations need NEXORA to run as administrator. Files Windows protects are skipped, never forced.
              </p>
            )}
          </aside>
        </div>
      )}

      {phase === 'done' && result && (
        <div className="panel p-8 animate-fade-up">
          <div className="flex items-start gap-6">
            <div className="size-12 rounded-full grid place-items-center bg-ok/10 text-ok shrink-0">
              <CheckCircle2 className="size-6" />
            </div>
            <div className="flex-1">
              <div className="num text-[34px] leading-none font-medium">{bytes(result.cleaned_bytes)} freed</div>
              <p className="text-ink-2 mt-2">
                {count(result.cleaned_files, 'file')} cleaned.
                {result.cancelled && ' You stopped it early. Everything not yet cleaned is untouched.'}
                {result.skipped_files > 0 && ` ${count(result.skipped_files, 'file')} were in use or protected by Windows and were left alone.`}
                {result.changed_since_scan > 0 && ` ${count(result.changed_since_scan, 'file')} changed after the scan, so NEXORA skipped them.`}
              </p>
              {result.quarantine_id && (
                <p className="text-ink-2 mt-1">A restorable copy is kept for {settings?.keep_quarantine_days ?? 14} days.</p>
              )}
              <div className="flex gap-2 mt-5">
                {result.quarantine_id && (
                  <button className="btn-ghost" onClick={() => go('history')}>
                    <Archive className="size-4" /> View quarantine
                  </button>
                )}
                <button className="btn-ghost" onClick={() => go('care')}>
                  Back to Smart Care
                </button>
              </div>
              {result.errors.length > 0 && (
                <details className="mt-5 text-xs text-ink-3">
                  <summary className="cursor-pointer">{count(result.errors.length, 'item')} blocked by safety checks</summary>
                  <ul className="mt-2 space-y-1 num max-h-40 overflow-y-auto" data-selectable>
                    {result.errors.slice(0, 50).map((e, i) => (
                      <li key={i}>{e}</li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
          </div>
        </div>
      )}
      {phase !== 'scanning' && phase !== 'cleaning' && <DiskCleanupPanel />}
    </div>
  );
}

function CategoryRow({ c, checked, onToggle, open, onOpen }: { c: ScanCategoryResult; checked: boolean; onToggle: () => void; open: boolean; onOpen: () => void }) {
  return (
    <div>
      <div className="flex items-center gap-4 px-4 py-3.5">
        <input type="checkbox" checked={checked} onChange={onToggle} aria-label={`Include ${c.name}`} />
        <button className="flex-1 min-w-0 flex items-center gap-2 text-left" onClick={onOpen} aria-expanded={open}>
          {open ? <ChevronDown className="size-4 text-ink-3" /> : <ChevronRight className="size-4 text-ink-3" />}
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="font-medium">{c.name}</span>
              {c.risk_level !== 'Low' && <Chip tone="warn">review</Chip>}
              {c.source === 'winapp2' && <Chip><Users className="size-3" /> community</Chip>}
              {c.requires_admin && <Chip>admin</Chip>}
              {c.app_open && <Chip tone="warn">app open</Chip>}
            </div>
            <div className="text-ink-3 text-xs mt-0.5 truncate">{c.description}</div>
          </div>
        </button>
        <div className="text-right shrink-0">
          <div className="num">{bytes(c.total_size)}</div>
          <div className="num text-2xs text-ink-3">{c.file_count.toLocaleString()} files</div>
        </div>
      </div>
      {open && (
        <div className="px-4 pb-4 pl-[52px] animate-fade-up">
          {c.app_open && (
            <p className="text-[13px] text-warn mb-3 flex gap-2">
              <TriangleAlert className="size-4 shrink-0 mt-0.5" /> This app is open, so files it's using right now will be skipped. Close it first for a full clean.
            </p>
          )}
          {c.warning && (
            <p className="text-[13px] text-warn mb-3 flex gap-2">
              <TriangleAlert className="size-4 shrink-0 mt-0.5" /> {c.warning}
            </p>
          )}
          <p className="text-[13px] text-ink-2 mb-3">
            <span className="text-ink font-medium">After cleaning: </span>
            {c.after_effect}
          </p>
          <ul className={cx('rounded-xl border hairline bg-shade/20 divide-y hairline [&>*]:hairline max-h-56 overflow-y-auto')} data-selectable>
            {c.files.map((f) => (
              <li key={f.path} className="flex items-center justify-between gap-3 px-3 py-1.5 text-xs">
                <span className="num text-ink-2 truncate" title={f.path}>
                  {shortPath(f.path, 90)}
                </span>
                <span className="num text-ink-3 shrink-0">{bytes(f.size)}</span>
              </li>
            ))}
          </ul>
          {c.file_count > c.files.length && <div className="text-2xs text-ink-3 mt-2">Showing the {c.files.length.toLocaleString()} largest of {c.file_count.toLocaleString()} files.</div>}
          {c.skipped_protected > 0 && <div className="text-2xs text-ink-3 mt-1">{c.skipped_protected.toLocaleString()} protected or excluded files were skipped.</div>}
        </div>
      )}
    </div>
  );
}

function Cleaning({ scan, selected, progress, onStop, stopping }: { scan: ScanSummary; selected: Set<string>; progress: Record<string, CleanProgress>; onStop: () => void; stopping: boolean }) {
  const cats = scan.categories.filter((c) => selected.has(c.rule_id));
  const total = cats.reduce((a, c) => a + c.total_size, 0);
  const done = Object.values(progress).reduce((a, p) => a + p.bytes_done, 0);
  const ratio = total ? Math.min(1, done / total) : 0;
  const started = useRef(Date.now());
  const now = useClock(true);
  const filesTotal = cats.reduce((a, c) => a + c.file_count, 0);
  const filesDone = Object.values(progress).reduce((a, p) => a + p.files_done, 0);
  const eta = etaLeft(remainingFromRate(filesDone, filesTotal, now - started.current, 1500));
  return (
    <div className="panel !rounded-3xl p-8 grid grid-cols-[auto_1fr] gap-10 items-center animate-fade-up">
      <div className="flex flex-col items-center gap-3">
        <Orb label={stopping ? 'Stopping' : 'Stop'} onClick={onStop} disabled={stopping} progress={ratio} size={120} />
        <div className="num text-ink-2 text-[13px]">{bytes(done)} of {bytes(total)}</div>
        <div className="text-ink-3 text-xs" aria-live="polite">{stopping ? 'Stopping after this file…' : eta}</div>
      </div>
      <div className="min-w-0">
        <div className="font-display text-[26px] font-semibold tracking-[-0.02em]">Cleaning junk…</div>
        <p className="text-ink-2 text-[13px] mt-1">Each file is checked again right before it moves. Stop at any time: what&apos;s done stays done and restorable.</p>
        <ul className="mt-5 space-y-2.5 max-h-[300px] overflow-y-auto pr-2">
          {cats.map((c) => {
            const p = progress[c.rule_id];
            const state = !p ? 'wait' : p.finished ? 'done' : 'run';
            return (
              <li key={c.rule_id} className="flex items-center gap-3 text-[14px]">
                <span className="size-5 grid place-items-center">
                  {state === 'done' ? <CheckCircle2 className="size-4 text-ok" /> : state === 'run' ? <Spinner className="size-4" /> : <Square className="size-3 text-ink-3" />}
                </span>
                <span className={cx('flex-1 truncate', state === 'wait' && 'text-ink-3')}>{c.name}</span>
                {state === 'run' && p && <Meter className="w-28" tone="magenta" value={(p.files_done / Math.max(1, p.total_files)) * 100} />}
                <span className="num text-ink-2 w-20 text-right">{bytes(c.total_size)}</span>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
