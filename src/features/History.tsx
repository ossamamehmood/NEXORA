import { useEffect, useMemo, useState } from 'react';
import { Archive, RotateCcw, Trash2 } from 'lucide-react';
import { api } from '../services/api';
import { useAction, useApp } from '../lib/app-state';
import { bytes, count, relativeTime, shortPath } from '../lib/format';
import { PcOverTime } from './PcOverTime';
import { ConfirmButton, Empty, PageHeader, SectionTitle, SelectBar, Spinner, Stat } from '../components/ui';
import type { CleanLog, QuarantineRecord } from '../types';

export function HistoryView() {
  const { settings } = useApp();
  const [records, setRecords] = useState<QuarantineRecord[] | null>(null);
  const [cleans, setCleans] = useState<CleanLog[]>([]);
  const [q, setQ] = useState('');
  const [sel, setSel] = useState<Set<string>>(new Set());
  const { busy, run } = useAction();
  const load = () => {
    api.quarantine().then((r) => { setRecords(r); setSel((s) => new Set([...s].filter((id) => r.some((x) => x.id === id)))); }).catch(() => setRecords([]));
    api.cleanHistory().then(setCleans).catch(() => undefined);
  };
  useEffect(load, []);
  const rows = useMemo(() => {
    const s = q.trim().toLowerCase();
    return (records ?? []).filter((r) => !s || r.original_path.toLowerCase().includes(s)).slice(0, 400);
  }, [records, q]);
  const total = (records ?? []).reduce((a, r) => a + r.file_size, 0);
  const selBytes = (records ?? []).filter((r) => sel.has(r.id)).reduce((a, r) => a + r.file_size, 0);
  const purge = async (ids: string[] | null) => {
    const r = await run('purge', () => api.deleteQuarantinedMany(ids), (x) => (x.failed ? `Freed ${bytes(x.bytes)}. ${count(x.failed, 'file')} couldn't be removed right now.` : `Freed ${bytes(x.bytes)}. Those files are gone for good.`));
    if (r) { setSel(new Set()); load(); }
  };
  const stillRestorable = (id: string | null) => !!id && (records ?? []).some((r) => r.quarantined_path.includes(id));

  return (
    <div className="animate-fade-up space-y-6">
      <PageHeader module="history" eyebrow="History" title="What changed, and what you can restore" description={`Cleaned files stay here for ${settings?.keep_quarantine_days ?? 14} days, then they're removed for good. Restore puts a file back exactly where it was.`} />

      <section className="panel !rounded-2xl p-5 grid grid-cols-4 gap-6">
        <Stat label="Freed in total" value={bytes(cleans.reduce((a, c) => a + c.cleaned_bytes, 0))} />
        <Stat label="Files cleaned" value={cleans.reduce((a, c) => a + c.cleaned_files, 0).toLocaleString()} />
        <Stat label="Clean-ups" value={cleans.length} sub={cleans[0] ? `last ${relativeTime(cleans[0].timestamp)}` : 'none yet'} />
        <Stat label="Restorable now" value={bytes(total)} sub={count(records?.length ?? 0, 'file')} />
      </section>

      <PcOverTime />

      <section>
        <SectionTitle action={<span className="num text-xs text-ink-3">{count(records?.length ?? 0, 'file')} · {bytes(total)}</span>}>Quarantine</SectionTitle>
        <div className="panel">
          {records && records.length > 0 && (
            <div className="p-3 border-b hairline space-y-3">
              <input className="field" placeholder="Filter by path" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Filter quarantine" />
              <div className="flex flex-wrap items-center gap-3">
                <SelectBar total={records.length} picked={sel.size} disabled={busy === 'purge'} onAll={() => setSel(new Set(records.map((r) => r.id)))} onNone={() => setSel(new Set())} />
                <span className="flex-1" />
                {sel.size > 0 && (
                  <ConfirmButton confirmLabel={`Delete ${count(sel.size, 'file')} for good`} className="btn-ghost btn-sm" disabled={busy === 'purge'} onConfirm={() => purge([...sel])}>
                    <Trash2 className="size-3.5" /> Delete selected · {bytes(selBytes)}
                  </ConfirmButton>
                )}
                <ConfirmButton confirmLabel="Yes, delete everything" className="btn-ghost btn-sm" disabled={busy === 'purge'} onConfirm={() => purge(null)}>
                  <Trash2 className="size-3.5" /> Delete all · {bytes(total)}
                </ConfirmButton>
              </div>
              <p className="text-2xs text-ink-3">Deleting frees the disk space for good and these files can't be restored afterwards. Your totals above stay.</p>
            </div>
          )}
          {!records ? (
            <div className="p-6 grid place-items-center"><Spinner /></div>
          ) : !records.length ? (
            <Empty icon={<Archive className="size-5" />} title="Quarantine is empty" body="When you clean with “keep a restorable copy”, files appear here until they expire." />
          ) : (
            <ul className="max-h-[420px] overflow-y-auto">
              {rows.map((r) => (
                <li key={r.id} className="flex items-center gap-4 px-4 py-2.5 border-t hairline first:border-t-0">
                  <input type="checkbox" checked={sel.has(r.id)} onChange={() => setSel((s) => { const n = new Set(s); if (n.has(r.id)) n.delete(r.id); else n.add(r.id); return n; })} aria-label={`Select ${r.original_path}`} />
                  <div className="flex-1 min-w-0">
                    <div className="num text-[13px] truncate" title={r.original_path} data-selectable>{shortPath(r.original_path, 100)}</div>
                    <div className="text-2xs text-ink-3 mt-0.5">{relativeTime(r.timestamp)}</div>
                  </div>
                  <span className="num text-[13px] text-ink-2">{bytes(r.file_size)}</span>
                  <button className="btn-ghost btn-sm" disabled={busy === r.id} onClick={async () => { const ok = await run(r.id, () => api.restore(r.id), 'Restored to its original location'); if (ok !== undefined) load(); }}>
                    <RotateCcw className="size-3.5" /> Restore
                  </button>
                  <ConfirmButton confirmLabel="Delete for good" className="btn-ghost btn-sm" onConfirm={async () => { await run(r.id, () => api.deleteQuarantined(r.id)); load(); }}>
                    <Trash2 className="size-3.5" />
                  </ConfirmButton>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <section>
        <SectionTitle>Clean-ups</SectionTitle>
        <div className="panel">
          {!cleans.length ? (
            <div className="p-5 text-ink-3 text-[13px]">No clean-ups yet.</div>
          ) : (
            <table className="w-full text-[13px]">
              <tbody>
                {cleans.slice(0, 30).map((c) => (
                  <tr key={c.id} className="border-t hairline first:border-t-0">
                    <td className="py-2.5 pl-4 text-ink-2">{new Date(c.timestamp).toLocaleString()}</td>
                    <td className="py-2.5 num text-right">{bytes(c.cleaned_bytes)}</td>
                    <td className="py-2.5 num text-right text-ink-2">{count(c.cleaned_files, 'file')}</td>
                    <td className="py-2.5 pr-4 text-right text-ink-3 text-xs">{stillRestorable(c.quarantine_id) ? 'restorable' : 'deleted'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </section>
    </div>
  );
}
