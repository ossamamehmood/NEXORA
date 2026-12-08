import { useEffect, useState } from 'react';
import { ArrowDownToLine, Minus, Square, X, Copy, ShieldCheck } from 'lucide-react';
import { useElevated } from '../lib/admin';
import { isDesktop } from '../services/api';
import { BrandMark } from './Brand';
import { openUpdate, useUpdates } from '../lib/updates';

async function win() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  return getCurrentWindow();
}

/** Custom Windows title bar: drag anywhere, double-click to maximise, standard controls on the right. */
export function TitleBar({ title }: { title: string }) {
  const [max, setMax] = useState(false);
  const update = useUpdates();
  const elevated = useElevated();
  useEffect(() => {
    if (!isDesktop) return;
    let off: (() => void) | undefined;
    win().then(async (w) => {
      setMax(await w.isMaximized());
      off = await w.onResized(async () => setMax(await w.isMaximized()));
    });
    return () => off?.();
  }, []);
  const act = (fn: (w: Awaited<ReturnType<typeof win>>) => Promise<void>) => () => {
    if (isDesktop) win().then(fn).catch(() => undefined);
  };
  return (
    <header className="h-10 shrink-0 flex items-center select-none relative z-30" data-tauri-drag-region onDoubleClick={act((w) => w.toggleMaximize())}>
      <div className="flex items-center gap-2 pl-3.5 pointer-events-none" data-tauri-drag-region>
        <BrandMark size={18} />
        <span className="font-display text-[13px] font-semibold tracking-[0.06em]">NEXORA</span>
      </div>
      <div className="absolute left-1/2 -translate-x-1/2 text-[13px] text-ink-2 font-medium pointer-events-none" data-tauri-drag-region>
        {title}
      </div>
      <div className="ml-auto flex h-full items-center">
        {elevated && (
          <span className="mr-2 h-6 px-2.5 rounded-full text-2xs font-medium flex items-center gap-1 border border-fg/15 text-ink-2" title="NEXORA is running with administrator rights">
            <ShieldCheck className="size-3" /> Administrator
          </span>
        )}
        {update.info && (
          <button className="mr-2 h-7 px-3 rounded-full text-xs font-medium text-white flex items-center gap-1.5 bg-gradient-to-r from-indigo to-magenta shadow-[0_6px_18px_-8px_rgb(var(--magenta))]" onClick={openUpdate} title={`NEXORA ${update.info.version} is available`}>
            <ArrowDownToLine className="size-3.5" /> Update to {update.info.version}
          </button>
        )}
        <button aria-label="Minimise" className="w-12 h-full grid place-items-center text-ink-2 hover:bg-fg/10" onClick={act((w) => w.minimize())}>
          <Minus className="size-4" />
        </button>
        <button aria-label={max ? 'Restore' : 'Maximise'} className="w-12 h-full grid place-items-center text-ink-2 hover:bg-fg/10" onClick={act((w) => w.toggleMaximize())}>
          {max ? <Copy className="size-3.5 -scale-x-100" /> : <Square className="size-3.5" />}
        </button>
        <button aria-label="Close" className="w-12 h-full grid place-items-center text-ink-2 hover:bg-[#c42b1c] hover:text-ink" onClick={act((w) => w.close())}>
          <X className="size-4" />
        </button>
      </div>
    </header>
  );
}
