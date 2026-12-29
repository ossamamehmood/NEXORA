import type { ReactNode } from 'react';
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

export function CustomizeView() {
  const { settings, updateSettings } = useApp();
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
        <Row title="Glass" text="Blur what is behind the bar, like frosted glass. Off gives a plain see-through tint.">
          <Toggle checked={settings.bar_blur} disabled={!on} onChange={(v) => updateSettings({ bar_blur: v })} label="Glass blur" />
        </Row>
        <div className="panel !rounded-2xl px-4 py-3 mt-3">
          <div className="flex items-center justify-between">
            <div>
              <div className="text-[13px] font-medium">Transparency</div>
              <div className="text-xs text-ink-3">Drag left for clear glass, right for a more solid bar.</div>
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
                { id: 'glass', label: 'Glass tile' },
                { id: 'logo', label: 'Logo' },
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
      <div className="text-xs text-ink-3 px-1">Icons of other programs that live next to the Windows clock are not on this bar yet. Turn the bar off any time to reach them, or right-click the bar.</div>
    </div>
  );
}
