import { useState } from 'react';
import { ShieldCheck } from 'lucide-react';
import { restartAsAdmin, useElevated } from '../lib/admin';
import { useApp } from '../lib/app-state';
import { cx } from '../lib/format';
import { Spinner } from './ui';

/** "Restart as administrator" button. Hidden when NEXORA already has the rights. */
export function AdminButton({ className, label = 'Restart as administrator' }: { className?: string; label?: string }) {
  const elevated = useElevated();
  const { section, toast } = useApp();
  const [busy, setBusy] = useState(false);
  if (elevated) return null;
  const go = async () => {
    setBusy(true);
    try {
      await restartAsAdmin(section);
    } catch (e) {
      toast((e as Error).message, 'info');
      setBusy(false);
    }
  };
  return (
    <button className={cx('btn-ghost btn-sm', className)} onClick={go} disabled={busy} title="Windows asks before NEXORA gets administrator rights. Anything Game Mode changed is put back first.">
      {busy ? <Spinner className="size-3.5" /> : <ShieldCheck className="size-3.5" />} {label}
    </button>
  );
}

/** One-line explanation with the restart button, for pages with admin-only actions. */
export function AdminNotice({ children }: { children: React.ReactNode }) {
  const elevated = useElevated();
  if (elevated) return null;
  return (
    <div className="panel !rounded-2xl px-4 py-3 flex items-center gap-3 text-[13px]">
      <ShieldCheck className="size-4 text-indigo shrink-0" />
      <p className="flex-1 text-ink-2">{children}</p>
      <AdminButton />
    </div>
  );
}
