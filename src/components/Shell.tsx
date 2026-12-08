import { useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  AppWindow,
  Archive,
  Command,
  Gamepad2,
  HardDrive,
  Home,
  Search,
  Settings,
  Sparkles,
  Wrench,
} from 'lucide-react';
import { BrandMark } from './Brand';
import { useApp, usePoll } from '../lib/app-state';
import { api, isDesktop } from '../services/api';
import { cx, pct } from '../lib/format';
import type { Section } from '../types';

export const NAV: Array<{ id: Section; label: string; icon: typeof Home; hint: string }> = [
  { id: 'home', label: 'Home', icon: Home, hint: 'Health at a glance' },
  { id: 'cleaner', label: 'Cleaner', icon: Sparkles, hint: 'Find and remove junk safely' },
  { id: 'game', label: 'Game Mode', icon: Gamepad2, hint: 'Reversible performance boost' },
  { id: 'performance', label: 'Performance', icon: Activity, hint: 'Processes and startup apps' },
  { id: 'apps', label: 'Apps', icon: AppWindow, hint: 'Updates and uninstall' },
  { id: 'storage', label: 'Storage', icon: HardDrive, hint: 'Big files and duplicates' },
  { id: 'maintenance', label: 'Maintenance', icon: Wrench, hint: 'Health checks and fixes' },
  { id: 'history', label: 'History', icon: Archive, hint: 'Quarantine and restore' },
  { id: 'settings', label: 'Settings', icon: Settings, hint: 'Theme, Lite mode, exclusions' },
];

export function Sidebar({ onPalette }: { onPalette: () => void }) {
  const { section, go } = useApp();
  const [game] = usePoll(api.game, 4000);
  const [m] = usePoll(api.metrics, 2000);
  const cpu = m?.cpu_usage_pct ?? 0;
  const ram = m ? (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100 : 0;

  return (
    <aside className="w-[232px] shrink-0 h-full flex flex-col border-r hairline bg-sunken/60">
      <div className="h-14 flex items-center gap-2.5 px-4 border-b hairline">
        <BrandMark />
        <div className="leading-none">
          <div className="font-display text-[15px] font-semibold tracking-[0.02em]">NEXORA</div>
          <div className="text-2xs text-ink-3 font-mono mt-1">system care</div>
        </div>
      </div>

      <button onClick={onPalette} className="mx-3 mt-3 h-8 flex items-center gap-2 px-2.5 rounded border hairline text-ink-3 hover:text-ink-2 text-[13px]">
        <Search className="size-3.5" />
        <span className="flex-1 text-left">Search actions</span>
        <kbd className="num text-2xs flex items-center gap-0.5"><Command className="size-3" />K</kbd>
      </button>

      <nav className="flex-1 overflow-y-auto px-2 py-3 space-y-0.5" aria-label="Main">
        {NAV.map((n) => {
          const active = section === n.id;
          const Icon = n.icon;
          return (
            <button
              key={n.id}
              onClick={() => go(n.id)}
              aria-current={active ? 'page' : undefined}
              className={cx(
                'relative w-full h-9 flex items-center gap-3 px-3 rounded text-[13px] font-medium transition-colors',
                active ? 'bg-raised text-ink border hairline' : 'text-ink-2 hover:text-ink hover:bg-raised/60 border border-transparent',
              )}
            >
              {active && <span className="absolute -left-2 top-2 bottom-2 w-0.5 rounded-full bg-indigo" />}
              <Icon className={cx('size-4', active ? 'text-indigo' : 'text-ink-3')} strokeWidth={1.8} />
              <span className="flex-1 text-left">{n.label}</span>
              {n.id === 'game' && game?.is_enabled && <span className="chip text-magenta border-magenta/30 bg-magenta/10">on</span>}
            </button>
          );
        })}
      </nav>

      <div className="p-3 border-t hairline space-y-2.5">
        <MiniMeter label="CPU" value={cpu} />
        <MiniMeter label="RAM" value={ram} />
        {!isDesktop && !location.search.includes('capture') && <div className="text-2xs text-warn font-mono pt-1">PREVIEW DATA</div>}
      </div>
    </aside>
  );
}

function MiniMeter({ label, value }: { label: string; value: number }) {
  const tone = value > 90 ? 'bg-bad' : value > 75 ? 'bg-warn' : 'bg-mint';
  return (
    <div className="flex items-center gap-2.5">
      <span className="eyebrow w-8">{label}</span>
      <div className="flex-1 h-1 rounded-full bg-raised overflow-hidden">
        <div className={cx('h-full rounded-full transition-[width] duration-700', tone)} style={{ width: `${Math.min(100, value)}%` }} />
      </div>
      <span className="num text-2xs text-ink-2 w-8 text-right">{pct(value)}</span>
    </div>
  );
}

export function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { go } = useApp();
  const [q, setQ] = useState('');
  const [i, setI] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const items = useMemo(() => {
    const all = NAV.map((n) => ({ id: n.id, label: n.label, hint: n.hint, icon: n.icon }));
    const s = q.trim().toLowerCase();
    return s ? all.filter((a) => (a.label + ' ' + a.hint).toLowerCase().includes(s)) : all;
  }, [q]);

  useEffect(() => {
    if (open) {
      setQ('');
      setI(0);
      window.setTimeout(() => input.current?.focus(), 10);
    }
  }, [open]);

  if (!open) return null;
  const pick = (id: Section) => {
    go(id);
    onClose();
  };
  return (
    <div className="fixed inset-0 z-40 bg-black/40 backdrop-blur-[2px] grid place-items-start justify-center pt-[14vh]" onClick={onClose}>
      <div className="panel w-[520px] shadow-2xl shadow-black/40 overflow-hidden animate-fade-up" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Search actions">
        <div className="flex items-center gap-2 px-3 border-b hairline">
          <Search className="size-4 text-ink-3" />
          <input
            ref={input}
            value={q}
            onChange={(e) => {
              setQ(e.target.value);
              setI(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') setI((v) => Math.min(items.length - 1, v + 1));
              if (e.key === 'ArrowUp') setI((v) => Math.max(0, v - 1));
              if (e.key === 'Enter' && items[i]) pick(items[i].id);
              if (e.key === 'Escape') onClose();
            }}
            placeholder="Go to…"
            className="h-12 flex-1 bg-transparent outline-none text-[14px]"
            aria-label="Search"
          />
          <kbd className="num text-2xs text-ink-3">ESC</kbd>
        </div>
        <ul className="p-1.5 max-h-[340px] overflow-y-auto">
          {items.map((it, idx) => {
            const Icon = it.icon;
            return (
              <li key={it.id}>
                <button
                  onMouseEnter={() => setI(idx)}
                  onClick={() => pick(it.id)}
                  className={cx('w-full flex items-center gap-3 h-10 px-3 rounded text-left', idx === i ? 'bg-raised' : '')}
                >
                  <Icon className="size-4 text-ink-3" />
                  <span className="font-medium">{it.label}</span>
                  <span className="text-ink-3 text-xs">{it.hint}</span>
                </button>
              </li>
            );
          })}
          {items.length === 0 && <li className="px-3 py-6 text-center text-ink-3">No matches</li>}
        </ul>
      </div>
    </div>
  );
}
