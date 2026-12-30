import { useEffect, useMemo, useRef, useState } from 'react';
import { Command, Search } from 'lucide-react';
import { Emblem, type Module } from './Emblem';
import { useApp, usePoll } from '../lib/app-state';
import { api, isDesktop } from '../services/api';
import { cx, pct } from '../lib/format';
import type { Section } from '../types';

export const NAV: Array<{ id: Section; label: string; module: Module; hint: string; group: 'main' | 'tools' | 'you' }> = [
  { id: 'care', label: 'Smart Care', module: 'care', hint: 'One scan for everything', group: 'main' },
  { id: 'cleaner', label: 'Cleanup', module: 'clean', hint: 'Junk, caches and logs', group: 'main' },
  { id: 'protection', label: 'Protection', module: 'protect', hint: 'Windows Security and privacy', group: 'main' },
  { id: 'performance', label: 'Performance', module: 'perf', hint: 'Startup apps, processes, quick fixes', group: 'main' },
  { id: 'taskmanager', label: 'Task Manager', module: 'perf', hint: 'Live apps, CPU and memory, End task', group: 'main' },
  { id: 'agent', label: 'Super Agent', module: 'agent', hint: 'Your desktop buddy, looks and shortcuts', group: 'main' },
  { id: 'devices', label: 'Devices', module: 'devices', hint: 'Battery levels, switch devices, eject', group: 'main' },
  { id: 'customize', label: 'Customize', module: 'customize', hint: 'Glass taskbar and look of Windows', group: 'main' },
  { id: 'game', label: 'Game Mode', module: 'game', hint: 'Reversible gaming boost', group: 'main' },
  { id: 'apps', label: 'Applications', module: 'apps', hint: 'Updates and uninstall', group: 'main' },
  { id: 'clutter', label: 'My Clutter', module: 'clutter', hint: 'Big files, duplicates, old installers', group: 'main' },
  { id: 'health', label: 'Health', module: 'health', hint: 'Checks and recommendations', group: 'you' },
  { id: 'history', label: 'History', module: 'history', hint: 'Reports, quarantine and restore', group: 'you' },
  { id: 'settings', label: 'Settings', module: 'settings', hint: 'Look, safety, Game Mode', group: 'you' },
];

export function Sidebar({ onPalette }: { onPalette: () => void }) {
  const { section, go } = useApp();
  const [game] = usePoll(api.game, 4000);
  // While Game Mode is on, the whole interface goes quiet (see index.css).
  useEffect(() => {
    document.documentElement.dataset.gaming = String(Boolean(game?.is_enabled));
  }, [game?.is_enabled]);
  const [m] = usePoll(api.metrics, 2000);
  const cpu = m?.cpu_usage_pct ?? 0;
  const ram = m ? (m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100 : 0;

  const item = (n: (typeof NAV)[number]) => {
    const active = section === n.id;
    return (
      <button
        key={n.id}
        onClick={() => go(n.id)}
        aria-current={active ? 'page' : undefined}
        className={cx(
          'relative w-full h-11 flex items-center gap-3 px-2.5 rounded-2xl text-[13.5px] font-medium transition-colors',
          active ? 'bg-fg/[0.13] text-ink shadow-[inset_0_1px_0_rgba(255,255,255,0.15)]' : 'text-ink-2 hover:text-ink hover:bg-fg/[0.06]',
        )}
      >
        <Emblem module={n.module} size={28} />
        <span className="flex-1 text-left">{n.label}</span>
        {n.id === 'game' && game?.is_enabled && <span className="size-2 rounded-full bg-m-game shadow-[0_0_10px_rgb(var(--m-game))]" aria-label="On" />}
      </button>
    );
  };

  return (
    <aside className="w-[236px] shrink-0 h-full flex flex-col pl-3 pr-2 pb-3">
      <button onClick={onPalette} className="mt-1 mb-3 h-9 flex items-center gap-2 px-3 rounded-full bg-shade/20 border border-fg/10 text-ink-3 hover:text-ink-2 text-[13px]">
        <Search className="size-3.5" />
        <span className="flex-1 text-left">Search</span>
        <kbd className="num text-2xs flex items-center gap-0.5"><Command className="size-3" />K</kbd>
      </button>
      <nav className="flex-1 overflow-y-auto space-y-0.5" aria-label="Main">
        {NAV.filter((n) => n.group === 'main').map(item)}
        <div className="h-px bg-fg/10 my-3 mx-2" />
        {NAV.filter((n) => n.group !== 'main').map(item)}
      </nav>
      <div className="mt-3 rounded-2xl bg-shade/20 border border-fg/10 p-3 space-y-2.5">
        <MiniMeter label="CPU" value={cpu} />
        <MiniMeter label="RAM" value={ram} />
        {!isDesktop && !location.search.includes('capture') && <div className="text-2xs text-warn font-mono">PREVIEW DATA</div>}
      </div>
    </aside>
  );
}

function MiniMeter({ label, value }: { label: string; value: number }) {
  const tone = value > 90 ? 'bg-bad' : value > 75 ? 'bg-warn' : 'bg-mint';
  return (
    <div className="flex items-center gap-2.5">
      <span className="eyebrow w-8">{label}</span>
      <div className="flex-1 h-1.5 rounded-full bg-fg/10 overflow-hidden">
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
    const s = q.trim().toLowerCase();
    return s ? NAV.filter((a) => (a.label + ' ' + a.hint).toLowerCase().includes(s)) : NAV;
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
    <div className="fixed inset-0 z-40 bg-shade/50 grid place-items-start justify-center pt-[14vh]" onClick={onClose}>
      <div className="panel w-[540px] overflow-hidden animate-fade-up !bg-[#241250]/95" onClick={(e) => e.stopPropagation()} role="dialog" aria-label="Search">
        <div className="flex items-center gap-2 px-4 border-b border-fg/10">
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
        <ul className="p-2 max-h-[360px] overflow-y-auto">
          {items.map((it, idx) => (
            <li key={it.id}>
              <button onMouseEnter={() => setI(idx)} onClick={() => pick(it.id)} className={cx('w-full flex items-center gap-3 h-12 px-3 rounded-xl text-left', idx === i ? 'bg-fg/10' : '')}>
                <Emblem module={it.module} size={28} />
                <span className="font-medium">{it.label}</span>
                <span className="text-ink-3 text-xs">{it.hint}</span>
              </button>
            </li>
          ))}
          {items.length === 0 && <li className="px-3 py-6 text-center text-ink-3">No matches</li>}
        </ul>
      </div>
    </div>
  );
}
