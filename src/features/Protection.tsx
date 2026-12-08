import { useEffect, useState } from 'react';
import { Check, ExternalLink, RefreshCcw, ShieldCheck, TriangleAlert, X } from 'lucide-react';
import { api } from '../services/api';
import { useAction } from '../lib/app-state';
import { cx } from '../lib/format';
import { Emblem } from '../components/Emblem';
import { Orb } from '../components/Orb';
import { SectionTitle, SkeletonRows } from '../components/ui';
import type { ProtectionStatus } from '../types';

function days(n: number | null, never = 'never') {
  if (n === null) return never;
  if (n === 0) return 'today';
  return n === 1 ? 'yesterday' : `${n} days ago`;
}

function Fact({ label, value, ok }: { label: string; value: string; ok: boolean | null }) {
  return (
    <div className="flex items-center gap-3 px-5 py-3.5 border-t hairline first:border-t-0">
      <span className={cx('size-6 rounded-full grid place-items-center', ok === null ? 'bg-white/10 text-ink-3' : ok ? 'bg-ok/15 text-ok' : 'bg-warn/15 text-warn')}>
        {ok === null ? <span className="text-xs">?</span> : ok ? <Check className="size-3.5" /> : <TriangleAlert className="size-3.5" />}
      </span>
      <span className="flex-1">{label}</span>
      <span className="text-ink-2 text-[13px]">{value}</span>
    </div>
  );
}

export function ProtectionView() {
  const [status, setStatus] = useState<ProtectionStatus | null>(null);
  const [scanMsg, setScanMsg] = useState('');
  const { busy, run } = useAction();
  const load = () => {
    setStatus(null);
    api.protection().then(setStatus).catch(() => setStatus({ defender_available: false, realtime_protection: null, signature_age_days: null, quick_scan_age_days: null, tamper_protection: null, products: [], verdict: 'unknown', summary: 'Could not read Windows Security.' }));
  };
  useEffect(load, []);

  const scan = async () => {
    const r = await run('scan', () => api.quickScan());
    if (r) {
      setScanMsg(r);
      load();
    }
  };

  const tone = status?.verdict === 'protected' ? 'Protected' : status?.verdict === 'attention' ? 'Needs a look' : 'Unknown';

  return (
    <div className="animate-fade-up space-y-6">
      <section className="panel !rounded-3xl relative overflow-hidden p-8 grid grid-cols-[1fr_auto] gap-8 items-center">
        <div className="absolute -right-24 -top-24 size-96 rounded-full blur-3xl opacity-40" style={{ background: 'radial-gradient(circle, #3be6f7, #2a6bff 45%, transparent 70%)' }} aria-hidden />
        <div className="relative flex items-center gap-6">
          <Emblem module="protect" size={88} glow />
          <div className="min-w-0">
            <div className="eyebrow mb-2">Protection</div>
            <h1 className={cx('font-display text-[34px] leading-none tracking-[-0.02em] font-semibold', status?.verdict === 'attention' && 'text-warn')}>{status ? tone : 'Checking…'}</h1>
            <p className="text-ink-2 mt-3 max-w-[52ch]">{status?.summary ?? 'Reading Windows Security. NEXORA works with the antivirus you already have and never replaces it.'}</p>
          </div>
        </div>
        <div className="relative flex flex-col items-center gap-3">
          <Orb label={busy === 'scan' ? 'Scanning' : 'Scan'} onClick={scan} busy={busy === 'scan'} disabled={!status?.defender_available || !!busy} size={112} tone="cyan" />
          <span className="text-2xs text-ink-3">{status && !status.defender_available ? 'Needs Microsoft Defender' : 'Defender quick scan'}</span>
        </div>
      </section>

      {scanMsg && (
        <div className="panel !rounded-2xl px-5 py-3 text-[13px] flex items-center gap-2">
          <ShieldCheck className="size-4 text-ok" /> {scanMsg}
          <button className="ml-auto text-ink-3 hover:text-white" onClick={() => setScanMsg('')} aria-label="Dismiss"><X className="size-3.5" /></button>
        </div>
      )}

      <div className="grid grid-cols-2 gap-5 items-start">
        <section>
          <SectionTitle action={<button className="text-xs text-ink-2 hover:text-white flex items-center gap-1" onClick={load}><RefreshCcw className="size-3" /> Refresh</button>}>Microsoft Defender</SectionTitle>
          {!status ? (
            <SkeletonRows rows={4} />
          ) : !status.defender_available ? (
            <div className="panel p-5 text-[13px] text-ink-2">Defender isn&apos;t reporting on this PC. That&apos;s normal when another antivirus is in charge.</div>
          ) : (
            <div className="panel">
              <Fact label="Real-time protection" value={status.realtime_protection === null ? 'unknown' : status.realtime_protection ? 'on' : 'off'} ok={status.realtime_protection} />
              <Fact label="Virus definitions" value={`updated ${days(status.signature_age_days, 'unknown')}`} ok={status.signature_age_days === null ? null : status.signature_age_days <= 3} />
              <Fact label="Last quick scan" value={days(status.quick_scan_age_days)} ok={status.quick_scan_age_days === null ? false : status.quick_scan_age_days <= 7} />
              <Fact label="Tamper protection" value={status.tamper_protection === null ? 'unknown' : status.tamper_protection ? 'on' : 'off'} ok={status.tamper_protection} />
            </div>
          )}
        </section>

        <section>
          <SectionTitle>Antivirus on this PC</SectionTitle>
          {!status ? (
            <SkeletonRows rows={2} />
          ) : status.products.length === 0 ? (
            <div className="panel p-5 text-[13px] text-ink-2">Windows didn&apos;t list any antivirus products. Windows Server editions don&apos;t report this.</div>
          ) : (
            <div className="panel">
              {status.products.map((p) => (
                <Fact key={p.name} label={p.name} value={!p.enabled ? 'off' : p.up_to_date ? 'on, up to date' : 'on, out of date'} ok={p.enabled && p.up_to_date} />
              ))}
            </div>
          )}
          <button className="btn-ghost mt-4" onClick={() => api.openSecurity().catch(() => undefined)}>
            Open Windows Security <ExternalLink className="size-3.5" />
          </button>
          <p className="text-xs text-ink-3 mt-3 max-w-[52ch]">NEXORA only reads this status and starts Defender&apos;s own quick scan. It never turns protection off or changes its settings.</p>
        </section>
      </div>
    </div>
  );
}
