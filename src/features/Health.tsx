import { useEffect, useState } from 'react';
import { ArrowRight, Check, RefreshCcw, RotateCcw, ShieldAlert, TriangleAlert, Wrench } from 'lucide-react';
import { api } from '../services/api';
import { useAction, useApp } from '../lib/app-state';
import { cx } from '../lib/format';
import { Chip, ConfirmButton, Dot, Ring, SectionTitle, SkeletonRows, Spinner } from '../components/ui';
import { Emblem, type Module } from '../components/Emblem';
import { AdminButton, AdminNotice } from '../components/AdminNotice';
import { useElevated } from '../lib/admin';
import type { DiagnosticCheckResult, MaintenanceTask, Section, SystemOverview } from '../types';

/** Where each kind of warning gets fixed. */
const FIX: Record<string, { section: Section; module: Module; label: string }> = {
  Storage: { section: 'cleaner', module: 'clean', label: 'Free up space' },
  Performance: { section: 'performance', module: 'perf', label: 'Review startup apps' },
  Memory: { section: 'performance', module: 'perf', label: 'See what uses memory' },
  Updates: { section: 'apps', module: 'apps', label: 'Check updates' },
  System: { section: 'health', module: 'health', label: 'Restart when convenient' },
};

export function HealthView() {
  const { go } = useApp();
  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [checks, setChecks] = useState<DiagnosticCheckResult[] | null>(null);
  const [tasks, setTasks] = useState<MaintenanceTask[]>([]);
  const [done, setDone] = useState<Record<string, string>>({});
  const { busy, run } = useAction();
  const elevated = useElevated();
  const refresh = () => {
    setChecks(null);
    api.diagnostics().then(setChecks).catch(() => setChecks([]));
  };
  useEffect(() => {
    refresh();
    api.tasks().then(setTasks).catch(() => undefined);
    api.overview().then(setOverview).catch(() => undefined);
  }, []);
  const exec = async (t: MaintenanceTask) => {
    const r = await run(t.id, () => api.runTask(t.id));
    if (r) setDone((d) => ({ ...d, [t.id]: r.message }));
    if (r && !r.success) setDone((d) => ({ ...d, [t.id]: `⚠ ${r.message}` }));
  };
  const warnings = checks?.filter((c) => c.status === 'Warning') ?? [];
  const score = checks && checks.length ? ((checks.length - warnings.length) / checks.length) * 100 : 0;
  return (
    <div className="animate-fade-up space-y-6">
      <section className="panel !rounded-3xl relative overflow-hidden p-7 flex items-center gap-8">
        <div className="absolute -left-20 -top-24 size-80 rounded-full opacity-40 pointer-events-none" style={{ background: 'radial-gradient(circle, #3be6f7, transparent 65%)' }} aria-hidden />
        <div className="relative">
          <Ring value={score} size={156} stroke={10} tone={warnings.length ? 'warn' : 'mint'}>
            <Emblem module="health" size={64} />
          </Ring>
        </div>
        <div className="relative flex-1 min-w-0">
          <div className="eyebrow mb-2">{overview ? `${overview.computer_name} · ${overview.os_name} ${overview.os_version}` : 'Reading your PC'}</div>
          <h1 className="font-display text-[32px] leading-[1.08] tracking-[-0.02em] font-semibold">
            {!checks ? 'Checking your PC…' : warnings.length === 0 ? 'Your PC is in good shape.' : warnings.length === 1 ? '1 thing could use a look.' : `${warnings.length} things could use a look.`}
          </h1>
          <p className="text-ink-2 mt-2">{checks ? `${checks.length - warnings.length} of ${checks.length} checks passed. Every check is measured on this PC, not guessed.` : 'This takes a second.'}</p>
        </div>
        <button className="btn-ghost relative self-start" onClick={refresh}>
          <RefreshCcw className="size-4" /> Recheck
        </button>
      </section>

      {warnings.length > 0 && (
        <section>
          <SectionTitle>Recommendations</SectionTitle>
          <div className="grid grid-cols-2 gap-4">
            {warnings.map((w) => {
              const f = FIX[w.category] ?? FIX.System;
              return (
                <div key={w.id} className="panel !rounded-2xl p-5 flex gap-4 items-start">
                  <Emblem module={f.module} size={44} />
                  <div className="flex-1 min-w-0">
                    <div className="font-medium">{w.title}</div>
                    <p className="text-[13px] text-ink-2 mt-1">{w.details}</p>
                    {f.section !== 'health' && (
                      <button className="btn-ghost btn-sm mt-3" onClick={() => go(f.section)}>
                        {f.label} <ArrowRight className="size-3.5" />
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      <section>
        <SectionTitle>Health checks</SectionTitle>
        {!checks ? (
          <SkeletonRows rows={4} />
        ) : (
          <div className="panel grid grid-cols-2">
            {checks.map((c, i) => (
              <div key={c.id} className={cx('p-4 flex gap-3 border-t hairline', i < 2 && 'border-t-0', i % 2 === 1 && 'border-l hairline')}>
                <div className="pt-1">{c.status === 'Warning' ? <TriangleAlert className="size-4 text-warn" /> : <Dot tone={c.status === 'Optimal' ? 'ok' : 'muted'} />}</div>
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{c.title}</span>
                    <span className="eyebrow">{c.category}</span>
                  </div>
                  <p className="text-[13px] text-ink-2 mt-0.5">{c.details}</p>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section>
        <SectionTitle>Fixes and tidy-ups</SectionTitle>
        {tasks.some((t) => t.requires_admin) && (
          <div className="mb-3">
            <AdminNotice>Repairs, drive optimizing, restore points and update fixes need administrator rights. Windows asks first, and NEXORA reopens right here.</AdminNotice>
          </div>
        )}
        <div className="panel">
          {tasks.map((t) => {
            const msg = done[t.id];
            return (
              <div key={t.id} className="flex items-center gap-4 px-4 py-3.5 border-t hairline first:border-t-0">
                <Wrench className="size-4 text-ink-3 shrink-0" />
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{t.title}</span>
                    {t.estimate && <Chip>{t.estimate}</Chip>}
                    {t.requires_admin && !elevated && <Chip><ShieldAlert className="size-3" /> admin</Chip>}
                    {t.requires_restart && <Chip tone="warn"><RotateCcw className="size-3" /> restart</Chip>}
                    {!t.reversible && <Chip tone="bad">permanent</Chip>}
                  </div>
                  <p className="text-[13px] text-ink-2 mt-0.5">{t.description}</p>
                  {msg && <p className={cx('text-xs mt-1.5', msg.startsWith('⚠') ? 'text-warn' : 'text-ok')}>{msg.replace('⚠ ', '')}</p>}
                  {msg?.startsWith('⚠') && msg.includes('administrator') && <AdminButton className="mt-2" />}
                </div>
                {t.reversible ? (
                  <button className="btn-ghost btn-sm w-24" disabled={!!busy} onClick={() => exec(t)}>
                    {busy === t.id ? <Spinner className="size-3.5" /> : msg && !msg.startsWith('⚠') ? <Check className="size-3.5 text-ok" /> : 'Run'}
                  </button>
                ) : (
                  <ConfirmButton className="btn-ghost btn-sm w-24" confirmLabel="Confirm" disabled={!!busy} onConfirm={() => exec(t)}>
                    {busy === t.id ? <Spinner className="size-3.5" /> : 'Run'}
                  </ConfirmButton>
                )}
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
