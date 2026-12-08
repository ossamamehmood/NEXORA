import { useEffect, useState } from 'react';
import { Check, RefreshCcw, RotateCcw, ShieldAlert, TriangleAlert, Wrench } from 'lucide-react';
import { api } from '../services/api';
import { useAction } from '../lib/app-state';
import { cx } from '../lib/format';
import { Chip, ConfirmButton, Dot, PageHeader, SectionTitle, SkeletonRows, Spinner } from '../components/ui';
import type { DiagnosticCheckResult, MaintenanceTask } from '../types';

export function MaintenanceView() {
  const [checks, setChecks] = useState<DiagnosticCheckResult[] | null>(null);
  const [tasks, setTasks] = useState<MaintenanceTask[]>([]);
  const [done, setDone] = useState<Record<string, string>>({});
  const { busy, run } = useAction();
  const refresh = () => {
    setChecks(null);
    api.diagnostics().then(setChecks).catch(() => setChecks([]));
  };
  useEffect(() => {
    refresh();
    api.tasks().then(setTasks).catch(() => undefined);
  }, []);
  const exec = async (t: MaintenanceTask) => {
    const r = await run(t.id, () => api.runTask(t.id));
    if (r) setDone((d) => ({ ...d, [t.id]: r.message }));
    if (r && !r.success) setDone((d) => ({ ...d, [t.id]: `⚠ ${r.message}` }));
  };
  return (
    <div className="animate-fade-up space-y-6">
      <PageHeader eyebrow="Maintenance" title="Health checks and quick fixes" description="Every check is measured on this PC. Every fix runs the official Windows tool, and says up front if it needs administrator rights or can't be undone.">
        <button className="btn-ghost" onClick={refresh}>
          <RefreshCcw className="size-4" /> Recheck
        </button>
      </PageHeader>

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
        <div className="panel">
          {tasks.map((t) => {
            const msg = done[t.id];
            return (
              <div key={t.id} className="flex items-center gap-4 px-4 py-3.5 border-t hairline first:border-t-0">
                <Wrench className="size-4 text-ink-3 shrink-0" />
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{t.title}</span>
                    {t.requires_admin && <Chip><ShieldAlert className="size-3" /> admin</Chip>}
                    {t.requires_restart && <Chip tone="warn"><RotateCcw className="size-3" /> restart</Chip>}
                    {!t.reversible && <Chip tone="bad">permanent</Chip>}
                  </div>
                  <p className="text-[13px] text-ink-2 mt-0.5">{t.description}</p>
                  {msg && <p className={cx('text-xs mt-1.5', msg.startsWith('⚠') ? 'text-warn' : 'text-ok')}>{msg.replace('⚠ ', '')}</p>}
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
