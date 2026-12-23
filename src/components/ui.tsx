import { useState, type ReactNode } from 'react';
import { AlertTriangle, CheckCircle2, Info, Loader2, X } from 'lucide-react';
import { cx } from '../lib/format';
import { useApp } from '../lib/app-state';
import { Emblem, type Module } from './Emblem';

export function PageHeader({ eyebrow, title, children, description, module }: { eyebrow: string; title: string; description?: string; children?: ReactNode; module?: Module }) {
  return (
    <header className="flex items-end justify-between gap-6 pb-7">
      <div className="min-w-0 flex items-start gap-4">
        {module && <Emblem module={module} size={52} glow />}
        <div className="min-w-0">
          <div className="eyebrow mb-1.5">{eyebrow}</div>
          <h1 className="font-display text-[30px] leading-[1.05] tracking-[-0.025em] font-semibold">{title}</h1>
          {description && <p className="mt-2 text-ink-2 max-w-[64ch] leading-relaxed">{description}</p>}
        </div>
      </div>
      {children && <div className="flex items-center gap-2 shrink-0">{children}</div>}
    </header>
  );
}

export function SectionTitle({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-center justify-between mb-3">
      <h2 className="text-[13px] font-semibold text-ink tracking-[-0.005em]">{children}</h2>
      {action}
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return <Loader2 className={cx('size-4 animate-spin', className)} aria-hidden />;
}

export function Toggle({ checked, onChange, disabled, label }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx(
        'relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors duration-150 disabled:opacity-40 disabled:cursor-not-allowed',
        checked ? 'bg-gradient-to-r from-indigo to-magenta border-transparent' : 'bg-shade/30 border-fg/15',
      )}
    >
      <span className={cx('inline-block size-3.5 rounded-full bg-white shadow transition-transform duration-150', checked ? 'translate-x-[18px]' : 'translate-x-[2px]')} />
    </button>
  );
}

export function Tabs<T extends string>({ value, onChange, items }: { value: T; onChange: (v: T) => void; items: Array<{ id: T; label: string; count?: number }> }) {
  return (
    <div role="tablist" className="inline-flex items-center gap-1 p-1 rounded-full bg-shade/25 border border-fg/10">
      {items.map((it) => (
        <button
          key={it.id}
          role="tab"
          aria-selected={value === it.id}
          onClick={() => onChange(it.id)}
          className={cx(
            'h-7 px-3.5 rounded-full text-[13px] font-medium transition-colors',
            value === it.id ? 'bg-fg/15 text-ink shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]' : 'text-ink-2 hover:text-ink',
          )}
        >
          {it.label}
          {it.count != null && <span className="num ml-1.5 text-ink-3 text-xs">{it.count}</span>}
        </button>
      ))}
    </div>
  );
}

const STATUS = {
  ok: 'text-ok border-ok/30 bg-ok/10',
  warn: 'text-warn border-warn/30 bg-warn/10',
  bad: 'text-bad border-bad/30 bg-bad/10',
  info: 'text-indigo border-indigo/30 bg-indigo/10',
  muted: 'text-ink-3 hairline',
  game: 'text-magenta border-magenta/30 bg-magenta/10',
} as const;

export function Chip({ tone = 'muted', children }: { tone?: keyof typeof STATUS; children: ReactNode }) {
  return <span className={cx('chip', STATUS[tone])}>{children}</span>;
}

export function Dot({ tone }: { tone: 'ok' | 'warn' | 'bad' | 'muted' | 'game' }) {
  const c = { ok: 'bg-ok', warn: 'bg-warn', bad: 'bg-bad', muted: 'bg-ink-3', game: 'bg-magenta' }[tone];
  return <span className={cx('inline-block size-1.5 rounded-full', c)} aria-hidden />;
}

/** Thin horizontal meter. */
export function Meter({ value, tone = 'indigo', className }: { value: number; tone?: 'indigo' | 'mint' | 'warn' | 'bad' | 'magenta'; className?: string }) {
  const c = { indigo: 'bg-indigo', mint: 'bg-mint', warn: 'bg-warn', bad: 'bg-bad', magenta: 'bg-magenta' }[tone];
  return (
    <div className={cx('h-1.5 rounded-full bg-fg/10 overflow-hidden', className)} role="meter" aria-valuenow={Math.round(value)} aria-valuemin={0} aria-valuemax={100}>
      <div className={cx('h-full rounded-full transition-[width] duration-500', c)} style={{ width: `${Math.max(0, Math.min(100, value))}%` }} />
    </div>
  );
}

/** Circular gauge drawn in SVG. */
export function Ring({ value, size = 120, stroke = 8, tone = 'mint', children }: { value: number; size?: number; stroke?: number; tone?: 'mint' | 'indigo' | 'warn' | 'bad' | 'magenta'; children?: ReactNode }) {
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const v = Math.max(0, Math.min(100, value));
  return (
    <div className="relative grid place-items-center" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="-rotate-90" aria-hidden>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" strokeWidth={stroke} stroke="rgb(255 255 255 / 0.12)" />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={c}
          strokeDashoffset={c - (v / 100) * c}
          style={{ stroke: `rgb(var(--${tone}))`, transition: 'stroke-dashoffset 600ms cubic-bezier(.2,.8,.2,1)' }}
        />
      </svg>
      <div className="absolute inset-0 grid place-items-center text-center">{children}</div>
    </div>
  );
}

export function Empty({ icon, title, body, action }: { icon: ReactNode; title: string; body: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center text-center py-14 px-6">
      <div className="size-12 grid place-items-center rounded-2xl bg-fg/10 border border-fg/15 text-ink mb-4">{icon}</div>
      <div className="font-medium">{title}</div>
      <p className="text-ink-2 mt-1 max-w-[44ch]">{body}</p>
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

export function SkeletonRows({ rows = 5 }: { rows?: number }) {
  return (
    <div className="space-y-2" aria-busy="true" aria-label="Loading">
      {Array.from({ length: rows }).map((_, i) => (
        <div key={i} className="skeleton h-11" />
      ))}
    </div>
  );
}

/** A button that needs a second click to confirm. Used for actions that can't be undone. */
export function ConfirmButton({ onConfirm, children, confirmLabel, className, disabled }: { onConfirm: () => void; children: ReactNode; confirmLabel: string; className?: string; disabled?: boolean }) {
  const [armed, setArmed] = useState(false);
  return (
    <button
      type="button"
      disabled={disabled}
      className={cx(className ?? 'btn-danger btn-sm', armed && '!bg-bad !text-white !border-bad')}
      aria-live="polite"
      onClick={() => {
        if (armed) {
          setArmed(false);
          onConfirm();
        } else {
          setArmed(true);
          window.setTimeout(() => setArmed(false), 3500);
        }
      }}
      onBlur={() => setArmed(false)}
    >
      {armed ? confirmLabel : children}
    </button>
  );
}

export function Toasts() {
  const { toasts, dismiss } = useApp();
  return (
    <div className="fixed bottom-5 right-5 z-50 flex flex-col gap-2 w-[360px]" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className="panel !rounded-2xl !bg-[#2a1560]/90 flex items-start gap-3 p-3.5 pr-2 animate-fade-up">
          {t.kind === 'ok' ? <CheckCircle2 className="size-4 text-ok mt-0.5 shrink-0" /> : t.kind === 'error' ? <AlertTriangle className="size-4 text-bad mt-0.5 shrink-0" /> : <Info className="size-4 text-indigo mt-0.5 shrink-0" />}
          <p className="text-[13px] leading-snug flex-1" data-selectable>
            {t.text}
          </p>
          <button className="text-ink-3 hover:text-ink p-0.5" onClick={() => dismiss(t.id)} aria-label="Dismiss">
            <X className="size-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
}

export function Stat({ label, value, sub }: { label: string; value: ReactNode; sub?: ReactNode }) {
  return (
    <div>
      <div className="eyebrow mb-1.5">{label}</div>
      <div className="num text-[22px] leading-none font-medium tracking-tight">{value}</div>
      {sub && <div className="text-xs text-ink-3 mt-1.5">{sub}</div>}
    </div>
  );
}

/** "Select all / Select none" for any long list of tick boxes. */
export function SelectBar({ total, picked, onAll, onNone, disabled, className }: { total: number; picked: number; onAll: () => void; onNone: () => void; disabled?: boolean; className?: string }) {
  if (total < 2) return null;
  return (
    <div className={cx('flex items-center gap-2', className)}>
      <button type="button" className="btn-ghost btn-sm" onClick={onAll} disabled={disabled || picked === total}>Select all</button>
      <button type="button" className="btn-ghost btn-sm" onClick={onNone} disabled={disabled || picked === 0}>Select none</button>
      <span className="num text-xs text-ink-3">{picked} of {total} selected</span>
    </div>
  );
}
