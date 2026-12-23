import { useEffect, useRef, useState } from 'react';
import { Check, FolderOpen, KeyRound, Loader2, ShieldAlert, Trash2, X } from 'lucide-react';
import { api } from '../services/api';
import { bytes, count, cx } from '../lib/format';
import type { InstalledApp, LeftoverResult, LeftoverScan } from '../types';
import { AdminButton } from '../components/AdminNotice';
import { useElevated } from '../lib/admin';
import { SelectBar } from '../components/ui';

type Step = 'confirm' | 'waiting' | 'scanning' | 'review' | 'removing' | 'done' | 'error';

/**
 * Deep Uninstall: run the app's own uninstaller, wait until Windows no longer
 * lists it, then offer only the leftovers that clearly belong to it.
 */
export function DeepUninstall({ app, onClose }: { app: InstalledApp; onClose: (changed: boolean) => void }) {
  const [step, setStep] = useState<Step>('confirm');
  const [error, setError] = useState('');
  const [hint, setHint] = useState('');
  const [scan, setScan] = useState<LeftoverScan | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [result, setResult] = useState<LeftoverResult | null>(null);
  const poll = useRef<number | null>(null);
  const elevated = useElevated();
  const systemWide = /\\(program files|programdata)/i.test(app.install_location ?? '');

  const stopPolling = () => {
    if (poll.current) window.clearInterval(poll.current);
    poll.current = null;
  };
  useEffect(() => stopPolling, []);

  const findLeftovers = async () => {
    stopPolling();
    setStep('scanning');
    try {
      const s = await api.scanLeftovers(app.id);
      setScan(s);
      setPicked(new Set(s.items.filter((i) => i.confident).map((i) => i.id)));
      setStep(s.items.length ? 'review' : 'done');
    } catch (e) {
      setError((e as Error).message);
      setStep('error');
    }
  };

  const start = async () => {
    setError('');
    try {
      await api.deepUninstallStart(app.id);
      setStep('waiting');
      // The uninstaller runs in its own window; watch for the app to disappear.
      poll.current = window.setInterval(async () => {
        if (!(await api.appInstalled(app.id).catch(() => true))) findLeftovers();
      }, 2500);
    } catch (e) {
      setError((e as Error).message);
      setStep('error');
    }
  };

  const finished = async () => {
    const still = await api.appInstalled(app.id).catch(() => true);
    if (still) setHint('Windows still lists the app. Finish its uninstaller, or it may have been cancelled.');
    else findLeftovers();
  };

  const remove = async () => {
    setStep('removing');
    try {
      setResult(await api.removeLeftovers(app.id, [...picked]));
      setStep('done');
    } catch (e) {
      setError((e as Error).message);
      setStep('error');
    }
  };

  const flip = (id: string) =>
    setPicked((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  const pickedBytes = (scan?.items ?? []).filter((i) => picked.has(i.id)).reduce((a, i) => a + i.size_bytes, 0);
  const canClose = step !== 'removing' && step !== 'scanning';
  const close = () => {
    stopPolling();
    onClose(step !== 'confirm');
  };

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-shade/50" role="dialog" aria-modal="true" aria-labelledby="du-title" onClick={() => canClose && close()}>
      <div className="panel dialog !rounded-3xl w-[640px] max-h-[86vh] flex flex-col p-7 relative" onClick={(e) => e.stopPropagation()}>
        {canClose && (
          <button className="absolute right-4 top-4 text-ink-3 hover:text-ink" onClick={close} aria-label="Close">
            <X className="size-4" />
          </button>
        )}
        <div className="eyebrow">Deep Uninstall</div>
        <h2 id="du-title" className="font-display text-[26px] font-semibold tracking-[-0.02em] mt-2 pr-8 truncate">
          {app.name}
        </h2>

        {step === 'confirm' && (
          <>
            <ol className="mt-5 space-y-3 text-[13px] text-ink-2">
              <li className="flex gap-3"><span className="num text-ink-3">1</span>The app's own uninstaller opens. Follow its steps.</li>
              <li className="flex gap-3"><span className="num text-ink-3">2</span>When Windows no longer lists the app, NEXORA looks for what it left behind: folders and settings named after it.</li>
              <li className="flex gap-3"><span className="num text-ink-3">3</span>You choose what goes. Folders move to the Recycle Bin, and registry keys are backed up to a .reg file first.</li>
            </ol>
            <p className="mt-4 text-xs text-ink-3">Shared folders, anything another app still uses, and Windows itself are never touched.</p>
            {systemWide && !elevated && (
              <div className="mt-4 rounded-2xl bg-shade/20 border border-fg/10 p-3 text-xs text-ink-2 flex items-center gap-3">
                <ShieldAlert className="size-4 text-warn shrink-0" />
                <p className="flex-1">{app.name} is installed for everyone on this PC. To clear its leftovers in Program Files and the system registry too, restart as administrator before you start.</p>
                <AdminButton label="Restart as admin" />
              </div>
            )}
            <div className="mt-6 flex gap-3">
              <button className="btn-primary" onClick={start} disabled={!app.can_uninstall}>
                <Trash2 className="size-4" /> Start uninstall
              </button>
              <button className="btn-ghost" onClick={close}>Cancel</button>
            </div>
            {!app.can_uninstall && <p className="mt-3 text-xs text-warn">This app has no standard uninstaller. Use Windows Settings › Apps instead.</p>}
          </>
        )}

        {step === 'waiting' && (
          <div className="mt-6">
            <div className="flex items-center gap-3 text-[14px]">
              <Loader2 className="size-4 animate-spin text-ink-2" /> Waiting for the uninstaller to finish…
            </div>
            <p className="text-[13px] text-ink-3 mt-2">Its window may be behind NEXORA. NEXORA notices automatically when the app is gone.</p>
            {hint && <p className="text-[13px] text-warn mt-3">{hint}</p>}
            <div className="mt-6 flex gap-3">
              <button className="btn-ghost" onClick={finished}>I've finished</button>
              <button className="btn-ghost" onClick={close}>Close</button>
            </div>
          </div>
        )}

        {step === 'scanning' && (
          <div className="mt-6 flex items-center gap-3 text-[14px]">
            <Loader2 className="size-4 animate-spin text-ink-2" /> Looking for leftovers…
          </div>
        )}

        {step === 'review' && scan && (
          <>
            <p className="text-[13px] text-ink-2 mt-2">
              {app.name} is uninstalled. It left {count(scan.items.length, 'item')} behind{scan.total_bytes ? `, ${bytes(scan.total_bytes)}` : ''}.
            </p>
            <SelectBar className="mt-4" total={scan.items.length} picked={picked.size} onAll={() => setPicked(new Set(scan.items.map((i) => i.id)))} onNone={() => setPicked(new Set())} />
            <ul className="mt-3 overflow-y-auto min-h-0 flex-1 rounded-2xl border border-fg/10 divide-y divide-fg/10">
              {scan.items.map((i) => (
                <li key={i.id}>
                  <label className="flex items-start gap-3 px-4 py-3 cursor-pointer">
                    <input type="checkbox" className="mt-0.5" checked={picked.has(i.id)} onChange={() => flip(i.id)} aria-label={`Remove ${i.path}`} />
                    {i.kind === 'folder' ? <FolderOpen className="size-4 mt-0.5 text-ink-3 shrink-0" /> : <KeyRound className="size-4 mt-0.5 text-ink-3 shrink-0" />}
                    <div className="flex-1 min-w-0">
                      <div className="text-[13px] font-mono break-all" data-selectable>{i.path}</div>
                      <div className={cx('text-xs mt-0.5', i.confident ? 'text-ink-3' : 'text-warn')}>
                        {i.reason}
                        {i.needs_admin && !elevated && ' · needs administrator'}
                      </div>
                    </div>
                    {i.kind === 'folder' && <span className="num text-xs text-ink-2 shrink-0">{bytes(i.size_bytes)}</span>}
                  </label>
                </li>
              ))}
            </ul>
            <div className="mt-5 flex items-center gap-3">
              <button className="btn-primary" onClick={remove} disabled={!picked.size}>
                <Trash2 className="size-4" /> Remove {count(picked.size, 'item')}
                {pickedBytes ? ` · ${bytes(pickedBytes)}` : ''}
              </button>
              <button className="btn-ghost" onClick={close}>Keep everything</button>
            </div>
          </>
        )}

        {step === 'removing' && (
          <div className="mt-6 flex items-center gap-3 text-[14px]">
            <Loader2 className="size-4 animate-spin text-ink-2" /> Removing leftovers…
          </div>
        )}

        {step === 'done' && (
          <div className="mt-5 space-y-3 text-[13px]">
            <p className="flex items-center gap-2 text-ok">
              <Check className="size-4" />
              {result ? `${count(result.removed, 'leftover')} removed${result.freed_bytes ? `, ${bytes(result.freed_bytes)} freed` : ''}.` : `${app.name} is gone and left nothing behind.`}
            </p>
            {result && result.removed > 0 && <p className="text-ink-2">Folders are in the Recycle Bin if you need them back.</p>}
            {result?.backup_file && (
              <p className="text-ink-2">
                Registry keys were backed up first. Double-click the backup to put them back.{' '}
                <button className="underline hover:text-ink" onClick={() => api.openRegistryBackups().catch(() => undefined)}>
                  Open backups
                </button>
              </p>
            )}
            {result && result.failed.length > 0 && (
              <div className="rounded-2xl bg-shade/20 border border-fg/10 p-3 text-xs text-ink-2 space-y-1">
                <p className="flex items-center gap-1.5 text-warn"><ShieldAlert className="size-3.5" /> Some items stayed:</p>
                {result.failed.slice(0, 6).map((f) => (
                  <p key={f} className="break-all">{f}</p>
                ))}
                <p className="text-ink-3">Items under Program Files, ProgramData or HKLM need administrator rights. Next time, restart NEXORA as administrator before you uninstall.</p>
              </div>
            )}
            <button className="btn-ghost mt-2" onClick={close}>Done</button>
          </div>
        )}

        {step === 'error' && (
          <div className="mt-5">
            <p className="text-[13px] text-warn">{error}</p>
            <button className="btn-ghost mt-4" onClick={close}>Close</button>
          </div>
        )}
      </div>
    </div>
  );
}
