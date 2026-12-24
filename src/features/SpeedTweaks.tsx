import { useEffect, useState } from 'react';
import { Check, ClipboardCopy, Gauge, RotateCcw, Sparkles, Upload } from 'lucide-react';
import { api } from '../services/api';
import { useApp, usePoll } from '../lib/app-state';
import { useElevated } from '../lib/admin';
import { bytes, cx } from '../lib/format';
import { AdminButton } from '../components/AdminNotice';
import { Spinner, Toggle } from '../components/ui';
import type { TweakStatus } from '../types';

const CATEGORIES = ['Speed', 'Privacy', 'Ads and suggestions', 'Explorer', 'Gaming', 'Disk'];

/** One-click Windows speed tweaks with undo, plus the smart throttling switch. */
export function SpeedTweaks() {
  const { toast, settings, updateSettings } = useApp();
  const elevated = useElevated();
  const [list, setList] = useState<TweakStatus[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [throttle] = usePoll(api.throttleStatus, 5000);
  const [importing, setImporting] = useState(false);
  const [text, setText] = useState('');

  useEffect(() => {
    api.tweaks().then(setList).catch(() => setList([]));
  }, []);

  const act = async (t: TweakStatus, apply: boolean) => {
    setBusy(t.id);
    try {
      setList(await (apply ? api.applyTweak(t.id) : api.undoTweak(t.id)));
      toast(apply ? `${t.title}: done. ${t.effect}` : `${t.title}: put back the way it was.`);
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setBusy(null);
    }
  };
  const copySetup = async () => {
    try {
      await navigator.clipboard.writeText(await api.exportTweakSetup());
      toast('Setup copied. Paste it somewhere safe, then use "Apply a saved setup" on a new PC.');
    } catch (e) {
      toast((e as Error).message || "Couldn't copy.", 'error');
    }
  };
  const applySetup = async () => {
    setBusy('import');
    try {
      const r = await api.importTweakSetup(text);
      setList(await api.tweaks());
      setText('');
      setImporting(false);
      toast(`Applied ${r.applied}. ${r.already ? `${r.already} were already on. ` : ''}${r.skipped ? `${r.skipped} skipped (needs admin or unknown).` : ''}`.trim());
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setBusy(null);
    }
  };
  const pending = (list ?? []).filter((t) => !t.applied && (!t.admin || elevated));
  const applyAll = async () => {
    for (const t of pending) await act(t, true);
  };

  return (
    <div className="space-y-5">
      <section className="panel p-5 flex items-start gap-4">
        <div className="size-10 rounded-lg grid place-items-center border hairline text-ink-2 shrink-0"><Gauge className="size-5" /></div>
        <div className="flex-1">
          <div className="font-display text-lg font-semibold">Smart background throttling</div>
          <p className="text-[13px] text-ink-2 mt-0.5 max-w-[78ch]">
            When your PC is overloaded, the app you're using keeps its speed: heavy background apps get Windows' own Efficiency mode and lower priority for a while, then go back automatically when things calm down. Nothing is closed. Windows, security, music, call and streaming apps are never slowed.
          </p>
          {throttle && (
            <p className="text-xs text-ink-3 mt-2 num">
              {throttle.slowed_now.length ? `Slowing now: ${throttle.slowed_now.join(', ')}. ` : ''}
              {throttle.times_helped ? `Stepped in ${throttle.times_helped} times since NEXORA started.` : 'Nothing has needed slowing yet.'}
            </p>
          )}
        </div>
        <Toggle checked={settings?.smart_throttle ?? true} onChange={(v) => updateSettings({ smart_throttle: v })} label="Smart background throttling" />
      </section>

      <section className="panel">
        <div className="flex items-center gap-3 px-5 py-4 border-b hairline">
          <div className="flex-1">
            <div className="font-display text-lg font-semibold">Windows tweaks</div>
            <p className="text-[13px] text-ink-2">Built-in Windows settings that make slower PCs feel faster. Each one saves the old value, so Undo puts it back exactly.</p>
          </div>
          <button className="btn-ghost btn-sm" onClick={copySetup} title="Copy the list of tweaks that are on right now"><ClipboardCopy className="size-3.5" /> Copy my setup</button>
          <button className="btn-ghost btn-sm" onClick={() => setImporting((v) => !v)}><Upload className="size-3.5" /> Apply a saved setup</button>
          {pending.length > 1 && (
            <button className="btn-primary btn-sm" onClick={applyAll} disabled={!!busy}>
              <Sparkles className="size-3.5" /> Apply all {pending.length}
            </button>
          )}
        </div>
        {importing && (
          <div className="px-5 py-4 border-b hairline space-y-3">
            <textarea className="field w-full h-24 font-mono text-xs" placeholder="Paste a setup you copied from NEXORA" value={text} onChange={(e) => setText(e.target.value)} aria-label="Saved setup" />
            <div className="flex gap-2">
              <button className="btn-primary btn-sm" onClick={applySetup} disabled={!text.trim() || busy === 'import'}>{busy === 'import' ? <Spinner className="size-3.5" /> : <Sparkles className="size-3.5" />} Apply</button>
              <button className="btn-ghost btn-sm" onClick={() => setImporting(false)}>Cancel</button>
            </div>
            <p className="text-xs text-ink-3">Only tweaks built into NEXORA are applied, each with its own Undo. Anything else in the text is ignored.</p>
          </div>
        )}
        {!list ? (
          <div className="p-5 text-[13px] text-ink-2 flex items-center gap-2"><Spinner className="size-3.5" /> Checking…</div>
        ) : (
          <div>
            {CATEGORIES.filter((c) => list.some((t) => t.category === c)).map((cat) => (
              <div key={cat}>
                <div className="px-5 py-2 text-2xs uppercase tracking-wider text-ink-3 bg-fg/[0.03] border-t hairline">{cat}</div>
                <ul>
            {list.filter((t) => t.category === cat).map((t) => (
              <li key={t.id} className="flex items-start gap-4 px-5 py-4 border-t hairline first:border-t-0">
                <span className={cx('mt-0.5 size-6 rounded-full grid place-items-center shrink-0', t.applied ? 'bg-ok/20 text-ok' : 'bg-fg/10 text-ink-3')}>
                  {t.applied ? <Check className="size-3.5" /> : <span className="size-1.5 rounded-full bg-current" />}
                </span>
                <div className="flex-1 min-w-0">
                  <div className="font-medium flex items-center gap-2">
                    {t.title}
                    {t.frees_bytes ? <span className="num text-xs text-ok font-normal">frees {bytes(t.frees_bytes)}</span> : null}
                  </div>
                  <p className="text-[13px] text-ink-2 mt-0.5">{t.body}</p>
                  <p className="text-xs text-ink-3 mt-1">{t.effect}</p>
                </div>
                <div className="shrink-0">
                  {t.applied ? (
                    t.undoable ? (
                      <button className="btn-ghost btn-sm" disabled={!!busy} onClick={() => act(t, false)}>
                        {busy === t.id ? <Spinner className="size-3.5" /> : <RotateCcw className="size-3.5" />} Undo
                      </button>
                    ) : (
                      <span className="text-xs text-ok">Already set</span>
                    )
                  ) : t.admin && !elevated ? (
                    <AdminButton label="Needs admin" />
                  ) : (
                    <button className="btn-ghost btn-sm" disabled={!!busy} onClick={() => act(t, true)}>
                      {busy === t.id ? <Spinner className="size-3.5" /> : <Sparkles className="size-3.5" />} Apply
                    </button>
                  )}
                </div>
              </li>
            ))}
                </ul>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
