import { useEffect, useState } from 'react';
import { BatteryCharging, BatteryFull, BatteryLow, BatteryMedium, Leaf, Plug, Settings2 } from 'lucide-react';
import { api } from '../services/api';
import { useApp, usePoll } from '../lib/app-state';
import { cx } from '../lib/format';
import { Chip, Spinner, Toggle } from '../components/ui';
import type { BatteryHealth } from '../types';

const SAVER_AT: [number, string][] = [
  [100, 'As soon as I unplug'],
  [50, 'Below 50%'],
  [30, 'Below 30%'],
  [20, 'Below 20% (Windows default)'],
];

function timeLeft(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.round((sec % 3600) / 60);
  return h ? `${h} h ${m} min left` : `${m} min left`;
}

function healthWord(pct: number): [string, string] {
  if (pct >= 90) return ['Excellent', 'text-ok'];
  if (pct >= 80) return ['Good', 'text-ok'];
  if (pct >= 65) return ['Worn', 'text-warn'];
  return ['Needs replacing soon', 'text-bad'];
}

/** Laptop battery: live charge, health, battery mode and practical tips. */
export function BatteryView({ onOpenTweaks }: { onOpenTweaks: () => void }) {
  const { settings, updateSettings } = useApp();
  const [status] = usePoll(api.batteryStatus, 10_000);
  const [health, setHealth] = useState<BatteryHealth | null | undefined>(undefined);

  useEffect(() => {
    if (status?.present && health === undefined) api.batteryHealth().then(setHealth).catch(() => setHealth(null));
  }, [status?.present, health]);

  if (!status) return <div className="panel p-10 grid place-items-center"><Spinner /></div>;

  if (!status.present) {
    return (
      <section className="panel p-8 text-center">
        <Plug className="size-8 mx-auto text-ink-3" />
        <div className="font-display text-lg font-semibold mt-3">No battery found</div>
        <p className="text-[13px] text-ink-2 mt-1 max-w-[60ch] mx-auto">
          This page is for laptops and tablets. On a laptop, NEXORA finds the battery by itself, shows its health and turns on battery mode whenever you unplug. Nothing here changes a desktop PC.
        </p>
      </section>
    );
  }

  const pct = status.percent ?? 0;
  const Icon = status.charging ? BatteryCharging : pct >= 70 ? BatteryFull : pct >= 30 ? BatteryMedium : BatteryLow;
  const [word, tone] = health ? healthWord(health.health_pct) : ['', ''];
  const on = settings?.battery_mode ?? true;

  const tips: { title: string; body: string; action?: [string, () => void] }[] = [
    { title: 'Keep it between 20% and 80% when you can', body: "Lithium batteries wear fastest when they sit at 100% or run flat. Many laptops have a charge limit in the maker's app (Lenovo Vantage, MyASUS, Dell Power Manager, HP Support Assistant, Samsung Settings). Turn it on if you're mostly plugged in." },
    { title: 'Keep it cool', body: 'Heat is what ages a battery most. Avoid gaming on battery, keep the vents clear and don\'t charge it on a bed or sofa.' },
    { title: 'Lower the screen brightness', body: 'The screen uses more power than anything else on most laptops. A few steps down often adds an hour.', action: ['Open display settings', () => api.openWindowsSettings('display').catch(() => undefined)] },
    { title: 'Turn off lighter-weight extras', body: 'Transparency, animations and Store apps running in the background all cost battery. NEXORA can turn them off in one click, with Undo.', action: ['Open Speed tweaks', onOpenTweaks] },
    { title: 'Use a lower refresh rate on battery', body: 'A 120 or 144 Hz screen uses noticeably more power. Windows 11 can drop to 60 Hz on battery (Dynamic refresh rate in display settings).' },
    { title: 'Switch off what you aren\'t using', body: 'Bluetooth, the keyboard backlight and a second monitor all draw power. Quit apps you don\'t need instead of leaving them in the background.' },
  ];
  if (health && health.health_pct < 80) {
    tips.unshift({ title: 'Your battery is wearing out', body: `It now holds ${health.health_pct}% of what it did when new, so it runs out sooner. That's normal after a few hundred charges. If battery life is too short for you, a replacement from the laptop's maker brings it back.` });
  }

  return (
    <div className="space-y-5">
      <div className="grid grid-cols-3 gap-4">
        <section className="panel p-5">
          <div className="eyebrow">Charge</div>
          <div className="flex items-center gap-3 mt-2">
            <Icon className={cx('size-9', pct < 20 && !status.charging ? 'text-bad' : 'text-ink-2')} />
            <span className="num font-display text-[34px] font-semibold">{status.percent ?? '–'}%</span>
          </div>
          <p className="text-xs text-ink-3 mt-1.5">
            {status.on_battery ? (status.seconds_left ? timeLeft(status.seconds_left) : 'On battery') : status.charging ? 'Plugged in, charging' : 'Plugged in'}
            {status.saver_on ? ' · Energy Saver on' : ''}
          </p>
        </section>
        <section className="panel p-5">
          <div className="eyebrow">Health</div>
          {health === undefined ? (
            <div className="mt-4"><Spinner /></div>
          ) : health ? (
            <>
              <div className="flex items-baseline gap-2 mt-2">
                <span className="num font-display text-[34px] font-semibold">{health.health_pct}%</span>
                <span className={cx('text-sm', tone)}>{word}</span>
              </div>
              <p className="text-xs text-ink-3 mt-1.5 num">
                Holds {(health.full_mwh / 1000).toFixed(1)} of {(health.design_mwh / 1000).toFixed(1)} Wh it held new
              </p>
            </>
          ) : (
            <p className="text-xs text-ink-3 mt-3">Windows didn't report this battery's capacity.</p>
          )}
        </section>
        <section className="panel p-5">
          <div className="eyebrow">Charge cycles</div>
          <div className="num font-display text-[34px] font-semibold mt-2">{health?.cycles ?? '–'}</div>
          <p className="text-xs text-ink-3 mt-1.5">{health?.cycles ? 'Most laptop batteries are rated for 300 to 1000.' : 'Not every battery reports this.'}</p>
        </section>
      </div>

      <section className="panel p-5 flex items-start gap-4">
        <div className="size-10 rounded-lg grid place-items-center border hairline text-ink-2 shrink-0"><Leaf className="size-5" /></div>
        <div className="flex-1">
          <div className="flex items-center gap-2">
            <div className="font-display text-lg font-semibold">Battery mode</div>
            {on && status.on_battery && <Chip tone="ok">Active now</Chip>}
          </div>
          <p className="text-[13px] text-ink-2 mt-0.5 max-w-[78ch]">
            When you unplug, Windows' own Energy Saver turns on by itself, and back off when you plug in, even if NEXORA isn't running. NEXORA also goes quiet on battery: no background cleanup or memory care, busy background apps are slowed sooner, and you'll get a heads-up if you start a game. Heavy Full scan jobs wait for the charger.
          </p>
          {on && (
            <div className="flex items-center gap-2 mt-3 flex-wrap">
              <span className="text-xs text-ink-3">Turn on Energy Saver</span>
              {SAVER_AT.map(([v, label]) => (
                <button key={v} type="button" onClick={() => updateSettings({ battery_saver_at: v })} className={cx('px-3 py-1.5 rounded-lg text-xs border hairline transition', settings?.battery_saver_at === v ? 'bg-white/10 text-ink' : 'text-ink-2 hover:bg-white/5')}>
                  {label}
                </button>
              ))}
            </div>
          )}
        </div>
        <Toggle checked={on} onChange={(v) => updateSettings({ battery_mode: v })} label="Battery mode" />
      </section>

      <section className="panel">
        <div className="flex items-center gap-3 px-5 py-4 border-b hairline">
          <div className="flex-1">
            <div className="font-display text-lg font-semibold">Make the battery last longer</div>
            <p className="text-[13px] text-ink-2">Practical steps, most important first.</p>
          </div>
          <button type="button" className="btn-ghost btn-sm" onClick={() => api.openWindowsSettings('batterysaver').catch(() => undefined)}>
            <Settings2 className="size-4" /> Power &amp; battery settings
          </button>
        </div>
        <ul>
          {tips.map((t) => (
            <li key={t.title} className="flex items-start gap-4 px-5 py-4 border-b hairline last:border-0">
              <div className="flex-1">
                <div className="text-[14px] font-medium">{t.title}</div>
                <p className="text-[13px] text-ink-2 mt-0.5 max-w-[90ch]">{t.body}</p>
              </div>
              {t.action && (
                <button type="button" className="btn-ghost btn-sm shrink-0" onClick={t.action[1]}>
                  {t.action[0]}
                </button>
              )}
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
