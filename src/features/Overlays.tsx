import { useEffect, useState } from 'react';
import { BatteryCharging, BatteryLow, Bot, MemoryStick, Plug, Sparkles } from 'lucide-react';
import { api, isDesktop } from '../services/api';
import { onTauri } from '../services/petbus';

/** The two optional overlays: the Dynamic Island and the desktop clock. Both are tiny pages in
 *  transparent windows that ignore the mouse. They only wake once a minute for the time. */

interface Note {
  icon: string;
  title: string;
  text: string;
  ms: number;
}

function useTime(is24: boolean) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 20_000);
    return () => window.clearInterval(id);
  }, []);
  const time = now.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', hour12: !is24 }).replace(/\s?(AM|PM)$/i, '');
  const ampm = is24 ? '' : now.getHours() < 12 ? 'AM' : 'PM';
  const day = now.toLocaleDateString([], { weekday: 'long' });
  const date = now.toLocaleDateString([], { day: 'numeric', month: 'long' });
  return { time, ampm, day, date };
}

function use24h() {
  const [is24, set] = useState(false);
  useEffect(() => {
    const read = () => api.settings().then((s) => set(s.clock_24h)).catch(() => undefined);
    void read();
    let off: (() => void) | undefined;
    void onTauri('overlay-refresh', () => void read()).then((f) => (off = f));
    return () => off?.();
  }, []);
  return is24;
}

const ICONS: Record<string, typeof Plug> = {
  plug: Plug,
  battery: BatteryCharging,
  'battery-low': BatteryLow,
  ram: MemoryStick,
  agent: Bot,
};

export function Island() {
  const is24 = use24h();
  const { time } = useTime(is24);
  const [note, setNote] = useState<Note | null>(null);

  useEffect(() => {
    document.documentElement.classList.add('widget');
    if (!isDesktop) return;
    let off: (() => void) | undefined;
    let timer = 0;
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen<Note>('island-note', (e) => {
        window.clearTimeout(timer);
        setNote(e.payload);
        timer = window.setTimeout(() => setNote(null), Math.max(2500, e.payload.ms));
      }).then((f) => (off = f)),
    );
    return () => {
      off?.();
      window.clearTimeout(timer);
    };
  }, []);

  const Icon = (note && ICONS[note.icon]) || Sparkles;
  const warn = note?.icon === 'battery-low' || note?.icon === 'ram';
  return (
    <div className="flex h-screen w-screen items-start justify-center overflow-hidden select-none">
      <div
        className="mt-0 overflow-hidden border border-white/15 text-white shadow-[0_8px_30px_rgba(0,0,0,.45)] backdrop-blur-xl transition-all duration-500 ease-out"
        style={{
          background: 'linear-gradient(180deg, rgba(34,30,48,.92), rgba(12,10,20,.94))',
          width: note ? 340 : 92,
          height: note ? 64 : 28,
          borderRadius: note ? 32 : 16,
        }}
      >
        {note ? (
          <div className="flex h-full items-center gap-3 px-4">
            <span className={`grid size-9 shrink-0 place-items-center rounded-full ${warn ? 'bg-amber-400/25 text-amber-300' : 'bg-fuchsia-400/25 text-fuchsia-200'}`}>
              <Icon className="size-[18px]" />
            </span>
            <span className="min-w-0 leading-tight">
              <span className="block truncate text-[13px] font-semibold">{note.title}</span>
              <span className="block truncate text-[11.5px] text-white/70">{note.text}</span>
            </span>
          </div>
        ) : (
          <div className="grid h-full place-items-center text-[12.5px] font-semibold tabular-nums tracking-wide">{time}</div>
        )}
      </div>
    </div>
  );
}

export function DesktopClock() {
  const is24 = use24h();
  const { time, ampm, day, date } = useTime(is24);
  useEffect(() => {
    document.documentElement.classList.add('widget');
  }, []);
  return (
    <div className="flex h-screen w-screen items-center justify-center select-none">
      <div
        className="rounded-[28px] border border-white/20 px-9 py-5 text-white backdrop-blur-xl"
        style={{ background: 'linear-gradient(160deg, rgba(255,255,255,.16), rgba(255,255,255,.05))', boxShadow: '0 10px 40px rgba(0,0,0,.35), inset 0 1px 0 rgba(255,255,255,.35)' }}
      >
        <div className="flex items-baseline gap-2">
          <span className="text-[68px] font-light leading-none tabular-nums tracking-tight">{time}</span>
          {ampm ? <span className="text-lg font-medium text-white/70">{ampm}</span> : null}
        </div>
        <div className="mt-1 text-[15px] font-medium text-white/85">
          {day}, {date}
        </div>
      </div>
    </div>
  );
}
