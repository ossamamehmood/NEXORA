import { useState } from 'react';
import { Cpu, RefreshCw, ShieldCheck } from 'lucide-react';
import { api } from '../services/api';
import { notifyAway } from '../lib/notify';
import { useApp } from '../lib/app-state';
import { useElevated } from '../lib/admin';
import { bytes } from '../lib/format';
import { AdminButton } from '../components/AdminNotice';
import { Empty, SelectBar, Spinner } from '../components/ui';
import type { DriverUpdate } from '../types';

/** Driver updates offered by Windows Update, installed only when you pick them. */
export function Drivers() {
  const { toast } = useApp();
  const elevated = useElevated();
  const [list, setList] = useState<DriverUpdate[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [installing, setInstalling] = useState(false);

  const check = async () => {
    setChecking(true);
    try {
      const l = await api.driverUpdates();
      setList(l);
      setPicked(new Set());
    } catch (e) {
      toast((e as Error).message, 'error');
      setList([]);
    } finally {
      setChecking(false);
    }
  };
  const install = async () => {
    setInstalling(true);
    try {
      const r = await api.installDrivers([...picked]);
      notifyAway('Drivers', r.message);
      toast(r.message, r.success ? undefined : 'error');
      if (r.success) await check();
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setInstalling(false);
    }
  };

  return (
    <div className="panel">
      <div className="px-4 py-3 border-b hairline flex items-center gap-3">
        <p className="flex-1 text-[13px] text-ink-2">
          Only drivers Microsoft tested and Windows Update offers for this PC, the same as Settings &gt; Windows Update &gt; Optional updates. NEXORA never downloads drivers from other websites, never installs one you didn't pick, and makes a restore point first.
        </p>
        <button className="btn-ghost btn-sm" onClick={check} disabled={checking || installing}>
          {checking ? <Spinner className="size-3.5" /> : <RefreshCw className="size-3.5" />} {list ? 'Check again' : 'Check for driver updates'}
        </button>
      </div>
      {!list ? (
        <Empty icon={<Cpu className="size-5" />} title={checking ? 'Asking Windows Update…' : 'Check when you like'} body="Takes about a minute. Graphics card drivers from NVIDIA, AMD or Intel's own apps are usually newer; use those apps for games." />
      ) : list.length === 0 ? (
        <Empty icon={<ShieldCheck className="size-5" />} title="Your drivers are up to date" body="Windows Update has no newer drivers for this PC right now." />
      ) : (
        <>
          <SelectBar className="px-4 py-2 border-t hairline" total={list.length} picked={picked.size} disabled={installing} onAll={() => setPicked(new Set(list.map((d) => d.id)))} onNone={() => setPicked(new Set())} />
          <ul>
            {list.map((d) => (
              <li key={d.id} className="flex items-center gap-4 px-4 py-3 border-t hairline first:border-t-0">
                <input
                  type="checkbox"
                  checked={picked.has(d.id)}
                  onChange={() => setPicked((p) => { const n = new Set(p); if (n.has(d.id)) n.delete(d.id); else n.add(d.id); return n; })}
                  aria-label={`Install ${d.title}`}
                  disabled={installing}
                />
                <div className="flex-1 min-w-0">
                  <div className="font-medium truncate">{d.title}</div>
                  <div className="text-2xs text-ink-3">{[d.class, d.manufacturer, d.date && `dated ${d.date}`].filter(Boolean).join(' · ')}</div>
                </div>
                <span className="num text-xs text-ink-3">{d.size_bytes ? bytes(d.size_bytes) : ''}</span>
              </li>
            ))}
          </ul>
          <div className="px-4 py-3 border-t hairline flex items-center gap-3">
            {elevated ? (
              <button className="btn-primary btn-sm" onClick={install} disabled={!picked.size || installing}>
                {installing ? <Spinner className="size-3.5" /> : <Cpu className="size-3.5" />} {installing ? 'Installing…' : `Install ${picked.size || ''} selected`}
              </button>
            ) : (
              <AdminButton />
            )}
            <span className="text-xs text-ink-3">If a driver causes trouble, roll it back in Device Manager or with the restore point.</span>
          </div>
        </>
      )}
    </div>
  );
}
