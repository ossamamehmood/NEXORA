import { useEffect, useState } from 'react';
import { Battery, Gamepad2, Headphones, Keyboard, Mouse, Zap } from 'lucide-react';
import { api, isDesktop } from '../services/api';
import type { DeviceBattery } from '../types';

const ICONS = { headset: Headphones, mouse: Mouse, keyboard: Keyboard, controller: Gamepad2, other: Battery };

/** Same colours as the tray icons: red at 15% or less, amber to 30%, blue while charging, green. */
export function levelColor(percent: number, charging: boolean): string {
  if (charging) return '#5aaaff';
  if (percent <= 15) return '#ff5a5a';
  if (percent <= 30) return '#ffbe46';
  return '#5ae696';
}

/** The strip next to the clock: each device's picture and charge, big enough to read at a glance. */
export function Strip() {
  const [list, setList] = useState<DeviceBattery[]>([]);

  useEffect(() => {
    document.documentElement.classList.add('strip');
    api.stripData().then(setList).catch(() => undefined);
    let off: (() => void) | undefined;
    let dead = false;
    if (isDesktop) {
      import('@tauri-apps/api/event').then(({ listen }) =>
        listen<DeviceBattery[]>('strip-data', (e) => setList(e.payload)).then((o) => (dead ? o() : (off = o))),
      );
    }
    return () => {
      dead = true;
      off?.();
    };
  }, []);

  return (
    <button
      className="flex h-full w-full items-center justify-around rounded-xl border border-white/10 px-1 text-white"
      style={{ background: 'rgba(16,16,28,0.88)', cursor: 'pointer' }}
      onClick={() => void api.agentPage('devices').catch(() => undefined)}
      aria-label="Device batteries. Click to open NEXORA."
    >
      {list.map((b) => {
        const Icon = ICONS[b.icon] ?? Battery;
        const color = levelColor(b.percent, b.charging);
        return (
          <span key={b.id} className="flex items-center gap-1.5" title={`${b.name}${b.approx ? ' (about)' : ''}${b.charging ? ' (charging)' : ''}`}>
            <Icon className="size-[18px] shrink-0" strokeWidth={2} />
            {b.charging && <Zap className="size-3 -mr-1 shrink-0" style={{ color }} fill={color} />}
            <span className="text-[15px] font-bold leading-none tabular-nums" style={{ color }}>{b.percent}%</span>
          </span>
        );
      })}
    </button>
  );
}
