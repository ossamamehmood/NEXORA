import { useEffect, useState } from 'react';
import { HardDrive, TriangleAlert } from 'lucide-react';
import { api } from '../services/api';
import { notifyAway } from '../lib/notify';
import { clearBusy, setBusy } from '../lib/busy';
import { useApp } from '../lib/app-state';
import { useElevated } from '../lib/admin';
import { bytes, cx } from '../lib/format';
import { AdminButton } from '../components/AdminNotice';
import { SelectBar, Spinner } from '../components/ui';
import type { CleanupHandler } from '../types';

/** Windows' own Disk Cleanup ("Clean up system files"), run for the items you pick. */
export function DiskCleanupPanel() {
  const { toast } = useApp();
  const elevated = useElevated();
  const [list, setList] = useState<CleanupHandler[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [running, setRunning] = useState(false);
  const [freed, setFreed] = useState<number | null>(null);

  useEffect(() => {
    api
      .diskCleanupList()
      .then((l) => {
        setList(l);
        setPicked(new Set(l.filter((h) => h.default_on).map((h) => h.id)));
      })
      .catch(() => setList([]));
  }, []);

  const known = (list ?? []).filter((h) => picked.has(h.id)).reduce((a, h) => a + (h.size_bytes ?? 0), 0);
  const toggle = (id: string) =>
    setPicked((p) => {
      const n = new Set(p);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });
  const run = async () => {
    setRunning(true);
    setBusy({ owner: 'cleaner', label: 'Deep disk cleanup is running.' });
    try {
      const r = await api.runDiskCleanup([...picked]);
      if (r.success) {
        setFreed(r.freed_bytes);
        notifyAway('Deep disk cleanup finished', r.freed_bytes > 0 ? `${bytes(r.freed_bytes)} freed.` : 'Done. There was little left to remove.');
        toast(r.freed_bytes > 0 ? `Windows Disk Cleanup freed ${bytes(r.freed_bytes)}` : 'Windows Disk Cleanup finished. There was little left to remove.');
      } else toast(r.message, 'error');
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setRunning(false);
      clearBusy('cleaner');
    }
  };

  if (list && list.length === 0) return null;
  return (
    <section className="panel mt-6" aria-label="Windows Disk Cleanup">
      <div className="flex items-start gap-4 px-5 py-4 border-b hairline">
        <div className="size-10 rounded-lg grid place-items-center border hairline text-ink-2 shrink-0"><HardDrive className="size-5" /></div>
        <div className="flex-1 min-w-0">
          <div className="font-display text-lg font-semibold">Deep disk cleanup</div>
          <p className="text-[13px] text-ink-2 mt-0.5 max-w-[78ch]">
            The same items as Windows Disk Cleanup's "Clean up system files": update leftovers, Delivery Optimization files, crash dumps, old upgrade files and more. Windows itself does the removing, quietly in the background with no extra windows, so it's exactly as safe as the built-in tool. Usually 5 to 30 minutes.
          </p>
        </div>
        <div className="text-right shrink-0">
          <div className="num text-xl font-medium">{freed !== null ? `${bytes(freed)} freed` : known ? `${bytes(known)}+` : ''}</div>
          {freed === null && known > 0 && <div className="text-2xs text-ink-3">measured so far</div>}
        </div>
      </div>
      {!list ? (
        <div className="p-5 text-[13px] text-ink-2 flex items-center gap-2"><Spinner className="size-3.5" /> Measuring…</div>
      ) : (
        <>
        <SelectBar className="px-5 py-2 border-t hairline" total={list.length} picked={picked.size} disabled={running} onAll={() => setPicked(new Set(list.map((h) => h.id)))} onNone={() => setPicked(new Set())} />
        <ul className="grid grid-cols-2">
          {list.map((h) => (
            <li key={h.id} className="border-t hairline px-5 py-3 [&:nth-child(-n+2)]:border-t-0 odd:border-r">
              <label className="flex items-start gap-3 cursor-pointer">
                <input type="checkbox" className="mt-0.5" checked={picked.has(h.id)} onChange={() => toggle(h.id)} disabled={running} />
                <span className="flex-1 min-w-0">
                  <span className="flex items-center gap-2 text-[13px] font-medium">
                    {h.label}
                    {h.size_bytes ? <span className="num text-ink-3 font-normal">{bytes(h.size_bytes)}</span> : null}
                  </span>
                  <span className={cx('block text-xs mt-0.5', h.default_on ? 'text-ink-3' : 'text-warn')}>
                    {!h.default_on && <TriangleAlert className="inline size-3 mr-1 -mt-0.5" />}
                    {h.note}
                  </span>
                </span>
              </label>
            </li>
          ))}
        </ul>
        </>
      )}
      <div className="flex items-center gap-3 px-5 py-3 border-t hairline">
        {elevated ? (
          <button className="btn-primary btn-sm" onClick={run} disabled={running || !picked.size}>
            {running ? <Spinner className="size-3.5" /> : <HardDrive className="size-3.5" />} {running ? 'Windows is cleaning…' : 'Run deep disk cleanup'}
          </button>
        ) : (
          <AdminButton />
        )}
        <span className="text-xs text-ink-3">{elevated ? 'Runs out of sight. You can keep using your PC.' : 'Windows only lets Disk Cleanup remove system files with administrator rights.'}</span>
      </div>
    </section>
  );
}
