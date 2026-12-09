import { useEffect, useState } from 'react';
import { ArrowLeft, ArrowRight, X } from 'lucide-react';
import { api } from '../services/api';
import { useApp } from '../lib/app-state';
import { cx } from '../lib/format';
import { Emblem, type Module } from './Emblem';
import { Toggle } from './ui';

const STEPS: Array<{ module: Module; title: string; body: string; points: string[] }> = [
  {
    module: 'care',
    title: 'Start with Smart Care',
    body: 'One scan looks at everything and changes nothing. You review what it found, untick anything you want to keep, then press Run.',
    points: ['Smart scan takes about 30 seconds, every few days is plenty.', 'Full scan adds a virus scan, deep disk cleanup, drive optimizing and Windows health. Run it monthly.', 'You can look at other pages while it runs. Their buttons pause until it finishes.'],
  },
  {
    module: 'clean',
    title: 'Free up space safely',
    body: "Cleanup removes caches, logs and leftovers, never your documents. Deep disk cleanup uses Windows' own Disk Cleanup for update leftovers and crash dumps.",
    points: ['Cleaned files stay restorable for 14 days in History.', 'My Clutter finds big files, duplicates and old installers. You decide what goes.', 'Applications updates desktop apps, Store apps and drivers from Windows Update.'],
  },
  {
    module: 'game',
    title: 'Game Mode starts by itself',
    body: 'Any game, not just ones NEXORA knows: when a game starts (even fullscreen ones from any store), NEXORA pauses background apps, frees memory, raises the game and keeps itself quiet. When the game closes, everything goes back.',
    points: ['Measured FPS shows the real difference on your PC: measure once with Game Mode off, once on.', 'Streaming? Turn on "I stream or record" so OBS stays smooth too.'],
  },
  {
    module: 'settings',
    title: 'NEXORA keeps working from the tray',
    body: 'Closing the window keeps NEXORA by the clock, using very little memory, so Game Mode and memory care keep working. Right-click the tray icon to quit.',
    points: [],
  },
];

/** "How to use NEXORA": shown on first launch and after each update, until "Don't show this again". */
export function Guide() {
  const { settings, updateSettings } = useApp();
  const [version, setVersion] = useState<string | null>(null);
  const [step, setStep] = useState(0);
  const [hide, setHide] = useState(false);
  const [forced, setForced] = useState(false);

  useEffect(() => {
    api.version().then(setVersion).catch(() => setVersion(''));
    const open = () => {
      setStep(0);
      setForced(true);
    };
    window.addEventListener('nexora:guide', open);
    return () => window.removeEventListener('nexora:guide', open);
  }, []);

  if (!settings || version === null) return null;
  const due = !settings.guide_hidden && settings.guide_seen !== version;
  if (!due && !forced) return null;

  const close = () => {
    setForced(false);
    updateSettings({ guide_seen: version, guide_hidden: hide || settings.guide_hidden });
  };
  const s = STEPS[step];
  const last = step === STEPS.length - 1;

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-shade/55" role="dialog" aria-modal="true" aria-labelledby="guide-title">
      <div className="panel dialog !rounded-3xl w-[600px] p-8 relative">
        <button className="absolute right-4 top-4 text-ink-3 hover:text-ink" onClick={close} aria-label="Close">
          <X className="size-4" />
        </button>
        <div className="eyebrow">{settings.guide_seen ? `What's new and how to use NEXORA ${version}` : 'How to use NEXORA'}</div>
        <div className="flex items-start gap-4 mt-4 min-h-[260px]" key={step}>
          <Emblem module={s.module} size={52} />
          <div className="flex-1 animate-fade-up">
            <h2 id="guide-title" className="font-display text-[26px] font-semibold tracking-[-0.02em] leading-tight">{s.title}</h2>
            <p className="text-ink-2 text-[14px] mt-2">{s.body}</p>
            {s.points.length > 0 && (
              <ul className="mt-4 space-y-2 text-[13.5px]">
                {s.points.map((p) => (
                  <li key={p} className="flex gap-2.5">
                    <span className="mt-[7px] size-1.5 rounded-full bg-magenta shrink-0" />
                    <span>{p}</span>
                  </li>
                ))}
              </ul>
            )}
            {last && (
              <div className="mt-4 rounded-2xl border border-fg/10 bg-shade/15 divide-y divide-fg/10">
                {(
                  [
                    ['close_to_tray', 'Keep NEXORA in the tray when I close it'],
                    ['auto_game_mode', 'Turn on Game Mode when a game starts'],
                    ['start_with_windows', 'Start NEXORA in the tray with Windows'],
                    ['notifications', 'Notify me when scans finish'],
                  ] as const
                ).map(([k, label]) => (
                  <div key={k} className="flex items-center gap-3 px-4 py-2.5 text-[13.5px]">
                    <span className="flex-1">{label}</span>
                    <Toggle checked={Boolean(settings[k])} onChange={(v) => updateSettings({ [k]: v })} label={label} />
                  </div>
                ))}
                <div className="flex items-center gap-3 px-4 py-2.5 text-[13.5px]">
                  <span className="flex-1">Memory care: how often should NEXORA free idle and cached memory when RAM gets busy? Every 30 minutes suits most PCs.</span>
                  <select className="field w-56" value={settings.memory_care_minutes} onChange={(e) => updateSettings({ memory_care_minutes: Number(e.target.value) })} aria-label="Memory care">
                    {MEMORY_CARE.map(([v, l]) => (
                      <option key={v} value={v}>{l}</option>
                    ))}
                  </select>
                </div>
              </div>
            )}
          </div>
        </div>
        <div className="mt-6 flex items-center gap-3">
          <label className="flex items-center gap-2 text-[13px] text-ink-2 cursor-pointer select-none">
            <input type="checkbox" checked={hide} onChange={(e) => setHide(e.target.checked)} />
            Don't show this again
          </label>
          <div className="flex-1 flex justify-center gap-1.5" aria-hidden>
            {STEPS.map((_, i) => (
              <span key={i} className={cx('h-1.5 rounded-full transition-all', i === step ? 'w-6 bg-magenta' : 'w-1.5 bg-fg/25')} />
            ))}
          </div>
          {step > 0 && (
            <button className="btn-ghost btn-sm" onClick={() => setStep(step - 1)}>
              <ArrowLeft className="size-3.5" /> Back
            </button>
          )}
          <button className="btn-primary btn-sm" onClick={() => (last ? close() : setStep(step + 1))}>
            {last ? 'Start using NEXORA' : 'Next'} {!last && <ArrowRight className="size-3.5" />}
          </button>
        </div>
      </div>
    </div>
  );
}

export const MEMORY_CARE: Array<[number, string]> = [
  [0, 'Off'],
  [10, 'Every 10 min'],
  [30, 'Every 30 min (recommended)'],
  [60, 'Every hour'],
  [120, 'Every 2 hours'],
  [240, 'Every 4 hours'],
];
