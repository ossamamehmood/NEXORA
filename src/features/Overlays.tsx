import { useEffect, useRef, useState } from 'react';
import {
  BatteryCharging,
  BatteryLow,
  Bot,
  Calculator,
  Camera,
  Chrome,
  Code,
  Globe,
  Folder,
  Terminal,
  AppWindow,
  FileText,
  FolderOpen,
  Gauge,
  Layers,
  Mic,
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
import { listenAndRun } from '../lib/agentrun';
import { onTauri } from '../services/petbus';
import type { NowPlaying, OpenWindow } from '../types';

/** The two optional overlays: the Dynamic Island and the desktop clock. Both are tiny pages in
 *  transparent windows. The island window is always exactly as big as the pill, and the page only
 *  wakes up for the time (every 20 seconds), events, and when you point at it. */

interface Note {
  icon: string;
  title: string;
  text: string;
  ms: number;
}

/** The time as Windows shows it: the 12 or 24 hour style comes from the system's own region settings. */
function useTime() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 15_000);
    return () => window.clearInterval(id);
  }, []);
  const parts = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' }).formatToParts(now);
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? '';
  const time = `${get('hour')}:${get('minute')}`;
  const ampm = get('dayPeriod').toUpperCase();
  const day = now.toLocaleDateString(undefined, { weekday: 'long' });
  const date = now.toLocaleDateString(undefined, { day: 'numeric', month: 'long' });
  return { time, ampm, day, date };
}

/** Draggable only while Customize is open and the layout is unlocked. The page drives the move itself
 *  (pointer capture), so it also works for windows that never take focus. */
function useArrange(label: string) {
  const [on, setOn] = useState(false);
  const drag = useRef<{ sx: number; sy: number; x: number; y: number; ready: boolean; raf: number; last: [number, number] } | null>(null);
  useEffect(() => {
    if (!isDesktop) return;
    let off: (() => void) | undefined;
    void import('@tauri-apps/api/event').then(({ listen }) => {
      void listen<boolean>('overlay-arrange', (e) => setOn(Boolean(e.payload))).then((f) => (off = f));
    });
    return () => off?.();
  }, [label]);
  const bind = {
    onPointerDown: (e: React.PointerEvent<HTMLElement>) => {
      if (!on || e.button !== 0) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      const d = { sx: e.screenX, sy: e.screenY, x: 0, y: 0, ready: false, raf: 0, last: [0, 0] as [number, number] };
      drag.current = d;
      void api.overlayPos(label).then((p) => {
        if (p) {
          d.x = p[0];
          d.y = p[1];
          d.ready = true;
        }
      });
    },
    onPointerMove: (e: React.PointerEvent<HTMLElement>) => {
      const d = drag.current;
      if (!d || !d.ready) return;
      const k = window.devicePixelRatio || 1;
      d.last = [Math.round(d.x + (e.screenX - d.sx) * k), Math.round(d.y + (e.screenY - d.sy) * k)];
      if (!d.raf) {
        d.raf = window.requestAnimationFrame(() => {
          d.raf = 0;
          void api.overlayDrag(label, d.last[0], d.last[1], false).catch(() => undefined);
        });
      }
    },
    onPointerUp: () => {
      const d = drag.current;
      drag.current = null;
      if (d?.ready) void api.overlayDrag(label, d.last[0] || d.x, d.last[1] || d.y, true).catch(() => undefined);
    },
  };
  return { on, bind };
}

/** The one glass setting (Customize > Transparency) as 0..1, shared with the dock. */
let glassLevel = 0.55;

function useGlass() {
  const [, bump] = useState(0);
  useEffect(() => {
    const read = () =>
      api
        .settings()
        .then((s) => {
          glassLevel = Math.min(1, Math.max(0, s.bar_opacity / 100));
          bump((n) => n + 1);
        })
        .catch(() => undefined);
    void read();
    let off: (() => void) | undefined;
    void onTauri('overlay-refresh', () => void read()).then((f) => (off = f));
    return () => off?.();
  }, []);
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

/** A small icon for a program in the window stack. */
function appIcon(app: string): LucideIcon {
  const a = app.toLowerCase();
  if (a.includes('explorer')) return Folder;
  if (a.includes('chrome') || a.includes('edge') || a.includes('firefox') || a.includes('opera') || a.includes('brave')) return a.includes('chrome') ? Chrome : Globe;
  if (a.includes('code') || a.includes('studio')) return Code;
  if (a.includes('terminal') || a.includes('powershell') || a.includes('cmd')) return Terminal;
  if (a.includes('notepad')) return FileText;
  if (a.includes('nexora')) return Layers;
  return AppWindow;
}

export function Island() {
  useGlass();
  const arrange = useArrange('island');
  const { time } = useTime();
  const [note, setNote] = useState<Note | null>(null);
  const [open, setOpen] = useState(false);
  const [media, setMedia] = useState<NowPlaying | null>(null);
  const leave = useRef(0);
  const sized = useRef('');
  const [agent, setAgent] = useState<{ phase: 'idle' | 'listening'; text: string }>({ phase: 'idle', text: '' });
  const agentTimer = useRef(0);
  const [wins, setWins] = useState<OpenWindow[]>([]);
  const [ram, setRam] = useState<number | null>(null);

  // The window stack (like Alt+Tab, small): refreshed only while the island is open.
  useEffect(() => {
    if (!open) return;
    let stop = false;
    const read = () => void api.windowsList().then((w) => !stop && setWins(w.filter((x) => !x.title.startsWith('NEXORA overlay')).slice(0, 12))).catch(() => undefined);
    read();
    const id = window.setInterval(read, 2000);
    return () => {
      stop = true;
      window.clearInterval(id);
    };
  }, [open]);

  // A tiny memory gauge for the closed pill, read every 12 seconds.
  useEffect(() => {
    const read = () => void api.metrics().then((m) => setRam(Math.round((m.used_memory_bytes / Math.max(1, m.total_memory_bytes)) * 100))).catch(() => undefined);
    read();
    const id = window.setInterval(read, 12_000);
    return () => window.clearInterval(id);
  }, []);

  const speak = async () => {
    window.clearTimeout(agentTimer.current);
    setAgent({ phase: 'listening', text: 'Listening... say a command' });
    let text = '';
    try {
      const r = await listenAndRun();
      text = r ? `${r.heard}: ${r.reply}` : 'I did not catch that.';
    } catch (e) {
      text = e instanceof Error ? e.message : String(e);
    }
    setAgent({ phase: 'idle', text });
    agentTimer.current = window.setTimeout(() => setAgent({ phase: 'idle', text: '' }), 7000);
  };

  useEffect(() => {
    document.documentElement.classList.add('widget');
    void api.mediaNow().then(setMedia).catch(() => undefined);
    if (!isDesktop) return;
    let off: (() => void) | undefined;
    let offMedia: (() => void) | undefined;
    let offAgent: (() => void) | undefined;
    let timer = 0;
    void import('@tauri-apps/api/event').then(({ listen }) => {
      void listen<Note>('island-note', (e) => {
        window.clearTimeout(timer);
        setNote(e.payload);
        timer = window.setTimeout(() => setNote(null), Math.max(2500, e.payload.ms));
      }).then((f) => (off = f));
      void listen<NowPlaying>('island-media', (e) => setMedia(e.payload)).then((f) => (offMedia = f));
      void listen('island-agent', () => {
        setOpen(true);
        void speak();
      }).then((f) => (offAgent = f));
    });
    return () => {
      off?.();
      offMedia?.();
      offAgent?.();
      window.clearTimeout(timer);
    };
  }, []);

  const mode: Mode = open ? 'open' : note ? 'note' : 'compact';
  const hasMedia = Boolean(media?.active && (media.title || media.artist));
  const playing = Boolean(media?.playing);
  const size: [number, number] = mode === 'open' ? [460, 176 + (hasMedia ? 66 : 0) + (wins.length > 1 ? 92 : 0)] : mode === 'note' ? [340, 66] : [hasMedia ? 190 : ram === null ? 100 : 158, 34];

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
        {...arrange.bind}
        onMouseEnter={() => {
          window.clearTimeout(leave.current);
          if (!arrange.on) setOpen(true);
        }}
        onMouseLeave={() => {
          window.clearTimeout(leave.current);
          leave.current = window.setTimeout(() => {
            if (agent.phase !== 'listening') setOpen(false);
          }, 350);
        }}
        className="overflow-hidden border border-white/35 text-white transition-all duration-500 ease-out"
        style={{ ...glass(), width: size[0], height: size[1], borderRadius: mode === 'open' ? 30 : size[1] / 2, outline: arrange.on ? '2px dashed rgba(255,255,255,.8)' : undefined, cursor: arrange.on ? 'move' : undefined }}
      >
        {mode === 'open' ? (
          <div className="flex h-full flex-col gap-2.5 p-3.5">
            <div className="flex items-center gap-2.5">
              <button
                onClick={() => void speak()}
                aria-label="Speak to the Super Agent"
                className={`flex h-9 shrink-0 items-center gap-1.5 rounded-full border border-white/30 px-3.5 text-[12.5px] font-semibold outline-none transition-colors ${agent.phase === 'listening' ? 'bg-fuchsia-400/50' : 'bg-white/15 hover:bg-white/25'}`}
              >
                <Mic className="size-4" />
                {agent.phase === 'listening' ? 'Listening' : 'Speak'}
              </button>
              <span className="min-w-0 flex-1 truncate text-[11.5px] text-white/70">{agent.text || 'Ask the Super Agent, e.g. "open Chrome"'}</span>
            </div>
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
            {wins.length > 1 ? (
              <div className="flex gap-1.5 overflow-x-auto pb-0.5" style={{ scrollbarWidth: 'none' }}>
                {wins.map((w) => {
                  const I = appIcon(w.app);
                  return (
                    <button
                      key={w.hwnd}
                      onClick={() => {
                        void api.windowFocus(w.hwnd);
                        setOpen(false);
                      }}
                      title={w.title}
                      aria-label={`${w.app}: ${w.title}`}
                      className={`flex h-[76px] w-[84px] shrink-0 flex-col items-start justify-between rounded-2xl border px-2.5 py-2 text-left outline-none transition-colors ${w.active ? 'border-white/50 bg-white/25' : 'border-white/15 bg-white/[0.08] hover:bg-white/20'}`}
                    >
                      <I className="size-[18px] text-white/95" />
                      <span className="w-full leading-tight">
                        <span className="block truncate text-[11px] font-semibold">{w.app}</span>
                        <span className="block truncate text-[9.5px] text-white/60">{w.title}</span>
                      </span>
                    </button>
                  );
                })}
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
          <div className="flex h-full items-center justify-center gap-2 px-3 text-[12.5px] font-semibold tabular-nums tracking-wide">
            {hasMedia ? (
              <>
                <Equalizer on={playing} small />
                <span className="min-w-0 truncate">{media?.title || 'Playing'}</span>
              </>
            ) : (
              <>
                {ram !== null ? <span className="size-2 shrink-0 rounded-full" style={{ background: ram < 70 ? '#34D8A0' : ram < 85 ? '#F5B94A' : '#FF6B6B', boxShadow: '0 0 8px currentColor' }} /> : null}
                {time}
                {ram !== null ? <span className="text-[11px] font-medium text-white/65">RAM {ram}%</span> : null}
              </>
            )}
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
  useGlass();
  const arrange = useArrange('clock');
  const { time, ampm, day, date } = useTime();
  useEffect(() => {
    document.documentElement.classList.add('widget');
  }, []);
  const glassText = {
    color: 'rgba(255,255,255,.96)',
    textShadow: '0 4px 28px rgba(0,0,0,.38), 0 1px 2px rgba(0,0,0,.25)',
  } as const;
  return (
    <div
      {...arrange.bind}
      className="flex h-screen w-screen flex-col items-center justify-start select-none"
      style={{ outline: arrange.on ? '2px dashed rgba(255,255,255,.8)' : undefined, outlineOffset: -4, cursor: arrange.on ? 'move' : undefined }}
    >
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
