import { useEffect, useState, type ReactNode } from 'react';
import { ExternalLink, Moon, Plus, RotateCcw, Sparkles, Sun, X } from 'lucide-react';
import { api, openExternal } from '../services/api';
import { useApp } from '../lib/app-state';
import { bytes, cx } from '../lib/format';
import { PageHeader, SectionTitle, Spinner, Toggle } from '../components/ui';
import type { CommunityInfo, Theme, WeekDay } from '../types';
import { AdminButton } from '../components/AdminNotice';
import { MEMORY_CARE } from '../components/Guide';

import { useElevated } from '../lib/admin';

const DAYS: Array<[WeekDay, string]> = [['MON', 'Monday'], ['TUE', 'Tuesday'], ['WED', 'Wednesday'], ['THU', 'Thursday'], ['FRI', 'Friday'], ['SAT', 'Saturday'], ['SUN', 'Sunday']];
const hourLabel = (h: number) => `${h % 12 === 0 ? 12 : h % 12}:00 ${h < 12 ? 'AM' : 'PM'}`;
import { checkForUpdate, openUpdate, useUpdates } from '../lib/updates';

const AUTO_CLEAN: [number, string][] = [
  [0, 'Off'],
  [1, 'Every day'],
  [3, 'Every 3 days'],
  [7, 'Every week (recommended)'],
  [14, 'Every 2 weeks'],
  [30, 'Every month'],
];

function Row({ title, body, children }: { title: string; body: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-6 px-5 py-4 border-t hairline first:border-t-0">
      <div className="flex-1">
        <div className="font-medium">{title}</div>
        <p className="text-[13px] text-ink-2 mt-0.5 max-w-[60ch]">{body}</p>
      </div>
      {children}
    </div>
  );
}

export function SettingsView() {
  const { settings, updateSettings, isLowEnd, lite, toast } = useApp();
  const [exclusions, setExclusions] = useState<string[]>([]);
  const [newEx, setNewEx] = useState('');
  const [version, setVersion] = useState('');
  const update = useUpdates();
  const elevated = useElevated();
  const [freeing, setFreeing] = useState(false);
  const freeNow = async () => {
    setFreeing(true);
    try {
      const b = await api.freeMemoryNow();
      toast(b > 50 * 1024 * 1024 ? `${bytes(b)} more memory is free for your apps` : 'Your apps were already using memory well.');
    } catch (e) {
      toast((e as Error).message, 'error');
    } finally {
      setFreeing(false);
    }
  };
  const [community, setCommunity] = useState<CommunityInfo | null>(null);
  useEffect(() => {
    api.communityInfo().then(setCommunity).catch(() => undefined);
    api.exclusions().then(setExclusions).catch(() => undefined);
    api.version().then(setVersion).catch(() => undefined);
  }, []);
  if (!settings) return null;

  const addEx = async () => {
    try {
      await api.addExclusion(newEx);
      setExclusions(await api.exclusions());
      setNewEx('');
    } catch (e) {
      toast((e as Error).message, 'error');
    }
  };

  return (
    <div className="animate-fade-up space-y-6 max-w-[880px]">
      <PageHeader module="settings" eyebrow="Settings" title="Make NEXORA yours" />

      <section>
        <SectionTitle>Appearance</SectionTitle>
        <div className="panel">
          <Row title="Theme" body="Aurora has glass and glow. Midnight is flat and calm. Daylight is the light version.">
            <div className="inline-flex p-1 rounded-full bg-shade/25 border border-fg/10 gap-1">
              {([['aurora', Sparkles, 'Aurora'], ['midnight', Moon, 'Midnight'], ['daylight', Sun, 'Daylight']] as const).map(([id, Icon, label]) => (
                <button key={id} onClick={() => updateSettings({ theme: id as Theme })} className={cx('h-8 px-4 rounded-full text-[13px] flex items-center gap-1.5', settings.theme === id ? 'bg-fg/15 text-ink' : 'text-ink-2 hover:text-ink')}>
                  <Icon className="size-3.5" /> {label}
                </button>
              ))}
            </div>
          </Row>
          <Row title="Lite interface" body={`Turns off blur, shadows and animation to keep NEXORA light on older PCs.${isLowEnd ? ' Suggested for this PC.' : ''}`}>
            <Toggle checked={lite} onChange={(v) => updateSettings({ lite_mode: v })} label="Lite interface" />
          </Row>
          <Row title="Reduce motion" body="Removes movement but keeps the full look.">
            <Toggle checked={settings.reduce_motion} onChange={(v) => updateSettings({ reduce_motion: v })} label="Reduce motion" />
          </Row>
        </div>
      </section>

      <section>
        <SectionTitle>Cleaning safety</SectionTitle>
        <div className="panel">
          <Row title="Keep a restorable copy by default" body="Cleaned files move to quarantine instead of being deleted straight away.">
            <Toggle checked={settings.quarantine_enabled} onChange={(v) => updateSettings({ quarantine_enabled: v })} label="Quarantine by default" />
          </Row>
          <Row title="Keep quarantined files for" body="After this, they're removed for good on the next start.">
            <select className="field w-32 num" value={settings.keep_quarantine_days} onChange={(e) => updateSettings({ keep_quarantine_days: Number(e.target.value) })} aria-label="Days to keep">
              {[3, 7, 14, 30, 60, 90].map((d) => (
                <option key={d} value={d}>{d} days</option>
              ))}
            </select>
          </Row>
          <Row
            title="Community cleaning rules"
            body={`Adds ${community ? community.bundled_entries.toLocaleString() : '4,000+'} app rules from the Winapp2 project (${community?.license ?? 'CC BY-SA 4.0'}). They are never ticked for you, can't reach personal folders, and rules with a warning are marked.`}
          >
            <Toggle checked={settings.community_rules} onChange={(v) => updateSettings({ community_rules: v })} label="Community cleaning rules" />
          </Row>
          <div className="px-5 py-4 border-t hairline">
            <div className="font-medium">Never clean these folders</div>
            <p className="text-[13px] text-ink-2 mt-0.5">Anything inside is skipped by every scan.</p>
            <form className="flex gap-2 mt-3" onSubmit={(e) => { e.preventDefault(); addEx(); }}>
              <input className="field num" placeholder="C:\Users\you\AppData\Local\MyApp" value={newEx} onChange={(e) => setNewEx(e.target.value)} aria-label="Folder to exclude" />
              <button className="btn-ghost" disabled={!newEx.trim()}><Plus className="size-4" /> Add</button>
            </form>
            {exclusions.length > 0 && (
              <ul className="mt-3 space-y-1">
                {exclusions.map((e) => (
                  <li key={e} className="flex items-center justify-between rounded-xl bg-shade/20 px-3 py-1.5 text-xs">
                    <span className="num truncate" data-selectable>{e}</span>
                    <button aria-label={`Remove ${e}`} className="text-ink-3 hover:text-bad" onClick={async () => { await api.removeExclusion(e); setExclusions(await api.exclusions()); }}>
                      <X className="size-3.5" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      </section>

      <section>
        <SectionTitle>In the background</SectionTitle>
        <div className="panel">
          <Row title="Keep NEXORA in the tray when I close the window" body="Game Mode auto start, memory care and smart throttling keep working. The window itself closes completely, so NEXORA uses only a few tens of MB in the tray. Click the tray icon to open it again, right-click to quit.">
            <Toggle checked={settings.close_to_tray} onChange={(v) => updateSettings({ close_to_tray: v })} label="Close to tray" />
          </Row>
          <Row title="Start with Windows" body="Opens quietly in the tray when you sign in, so Game Mode is ready when you start a game.">
            <Toggle checked={settings.start_with_windows} onChange={(v) => updateSettings({ start_with_windows: v })} label="Start with Windows" />
          </Row>
          <Row title="Memory care" body="Every 30 minutes suits most PCs, and helps most on PCs with 8 GB of RAM or less. It releases memory idle background apps are holding, plus Windows' cached memory when NEXORA runs as administrator, only when RAM is at least 70% used and no game is running. Apps you're using are never touched and nothing is closed.">
            <div className="flex items-center gap-2">
              <select className="field w-56" value={settings.memory_care_minutes} onChange={(e) => updateSettings({ memory_care_minutes: Number(e.target.value) })} aria-label="Memory care">
                {MEMORY_CARE.map(([v, l]) => (
                  <option key={v} value={v}>{l}</option>
                ))}
              </select>
              <button className="btn-ghost btn-sm" disabled={freeing} onClick={freeNow}>
                {freeing ? <Spinner className="size-3.5" /> : null} Free memory now
              </button>
            </div>
          </Row>
          <Row title="Smart background throttling" body="When your PC is overloaded, heavy background apps are slowed for a moment so the app you're using stays fast. Nothing is closed and everything goes back by itself.">
            <Toggle checked={settings.smart_throttle} onChange={(v) => updateSettings({ smart_throttle: v })} label="Smart background throttling" />
          </Row>
          <Row title="Automatic cleanup" body="Cleans safe junk (temp files, caches, old logs and crash reports) in the background while you're away from the PC, plugged in and not gaming. It uses only spare disk time, keeps restorable copies when Quarantine is on, and tells you how much it freed.">
            <select className="field w-56" value={settings.auto_clean_days} onChange={(e) => updateSettings({ auto_clean_days: Number(e.target.value) })} aria-label="Automatic cleanup">
              {AUTO_CLEAN.map(([v, l]) => (
                <option key={v} value={v}>{l}</option>
              ))}
            </select>
          </Row>
          <Row title="Warn me when the disk is almost full" body="A notification, at most once a day, when your Windows drive has less than 10% free (and under 15 GB).">
            <Toggle checked={settings.low_disk_alert} onChange={(v) => updateSettings({ low_disk_alert: v })} label="Low disk warning" />
          </Row>
          <Row title="Desktop widget" body="When you close NEXORA to the tray, a small widget appears in the top right corner of your desktop, behind your other windows, with live CPU, memory and disk, Free RAM, a quick scan and clean, Game Mode, Recycle Bin and power plan. It goes away by itself when Game Mode starts and returns afterwards. Close it with the X, or lock it where you like.">
            <div className="flex items-center gap-3">
              <button className="btn-ghost btn-sm" onClick={() => api.widgetShow()}>Show now</button>
              <Toggle checked={settings.widget_animated} onChange={(v) => { updateSettings({ widget_animated: v }); window.setTimeout(() => api.petRefresh(), 400); }} label="Animate the widget assistant" />
              <Toggle checked={settings.widget_on_close} onChange={(v) => updateSettings({ widget_on_close: v })} label="Show the desktop widget when NEXORA is closed" />
            </div>
          </Row>
          <Row title="Desktop buddy" body="Nex or Mira lives with the widget. They wander your desktop behind your apps, fly like a superhero to the widget button you press and tap it with their hand, sweep the desktop with a brush or scanner while a job runs, and ride their spaceship. Drag, toss or shake them, double-click to drop them, right-click for a ship ride, poke them too much and they get annoyed. They are tiny, only exist while the widget does, and leave the moment Game Mode starts. Turn off roaming and they just sit on the widget.">
            <div className="flex items-center gap-3">
              <select
                className="field w-28"
                value={settings.pet_kind}
                onChange={(e) => { updateSettings({ pet_kind: e.target.value === 'mira' ? 'mira' : 'nex' }); window.setTimeout(() => api.petRefresh(), 400); }}
                aria-label="Which buddy"
              >
                <option value="nex">Nex (boy)</option>
                <option value="mira">Mira (girl)</option>
              </select>
              <Toggle checked={settings.pet_roam} onChange={(v) => { updateSettings({ pet_roam: v }); window.setTimeout(() => api.petRefresh(), 400); }} label="Let the buddy roam the desktop" />
              <Toggle checked={settings.pet_on} onChange={(v) => { updateSettings({ pet_on: v }); window.setTimeout(() => api.petRefresh(), 400); }} label="Show the desktop buddy" />
            </div>
          </Row>
          <Row title="Battery mode (laptops)" body="Turns on Windows Energy Saver when you unplug and keeps NEXORA quiet on battery. Choose when it starts under Performance › Battery. Nothing changes on a desktop PC.">
            <Toggle checked={settings.battery_mode} onChange={(v) => updateSettings({ battery_mode: v })} label="Battery mode" />
          </Row>
          <Row title="Notifications" body="A Windows notification when a scan or cleanup finishes while you're in another app, and when Game Mode turns on or off by itself.">
            <Toggle checked={settings.notifications} onChange={(v) => updateSettings({ notifications: v })} label="Notifications" />
          </Row>
          <Row title="How to use NEXORA" body="The short guide shown after install and updates.">
            <button className="btn-ghost btn-sm" onClick={() => window.dispatchEvent(new Event('nexora:guide'))}>Show the guide</button>
          </Row>
        </div>
      </section>

      <section>
        <SectionTitle>Weekly care</SectionTitle>
        <div className="panel">
          <Row title="Open NEXORA once a week for a Smart scan" body="Windows Task Scheduler opens NEXORA at the time you pick and starts a scan. Nothing is cleaned until you look at the results and click. No NEXORA process runs in between.">
            <Toggle checked={settings.weekly_care} onChange={(v) => updateSettings({ weekly_care: v })} label="Weekly care" />
          </Row>
          {settings.weekly_care && (
            <Row title="When" body="If your PC is off or asleep then, it simply waits for next week.">
              <div className="flex gap-2">
                <select className="field w-36" value={settings.weekly_care_day} onChange={(e) => updateSettings({ weekly_care_day: e.target.value as WeekDay })} aria-label="Day">
                  {DAYS.map(([id, label]) => (
                    <option key={id} value={id}>{label}</option>
                  ))}
                </select>
                <select className="field w-32 num" value={settings.weekly_care_hour} onChange={(e) => updateSettings({ weekly_care_hour: Number(e.target.value) })} aria-label="Time">
                  {Array.from({ length: 24 }, (_, h) => (
                    <option key={h} value={h}>{hourLabel(h)}</option>
                  ))}
                </select>
              </div>
            </Row>
          )}
        </div>
      </section>

      <section>
        <SectionTitle>Game Mode</SectionTitle>
        <div className="panel">
          <Row title="Auto start" body="Turn Game Mode on by itself when any game starts: known games, anything in a Steam, Epic, Xbox, GOG, EA, Ubisoft or Battle.net folder, and any other fullscreen 3D game. Works while NEXORA is open or in the tray.">
            <Toggle checked={settings.auto_game_mode} onChange={(v) => updateSettings({ auto_game_mode: v })} label="Auto start Game Mode" />
          </Row>
        </div>
      </section>

      <section>
        <SectionTitle>About</SectionTitle>
        <div className="panel">
          <Row title="Check for updates automatically" body={update.info ? `NEXORA ${update.info.version} is ready to install.` : update.message || 'When NEXORA opens, it asks GitHub for a newer release. Nothing about your PC is sent.'}>
            <div className="flex items-center gap-3">
              {update.info ? (
                <button className="btn-primary btn-sm" onClick={openUpdate}>
                  Update to {update.info.version}
                </button>
              ) : (
                <button className="btn-ghost btn-sm" onClick={() => checkForUpdate(false)} disabled={update.checking}>
                  {update.checking ? 'Checking…' : 'Check now'}
                </button>
              )}
              <Toggle checked={settings.update_check} onChange={(v) => updateSettings({ update_check: v })} label="Check for updates automatically" />
            </div>
          </Row>
          <Row title="Administrator rights" body={elevated ? 'NEXORA is running as administrator, so system repairs, drive optimizing and the FPS meter work. Close and reopen NEXORA normally to go back.' : 'NEXORA runs with normal rights. A few tools (system repairs, drive optimizing, the FPS meter, leftovers in Program Files) need administrator rights. Windows asks first.'}>
            {elevated ? <span className="text-[13px] text-ok">On</span> : <AdminButton />}
          </Row>
          <Row title={`NEXORA ${version}`} body="Open source under the MIT license. No accounts, no telemetry, no background service. The only time it goes online is to check for updates and install app updates you choose.">
            <div className="flex gap-2">
              <button className="btn-ghost btn-sm" onClick={() => openExternal('https://github.com/ossamamehmood/NEXORA')}>
                Source <ExternalLink className="size-3" />
              </button>
              <button className="btn-ghost btn-sm" onClick={() => updateSettings({ onboarded: false })}>
                <RotateCcw className="size-3" /> Show welcome
              </button>
              <button className="btn-ghost btn-sm" onClick={() => openExternal('https://github.com/ossamamehmood/NEXORA/issues/new/choose')}>
                Report a problem <ExternalLink className="size-3" />
              </button>
            </div>
          </Row>
        </div>
      </section>
    </div>
  );
}
