import { useEffect, useState } from 'react';
import { Minus, Square, X, Copy } from 'lucide-react';
import { isDesktop } from '../services/api';
import { BrandMark } from './Brand';

async function win() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  return getCurrentWindow();
}

/** Custom Windows title bar: drag anywhere, double-click to maximise, standard controls on the right. */
export function TitleBar({ title }: { title: string }) {
  const [max, setMax] = useState(false);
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
      <div className="ml-auto flex h-full">
        <button aria-label="Minimise" className="w-12 h-full grid place-items-center text-ink-2 hover:bg-white/10" onClick={act((w) => w.minimize())}>
          <Minus className="size-4" />
        </button>
        <button aria-label={max ? 'Restore' : 'Maximise'} className="w-12 h-full grid place-items-center text-ink-2 hover:bg-white/10" onClick={act((w) => w.toggleMaximize())}>
          {max ? <Copy className="size-3.5 -scale-x-100" /> : <Square className="size-3.5" />}
        </button>
        <button aria-label="Close" className="w-12 h-full grid place-items-center text-ink-2 hover:bg-[#c42b1c] hover:text-white" onClick={act((w) => w.close())}>
          <X className="size-4" />
        </button>
      </div>
    </header>
  );
}
