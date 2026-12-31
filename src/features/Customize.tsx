import { useEffect, useState, type ReactNode } from 'react';
import { api } from '../services/api';
import { useApp } from '../lib/app-state';
import { PageHeader, SectionTitle, Tabs, Toggle } from '../components/ui';

function Row({ title, text, children }: { title: string; text: string; children: ReactNode }) {
  return (
    <div className="panel !rounded-2xl px-4 py-3 mt-3 flex items-center gap-3">
      <div className="flex-1">
        <div className="text-[13px] font-medium">{title}</div>
        <div className="text-xs text-ink-3">{text}</div>
      </div>
      {children}
    </div>
  );
}

/** Four arrows that move the island or the clock a little at a time. Always works, even where dragging does not. */
function NudgePad({ label, disabled }: { label: 'island' | 'clock'; disabled: boolean }) {
  const go = (dx: number, dy: number) => void api.overlayNudge(label, dx, dy).catch(() => undefined);
  const b = 'grid size-7 place-items-center rounded-lg border border-line/20 bg-fg/[0.06] text-[13px] text-ink-2 hover:bg-fg/[0.14] disabled:opacity-40';
  return (
    <div className="flex items-center gap-1" aria-label={`Move the ${label}`}>
      <span className="mr-1 w-11 text-[11.5px] capitalize text-ink-3">{label}</span>
      <button className={b} disabled={disabled} aria-label={`${label} left`} onClick={() => go(-20, 0)}>&larr;</button>
      <button className={b} disabled={disabled} aria-label={`${label} up`} onClick={() => go(0, -20)}>&uarr;</button>
      <button className={b} disabled={disabled} aria-label={`${label} down`} onClick={() => go(0, 20)}>&darr;</button>
      <button className={b} disabled={disabled} aria-label={`${label} right`} onClick={() => go(20, 0)}>&rarr;</button>
      <button className="ml-1 text-[11.5px] text-ink-3 underline-offset-2 hover:underline disabled:opacity-40" disabled={disabled} onClick={() => void api.overlayNudge(label, 0, 0, true).catch(() => undefined)}>
        Reset
      </button>
    </div>
  );
}

export function CustomizeView() {
  const { settings, updateSettings } = useApp();
  // Windows' own see-through Start menu, notification panel and quick settings. NEXORA's tweak
  // "Transparency effects off" is the opposite switch, so glass on means that tweak is not applied.
  const [winGlass, setWinGlass] = useState<boolean | null>(null);
  // While this page is open with the layout unlocked, the island and clock can be dragged.
  const unlocked = settings ? !settings.layout_locked : false;
  useEffect(() => {
    const t = window.setTimeout(() => void api.overlayArrange(unlocked).catch(() => undefined), 250);
    return () => {
      window.clearTimeout(t);
      void api.overlayArrange(false).catch(() => undefined);
    };
  }, [unlocked]);
  useEffect(() => {
    api.tweaks().then((l) => setWinGlass(!(l.find((t) => t.id === 'transparency')?.applied ?? false))).catch(() => undefined);
  }, []);
  const setGlass = async (v: boolean) => {
    setWinGlass(v);
    const l = await (v ? api.undoTweak('transparency') : api.applyTweak('transparency')).catch(() => null);
    if (l) setWinGlass(!(l.find((t) => t.id === 'transparency')?.applied ?? false));
  };
  if (!settings) return null;
  const on = settings.bar_enabled;
  return (
    <div className="animate-fade-up space-y-6">
      <PageHeader eyebrow="Customize" title="A floating glass dock for Windows" module="customize" description="Light on memory and CPU, and your Windows taskbar always comes back." />
      <section>
        <SectionTitle>NEXORA taskbar</SectionTitle>
        <Row title="Use the NEXORA taskbar (experimental, off by default)" text="Replaces the Windows taskbar while NEXORA runs with a floating glass dock, with your pinned apps in the same order as on the Windows taskbar, your open windows, clock, laptop battery and wireless device batteries. Turn it off, quit NEXORA or even end it from Task Manager and the Windows taskbar returns exactly as you had it. Explorer, Start and Search are never touched.">
          <Toggle checked={on} onChange={(v) => updateSettings({ bar_enabled: v })} label="Use the NEXORA taskbar" />
        </Row>
        <Row title="Glass" text="Frosted glass: what is behind the dock is blurred under a light tint, and buttons light up like glass when you point at them. Off gives a plain see-through tint.">
          <Toggle checked={settings.bar_blur} disabled={!on} onChange={(v) => updateSettings({ bar_blur: v })} label="Glass blur" />
        </Row>
        <div className="panel !rounded-2xl px-4 py-3 mt-3">
          <div className="flex items-center justify-between">
            <div>
              <div className="text-[13px] font-medium">Transparency</div>
              <div className="text-xs text-ink-3">One slider for the dock, the Dynamic Island and the desktop clock. Left is clear glass, right is more solid.</div>
            </div>
            <div className="text-[13px] tabular-nums text-ink-2">{settings.bar_opacity}%</div>
          </div>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={settings.bar_opacity}
            disabled={!on}
            aria-label="Taskbar transparency"
            onChange={(e) => updateSettings({ bar_opacity: Number(e.target.value) })}
            className="w-full mt-3 accent-indigo disabled:opacity-40"
          />
        </div>
        <Row title="Bar on top" text="Put the bar along the top edge of your main screen instead of the bottom.">
          <Toggle checked={settings.bar_top} disabled={!on} onChange={(v) => updateSettings({ bar_top: v })} label="Bar on top" />
        </Row>
        <Row title="Where on the edge" text="Left, middle or right along the edge you picked. Left and right sides of the screen are not available yet.">
          <div className={on && !settings.bar_flush ? '' : 'opacity-40 pointer-events-none'}>
            <Tabs
              value={settings.bar_align}
              onChange={(v) => updateSettings({ bar_align: v })}
              items={[
                { id: 'left', label: 'Left' },
                { id: 'center', label: 'Middle' },
                { id: 'right', label: 'Right' },
              ]}
            />
          </div>
        </Row>
        <Row title="Edge to edge" text="Stretch the bar along the whole edge with square corners, like the Windows taskbar, instead of a floating pill.">
          <Toggle checked={settings.bar_flush} disabled={!on} onChange={(v) => updateSettings({ bar_flush: v })} label="Edge to edge" />
        </Row>
        <Row title="Search" text="The same four choices as the Windows taskbar: hidden, just the icon, icon and word, or a search box. The box is frosted glass.">
          <div className={on ? '' : 'opacity-40 pointer-events-none'}>
            <Tabs
              value={settings.bar_search}
              onChange={(v) => updateSettings({ bar_search: v })}
              items={[
                { id: 'hidden', label: 'Hidden' },
                { id: 'icon', label: 'Icon' },
                { id: 'label', label: 'Icon and label' },
                { id: 'box', label: 'Search box' },
              ]}
            />
          </div>
        </Row>
        <Row title="Start button" text="Pick how the Start button looks. It always opens the Windows Start menu.">
          <div className={on ? '' : 'opacity-40 pointer-events-none'}>
            <Tabs
              value={settings.bar_start}
              onChange={(v) => updateSettings({ bar_start: v })}
              items={[
                { id: 'logo', label: 'Windows logo' },
                { id: 'nexora', label: 'NEXORA' },
                { id: 'glass', label: 'Glass tile' },
                { id: 'orb', label: 'Orb' },
              ]}
            />
          </div>
        </Row>
        <Row title="Icon size" text="Smaller icons fit more apps on the dock before the more button shows up.">
          <div className={on ? '' : 'opacity-40 pointer-events-none'}>
            <Tabs
              value={settings.bar_size}
              onChange={(v) => updateSettings({ bar_size: v })}
              items={[
                { id: 'small', label: 'Small' },
                { id: 'medium', label: 'Medium' },
                { id: 'large', label: 'Large' },
              ]}
            />
          </div>
        </Row>
        <Row title="Task view button" text="A button for Win+Tab, to see all your open windows and desktops.">
          <Toggle checked={settings.bar_task_view} disabled={!on} onChange={(v) => updateSettings({ bar_task_view: v })} label="Task view button" />
        </Row>
        <Row title="Clock and date" text="Show the time and date at the right end of the dock.">
          <Toggle checked={settings.bar_clock} disabled={!on} onChange={(v) => updateSettings({ bar_clock: v })} label="Show the clock" />
        </Row>
        <Row title="Show wireless batteries" text="Headphones, mouse, keyboard and controllers with their charge, next to the clock.">
          <Toggle checked={settings.device_strip} disabled={!on} onChange={(v) => updateSettings({ device_strip: v })} label="Show wireless batteries on the bar" />
        </Row>
      </section>
      <section>
        <SectionTitle>Dynamic Island and desktop clock</SectionTitle>
        <Row title="Dynamic Island" text="A small pill at the top of your screen that shows the time and pops open for things worth seeing: plugged in or unplugged, battery low, memory nearly full, and what the Super Agent just did. It ignores the mouse, uses almost no power and goes away while Game Mode is on.">
          <Toggle checked={settings.island_on} onChange={(v) => updateSettings({ island_on: v })} label="Dynamic Island" />
        </Row>
        <Row title="Desktop clock" text="A big, glassy time and date on your desktop, behind your windows.">
          <Toggle checked={settings.clock_on} onChange={(v) => updateSettings({ clock_on: v })} label="Desktop clock" />
        </Row>
        <Row title="Clock position" text="Which corner of the screen the desktop clock sits in.">
          <div className={settings.clock_on ? '' : 'opacity-40 pointer-events-none'}>
            <Tabs
              value={settings.clock_pos}
              onChange={(v) => updateSettings({ clock_pos: v })}
              items={[
                { id: 'tc', label: 'Top center' },
                { id: 'tr', label: 'Top right' },
                { id: 'tl', label: 'Top left' },
                { id: 'br', label: 'Bottom right' },
                { id: 'bl', label: 'Bottom left' },
                { id: 'c', label: 'Center' },
              ]}
            />
          </div>
        </Row>
        <Row title="Place with arrows" text="Unlock the layout first. Each press moves it 20 pixels. This works even if you cannot drag.">
          <div className="flex flex-col gap-1.5">
            <NudgePad label="clock" disabled={settings.layout_locked} />
            <NudgePad label="island" disabled={settings.layout_locked} />
          </div>
        </Row>
        <Row title="Lock layout" text="Unlock to drag the Dynamic Island and the desktop clock anywhere on screen while this page is open (look for the dashed outline). Lock it again when they are where you want them. The time follows your Windows 12 or 24 hour setting.">
          <div className="flex items-center gap-3">
            <button
              className="text-[12px] text-ink-3 underline-offset-2 hover:underline"
              onClick={() => updateSettings({ island_dx: 0, island_dy: 0, clock_dx: 0, clock_dy: 0 })}
            >
              Reset places
            </button>
            <Toggle checked={settings.layout_locked} onChange={(v) => updateSettings({ layout_locked: v })} label="Lock layout" />
          </div>
        </Row>
      </section>
      <section>
        <SectionTitle>Glass across Windows</SectionTitle>
        <Row title="Glass Start menu, notifications and quick settings" text="Turns on Windows' own transparency effects, so the Start menu, notification panel, Wi-Fi and sound panel, and window title bars become see-through acrylic. Turn it off for solid panels. This only flips the Windows setting under Personalization, Colors, and never touches system files.">
          <Toggle checked={winGlass ?? true} disabled={winGlass === null} onChange={(v) => void setGlass(v)} label="Windows transparency effects" />
        </Row>
        <div className="mt-2 text-xs text-ink-3 px-1">Windows draws those panels itself and does not let other programs repaint them, so this is the safe way to get the glass look there. The File Explorer window keeps Windows' own look.</div>
      </section>
      <div className="text-xs text-ink-3 px-1">Icons of other programs that live next to the Windows clock are not on this bar yet. Turn the bar off any time to reach them, or right-click the bar.</div>
    </div>
  );
}
