import { cx } from '../lib/format';

/**
 * The action orb: one big round button per screen (Scan, Run, Stop).
 * When `progress` is set, a ring fills around it.
 */
export function Orb({ label, onClick, disabled, progress, busy, size = 96, tone = 'pink' }: { label: string; onClick?: () => void; disabled?: boolean; progress?: number | null; busy?: boolean; size?: number; tone?: 'pink' | 'cyan' }) {
  const r = size / 2 + 7;
  const c = 2 * Math.PI * r;
  const p = progress == null ? null : Math.max(0, Math.min(1, progress));
  const ring = tone === 'pink' ? 'rgb(var(--magenta))' : 'rgb(var(--mint))';
  return (
    <div className="relative grid place-items-center" style={{ width: size + 28, height: size + 28 }}>
      <div className="absolute inset-3 rounded-full blur-2xl opacity-80 animate-breathe" style={{ background: tone === 'pink' ? '#e64bd0' : '#2cc7e0' }} aria-hidden />
      <svg width={size + 28} height={size + 28} className="absolute -rotate-90" aria-hidden>
        <circle cx={(size + 28) / 2} cy={(size + 28) / 2} r={r} fill="none" stroke="rgb(255 255 255 / 0.16)" strokeWidth="2.5" />
        {(p != null || busy) && (
          <circle
            cx={(size + 28) / 2}
            cy={(size + 28) / 2}
            r={r}
            fill="none"
            stroke={ring}
            strokeWidth="3"
            strokeLinecap="round"
            strokeDasharray={c}
            strokeDashoffset={p == null ? c * 0.75 : c - p * c}
            className={p == null ? 'origin-center animate-sweep' : ''}
            style={{ transition: 'stroke-dashoffset 400ms ease', transformBox: 'fill-box' }}
          />
        )}
      </svg>
      <button
        type="button"
        onClick={onClick}
        disabled={disabled}
        className={cx(
          'relative rounded-full font-display font-semibold text-[17px] tracking-[0.01em] text-white transition-transform duration-150 hover:scale-[1.04] active:scale-[0.98] disabled:opacity-60 disabled:hover:scale-100',
          'shadow-[0_12px_40px_-8px_rgba(230,75,208,0.8),inset_0_2px_0_rgba(255,255,255,0.45),inset_0_-6px_16px_rgba(60,0,90,0.45)]',
        )}
        style={{ width: size, height: size, background: tone === 'pink' ? 'var(--orb)' : 'radial-gradient(circle at 35% 30%, #a8f6ff 0%, #33cde6 40%, #1484b8 80%, #0d5c8f 100%)' }}
      >
        <span className="absolute inset-x-[18%] top-[8%] h-[34%] rounded-full bg-white/30 blur-[2px]" aria-hidden />
        <span className="relative">{label}</span>
      </button>
    </div>
  );
}
