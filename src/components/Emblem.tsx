import { useId } from 'react';
import { Activity, Palette, BatteryCharging, Bot, AppWindow, Archive, Gamepad2, HeartPulse, Settings2, ShieldCheck, Sparkles, Wand2, FolderOpen, type LucideIcon } from 'lucide-react';

export type Module = 'care' | 'clean' | 'protect' | 'perf' | 'agent' | 'devices' | 'customize' | 'apps' | 'clutter' | 'game' | 'health' | 'history' | 'settings';

/** Each module's tint pair (light top, deep bottom) and glyph. */
export const MODULES: Record<Module, { from: string; to: string; glow: string; icon: LucideIcon }> = {
  care: { from: '#FF9BE6', to: '#8E2BE0', glow: '#D46BFF', icon: Sparkles },
  clean: { from: '#7DF7CF', to: '#0E9B78', glow: '#34D8A0', icon: Wand2 },
  protect: { from: '#FF9CC0', to: '#D2205E', glow: '#FF6096', icon: ShieldCheck },
  perf: { from: '#FFD27A', to: '#E0661A', glow: '#FFAA40', icon: Activity },
  agent: { from: '#B8A4FF', to: '#5A3BD8', glow: '#8E6BFF', icon: Bot },
  devices: { from: '#9DF0B0', to: '#12935B', glow: '#3ED68A', icon: BatteryCharging },
  customize: { from: '#A7F0FF', to: '#3B6CE0', glow: '#6FB4FF', icon: Palette },
  apps: { from: '#93C2FF', to: '#2F5BE0', glow: '#5496FF', icon: AppWindow },
  clutter: { from: '#8FF2FA', to: '#0E8FA8', glow: '#30CDDC', icon: FolderOpen },
  game: { from: '#FF9BD9', to: '#B0128A', glow: '#FF50BE', icon: Gamepad2 },
  health: { from: '#B7A6FF', to: '#5B36D6', glow: '#9B7CFF', icon: HeartPulse },
  history: { from: '#C9C2E6', to: '#5B4E8F', glow: '#A99BD6', icon: Archive },
  settings: { from: '#D9D3F0', to: '#57507A', glow: '#B5ADD6', icon: Settings2 },
};

/**
 * A glossy gem-shaped emblem. The body is a soft squircle with a top-left
 * light source, an inner rim and a specular highlight; the glyph is white.
 */
export function Emblem({ module, size = 40, glow = false }: { module: Module; size?: number; glow?: boolean }) {
  const id = useId().replace(/:/g, '');
  const m = MODULES[module];
  const Icon = m.icon;
  return (
    <div className="relative shrink-0" style={{ width: size, height: size }} aria-hidden>
      {glow && <div className="absolute inset-0 rounded-[30%] blur-xl opacity-70" style={{ background: m.glow }} />}
      <svg viewBox="0 0 64 64" width={size} height={size} className="relative">
        <defs>
          <linearGradient id={`b${id}`} x1="0.2" y1="0" x2="0.8" y2="1">
            <stop offset="0" stopColor={m.from} />
            <stop offset="1" stopColor={m.to} />
          </linearGradient>
          <radialGradient id={`h${id}`} cx="0.3" cy="0.18" r="0.7">
            <stop offset="0" stopColor="#fff" stopOpacity="0.75" />
            <stop offset="0.5" stopColor="#fff" stopOpacity="0" />
          </radialGradient>
          <linearGradient id={`r${id}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#fff" stopOpacity="0.7" />
            <stop offset="1" stopColor="#fff" stopOpacity="0.05" />
          </linearGradient>
        </defs>
        <rect x="4" y="6" width="56" height="54" rx="18" fill="#000" opacity="0.28" />
        <rect x="4" y="3" width="56" height="54" rx="18" fill={`url(#b${id})`} />
        <rect x="4" y="3" width="56" height="54" rx="18" fill={`url(#h${id})`} />
        <rect x="4.75" y="3.75" width="54.5" height="52.5" rx="17.25" fill="none" stroke={`url(#r${id})`} strokeWidth="1.5" />
      </svg>
      <Icon className="absolute text-white drop-shadow-[0_1px_2px_rgba(0,0,0,0.35)]" style={{ width: size * 0.46, height: size * 0.46, left: size * 0.27, top: size * 0.22 }} strokeWidth={2.2} />
    </div>
  );
}
