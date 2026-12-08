import { useState } from 'react';
import { ArrowLeft, ArrowRight, Eye, FolderLock, RotateCcw } from 'lucide-react';
import { applyTheme, useApp } from '../lib/app-state';
import { cx } from '../lib/format';
import { BrandMark } from '../components/Brand';
import { Emblem } from '../components/Emblem';
import { Toggle } from '../components/ui';
import type { Theme } from '../types';

const PROMISES = [
  { icon: Eye, title: 'Scans only look', body: 'Every scan is read-only. You see each file, its size and why it was picked before anything changes.' },
  { icon: RotateCcw, title: 'Everything is restorable', body: 'Cleaned files go to quarantine for 14 days by default. One click brings them back.' },
  { icon: FolderLock, title: 'Your files stay yours', body: 'Cleanup can never reach Documents, Desktop, Pictures or system files. Other tools only move what you tick, to the Recycle Bin.' },
];

/** First run: three short steps, then straight into Smart Care. */
export function Onboarding() {
  const { settings, updateSettings, isLowEnd } = useApp();
  const [step, setStep] = useState(0);
  const [theme, setTheme] = useState<Theme>(settings?.theme ?? 'aurora');
  const [lite, setLite] = useState<boolean>(settings?.lite_mode ?? isLowEnd);
  const [community, setCommunity] = useState(settings?.community_rules ?? false);

  const finish = () => updateSettings({ theme, lite_mode: lite, community_rules: community, onboarded: true });

  return (
    <div className="flex-1 min-h-0 grid place-items-center px-8 pb-10 relative">
      <div className="w-full max-w-[760px] animate-fade-up" key={step}>
        {step === 0 && (
          <div className="text-center flex flex-col items-center">
            <div className="relative mb-8">
              <div className="absolute -inset-14 rounded-full opacity-60 animate-drift pointer-events-none" style={{ background: 'radial-gradient(circle, #ff5fc6 0%, #7b3cff 45%, transparent 70%)' }} aria-hidden />
              <BrandMark size={132} />
            </div>
            <h1 className="font-display text-[46px] leading-[1.02] font-semibold tracking-[-0.03em]">A cleaner PC, nothing broken.</h1>
            <p className="text-ink-2 text-[17px] mt-4 max-w-[50ch]">NEXORA clears junk, checks your protection, frees memory and boosts games. Free, open source, and it never touches your files.</p>
          </div>
        )}

        {step === 1 && (
          <div>
            <h1 className="font-display text-[34px] font-semibold tracking-[-0.02em] text-center">Three promises</h1>
            <p className="text-ink-2 text-center mt-2">They hold in every part of the app, including Game Mode.</p>
            <div className="grid grid-cols-3 gap-4 mt-8">
              {PROMISES.map(({ icon: Icon, title, body }) => (
                <div key={title} className="panel !rounded-2xl p-5">
                  <span className="size-10 rounded-xl grid place-items-center bg-fg/10 mb-4"><Icon className="size-5" /></span>
                  <div className="font-medium">{title}</div>
                  <p className="text-[13px] text-ink-2 mt-1.5 leading-relaxed">{body}</p>
                </div>
              ))}
            </div>
          </div>
        )}

        {step === 2 && (
          <div>
            <h1 className="font-display text-[34px] font-semibold tracking-[-0.02em] text-center">Make it yours</h1>
            <p className="text-ink-2 text-center mt-2">You can change all of this later in Settings.</p>
            <div className="grid grid-cols-3 gap-4 mt-8">
              {([['aurora', 'Aurora', 'Glass, glow and colour.'], ['midnight', 'Midnight', 'Flat and calm. Lightest on older PCs.'], ['daylight', 'Daylight', 'The light version, for bright rooms.']] as const).map(([id, name, body]) => (
                <button key={id} onClick={() => { setTheme(id); applyTheme(id, false); }} className={cx('panel !rounded-2xl p-5 text-left transition', theme === id ? 'ring-2 ring-magenta/80' : 'opacity-80 hover:opacity-100')} aria-pressed={theme === id}>
                  <div className="h-20 rounded-xl mb-4 border border-fg/10" style={{ background: id === 'aurora' ? 'radial-gradient(circle at 20% 20%, #ff5fc6, transparent 55%), radial-gradient(circle at 85% 85%, #3be6f7, transparent 55%), #3b158f' : id === 'daylight' ? 'radial-gradient(circle at 20% 20%, #ffb4e6, transparent 55%), radial-gradient(circle at 85% 85%, #a8ecf7, transparent 55%), #f3edff' : '#141020' }} />
                  <div className="font-medium">{name}</div>
                  <p className="text-[13px] text-ink-2 mt-1">{body}</p>
                </button>
              ))}
            </div>
            <div className="panel !rounded-2xl mt-4">
              <div className="flex items-center gap-4 px-5 py-4">
                <div className="flex-1">
                  <div className="font-medium">Lite interface</div>
                  <p className="text-[13px] text-ink-2">No blur or animation.{isLowEnd ? ' Suggested for this PC.' : ''}</p>
                </div>
                <Toggle checked={lite} onChange={setLite} label="Lite interface" />
              </div>
              <div className="flex items-center gap-4 px-5 py-4 border-t hairline">
                <Emblem module="clean" size={36} />
                <div className="flex-1">
                  <div className="font-medium">Community cleaning rules</div>
                  <p className="text-[13px] text-ink-2">Adds 4,000+ app rules from the Winapp2 project. Off by default, and never ticked for you.</p>
                </div>
                <Toggle checked={community} onChange={setCommunity} label="Community cleaning rules" />
              </div>
            </div>
          </div>
        )}

        <div className="flex items-center justify-between mt-10">
          <button className={cx('btn-ghost', step === 0 && 'invisible')} onClick={() => setStep((s) => s - 1)}>
            <ArrowLeft className="size-4" /> Back
          </button>
          <div className="flex gap-2" aria-label={`Step ${step + 1} of 3`}>
            {[0, 1, 2].map((i) => (
              <span key={i} className={cx('h-1.5 rounded-full transition-all', i === step ? 'w-6 bg-ink' : 'w-1.5 bg-fg/30')} />
            ))}
          </div>
          {step < 2 ? (
            <button className="btn-primary" onClick={() => setStep((s) => s + 1)}>
              Next <ArrowRight className="size-4" />
            </button>
          ) : (
            <button className="btn-primary" onClick={finish}>
              Start <ArrowRight className="size-4" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
