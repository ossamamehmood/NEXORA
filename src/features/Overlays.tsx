import { useEffect, useRef, useState } from 'react';
import {
  BatteryCharging,
  BatteryLow,
  Bot,
  Calculator,
  Camera,
  FileText,
  FolderOpen,
  Gauge,
  Layers,
  MemoryStick,
  Pause,
  Play,
  Plug,
  Settings,
  SkipBack,
  SkipForward,
  Sparkles,
  type LucideIcon,
} from 'lucide-react';
import { api, isDesktop } from '../services/api';
import { onTauri } from '../services/petbus';
import type { NowPlaying } from '../types';

/** The two optional overlays: the Dynamic Island and the desktop clock. Both are tiny pages in
 *  transparent windows. The island window is always exactly as big as the pill, and the page only
 *  wakes up for the time (every 20 seconds), events, and when you point at it. */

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

/** The one glass setting (Customize > Transparency) as 0..1, shared with the dock. */
let glassLevel = 0.55;

function use24h() {
  const [is24, set] = useState(false);
  const [, bump] = useState(0);
  useEffect(() => {
    const read = () =>
      api
        .settings()
        .then((s) => {
          set(s.clock_24h);
          glassLevel = Math.min(1, Math.max(0, s.bar_opacity / 100));
          bump((n) => n + 1);
        })
        .catch(() => undefined);
    void read();
    let off: (() => void) | undefined;
    void onTauri('overlay-refresh', () => void read()).then((f) => (off = f));
    return () => off?.();
  }, []);
  return is24;
}

const NOTE_ICONS: Record<string, LucideIcon> = {
  plug: Plug,
  battery: BatteryCharging,
  'battery-low': BatteryLow,
  ram: MemoryStick,
  agent: Bot,
};

/** The liquid-glass look shared by the island and the clock. */
function glass(): React.CSSProperties {
  const a = 0.22 + 0.5 * glassLevel;
  return {
    background: `linear-gradient(180deg, rgba(255,255,255,${(0.2 + 0.1 * (1 - glassLevel)).toFixed(2)}), rgba(46,52,82,${a.toFixed(2)}) 42%, rgba(24,26,44,${(a + 0.06).toFixed(2)}))`,
    boxShadow: '0 12px 36px rgba(0,0,0,.34), inset 0 1.5px 0 rgba(255,255,255,.62), inset 0 -1px 0 rgba(255,255,255,.18), inset 0 0 22px rgba(255,255,255,.07)',
    backdropFilter: 'blur(24px) saturate(1.8)',
  };
}

const LAUNCH: Array<{ label: string; icon: LucideIcon; run: () => void }> = [
  { label: 'Files', icon: FolderOpen, run: () => void api.agentDo('open file explorer') },
  { label: 'Tasks', icon: Gauge, run: () => void api.agentPage('taskmanager') },
  { label: 'Notepad', icon: FileText, run: () => void api.agentDo('open notepad') },
  { label: 'Calc', icon: Calculator, run: () => void api.agentDo('open calculator') },
  { label: 'Settings', icon: Settings, run: () => void api.agentDo('open settings') },
  { label: 'Capture', icon: Camera, run: () => void api.agentDo('take a screenshot') },
  { label: 'NEXORA', icon: Layers, run: () => void api.agentPage('care') },
];

type Mode = 'compact' | 'note' | 'open';

export function Island() {
  const is24 = use24h();
  const { time } = useTime(is24);
  const [note, setNote] = useState<Note | null>(null);
  const [open, setOpen] = useState(false);
  const [media, setMedia] = useState<NowPlaying | null>(null);
  const leave = useRef(0);
  const sized = useRef('');

  useEffect(() => {
    document.documentElement.classList.add('widget');
    void api.mediaNow().then(setMedia).catch(() => undefined);
    if (!isDesktop) return;
    let off: (() => void) | undefined;
    let offMedia: (() => void) | undefined;
    let timer = 0;
    void import('@tauri-apps/api/event').then(({ listen }) => {
      void listen<Note>('island-note', (e) => {
        window.clearTimeout(timer);
        setNote(e.payload);
        timer = window.setTimeout(() => setNote(null), Math.max(2500, e.payload.ms));
      }).then((f) => (off = f));
      void listen<NowPlaying>('island-media', (e) => setMedia(e.payload)).then((f) => (offMedia = f));
    });
    return () => {
      off?.();
      offMedia?.();
      window.clearTimeout(timer);
    };
  }, []);

  const mode: Mode = open ? 'open' : note ? 'note' : 'compact';
  const hasMedia = Boolean(media?.active && (media.title || media.artist));
  const playing = Boolean(media?.playing);
  const size: [number, number] = mode === 'open' ? [420, hasMedia ? 196 : 130] : mode === 'note' ? [340, 66] : [hasMedia ? 176 : 100, 32];

  // The window follows the pill: bigger first when opening, smaller after the animation when closing.
  useEffect(() => {
    const key = size.join('x');
    if (sized.current === key) return;
    sized.current = key;
    if (mode === 'compact') {
      const t = window.setTimeout(() => void api.islandSize(size[0], size[1]).catch(() => undefined), 420);
      return () => window.clearTimeout(t);
    }
    void api.islandSize(size[0], size[1]).catch(() => undefined);
  });

  const press = (a: 'toggle' | 'next' | 'previous') => {
    void api.mediaControl(a).then(() => api.mediaNow().then(setMedia)).catch(() => undefined);
  };
  const Icon = (note && NOTE_ICONS[note.icon]) || Sparkles;
  const warn = note?.icon === 'battery-low' || note?.icon === 'ram';

  return (
    <div className="flex h-screen w-screen items-start justify-center overflow-hidden select-none">
      <div
        onMouseEnter={() => {
          window.clearTimeout(leave.current);
          setOpen(true);
        }}
        onMouseLeave={() => {
          window.clearTimeout(leave.current);
          leave.current = window.setTimeout(() => setOpen(false), 350);
        }}
        className="overflow-hidden border border-white/35 text-white transition-all duration-500 ease-out"
        style={{ ...glass(), width: size[0], height: size[1], borderRadius: mode === 'open' ? 30 : size[1] / 2 }}
      >
        {mode === 'open' ? (
          <div className="flex h-full flex-col gap-2.5 p-3.5">
            {hasMedia ? (
              <div className="flex items-center gap-3 rounded-2xl border border-white/15 bg-white/[0.08] px-3 py-2.5">
                <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-fuchsia-400/60 to-indigo-400/60">
                  <Equalizer on={playing} />
                </span>
                <span className="min-w-0 flex-1 leading-tight">
                  <span className="block truncate text-[13px] font-semibold">{media?.title || 'Playing'}</span>
                  <span className="block truncate text-[11.5px] text-white/65">{media?.artist || (playing ? 'Playing now' : 'Paused')}</span>
                </span>
                <span className="flex shrink-0 items-center gap-1">
                  <RoundBtn label="Previous" onClick={() => press('previous')}><SkipBack className="size-4" /></RoundBtn>
                  <RoundBtn label={playing ? 'Pause' : 'Play'} big onClick={() => press('toggle')}>{playing ? <Pause className="size-4" /> : <Play className="size-4" />}</RoundBtn>
                  <RoundBtn label="Next" onClick={() => press('next')}><SkipForward className="size-4" /></RoundBtn>
                </span>
              </div>
            ) : null}
            <div className="grid flex-1 grid-cols-7 items-center gap-1">
              {LAUNCH.map((l) => (
                <button
                  key={l.label}
                  onClick={l.run}
                  aria-label={l.label}
                  className="group flex flex-col items-center gap-1 rounded-2xl px-0.5 py-2 outline-none transition-colors hover:bg-white/15 focus-visible:bg-white/15"
                >
                  <l.icon className="size-[18px] text-white/90 transition-transform group-hover:scale-110" />
                  <span className="text-[10px] text-white/70">{l.label}</span>
                </button>
              ))}
            </div>
          </div>
        ) : mode === 'note' && note ? (
          <div className="flex h-full items-center gap-3 px-4">
            <span className={`grid size-9 shrink-0 place-items-center rounded-full ${warn ? 'bg-amber-400/30 text-amber-200' : 'bg-fuchsia-400/30 text-fuchsia-100'}`}>
              <Icon className="size-[18px]" />
            </span>
            <span className="min-w-0 leading-tight">
              <span className="block truncate text-[13px] font-semibold">{note.title}</span>
              <span className="block truncate text-[11.5px] text-white/70">{note.text}</span>
            </span>
          </div>
        ) : (
          <div className="flex h-full items-center justify-center gap-2 text-[12.5px] font-semibold tabular-nums tracking-wide">
            {hasMedia ? <Equalizer on={playing} small /> : null}
            {time}
          </div>
        )}
      </div>
    </div>
  );
}

function RoundBtn({ children, label, onClick, big }: { children: React.ReactNode; label: string; onClick: () => void; big?: boolean }) {
  return (
    <button
      onClick={onClick}
      aria-label={label}
      className={`grid place-items-center rounded-full outline-none transition-colors hover:bg-white/25 focus-visible:bg-white/25 ${big ? 'size-9 bg-white/20' : 'size-8'}`}
    >
      {children}
    </button>
  );
}

/** Three little bars that bounce while music plays. Plain CSS, so it costs next to nothing. */
function Equalizer({ on, small }: { on: boolean; small?: boolean }) {
  const h = small ? 11 : 16;
  return (
    <span className="flex items-end gap-[2px]" style={{ height: h }} aria-hidden>
      {[0, 1, 2].map((i) => (
        <span
          key={i}
          className="w-[3px] rounded-full bg-white/90"
          style={{ height: on ? undefined : h * 0.35, animation: on ? `eq 900ms ease-in-out ${i * 140}ms infinite alternate` : undefined, minHeight: 3 }}
        />
      ))}
      <style>{`@keyframes eq { from { height: 3px } to { height: ${h}px } }`}</style>
    </span>
  );
}

/** Big, thin glass numbers on the desktop, just below the island. */
export function DesktopClock() {
  const is24 = use24h();
  const { time, ampm, day, date } = useTime(is24);
  useEffect(() => {
    document.documentElement.classList.add('widget');
  }, []);
  const glassText = {
    background: `linear-gradient(180deg, rgba(255,255,255,${(0.98).toFixed(2)}) 8%, rgba(255,255,255,${(0.45 + 0.2 * glassLevel).toFixed(2)}) 100%)`,
    WebkitBackgroundClip: 'text',
    backgroundClip: 'text',
    color: 'transparent',
    filter: 'drop-shadow(0 6px 22px rgba(0,0,0,.35))',
  } as const;
  return (
    <div className="flex h-screen w-screen flex-col items-center justify-start select-none">
      <div className="flex items-baseline gap-3 leading-none">
        <span className="text-[150px] font-extralight tabular-nums tracking-[-0.04em]" style={glassText}>
          {time}
        </span>
        {ampm ? <span className="text-2xl font-light text-white/70">{ampm}</span> : null}
      </div>
      <div className="mt-1 text-[15px] font-medium uppercase tracking-[0.42em] text-white/85" style={{ textShadow: '0 2px 14px rgba(0,0,0,.45)' }}>
        {day} <span className="opacity-60">&middot;</span> {date}
      </div>
    </div>
  );
}
