import { useState } from 'react';
import { BatteryCharging, Check, Cpu, Gamepad2, MemoryStick, Plus, Power, RotateCcw, ShieldCheck, Trash2, X } from 'lucide-react';
import { api } from '../services/api';
import { useAction, useApp, usePoll } from '../lib/app-state';
import { bytes, clock, cx, relativeTime } from '../lib/format';
import { Chip, ConfirmButton, Empty, PageHeader, Spinner, Tabs, Toggle } from '../components/ui';
import type { GamePreset, GameProfile } from '../types';
import { FpsMeter } from './FpsMeter';

const PRESETS: Array<{ id: GamePreset; title: string; body: string; changes: string[] }> = [
  {
    id: 'Balanced',
    title: 'Balanced',
    body: 'Light touch for laptops and streaming.',
    changes: ['High-performance power plan (on AC)', 'Game at Above normal priority', 'Windows Game Mode on', 'NEXORA itself steps back'],
  },
  {
    id: 'Performance',
    title: 'Performance',
    body: 'The everyday choice for most PCs.',
    changes: ['Everything in Balanced', 'Game at High priority', 'Background apps at Below normal', 'Notifications paused', 'Game Bar background recording paused'],
  },
  {
    id: 'Maximum',
    title: 'Maximum',
    body: 'Squeezes the most from low-end PCs.',
    changes: ['Everything in Performance', 'Background apps in Efficiency mode', 'Unused memory released from idle apps'],
  },
];

export function GameModeView() {
  const { settings, updateSettings, toast } = useApp();
  const [state, refresh] = usePoll(api.game, 2000);
  const [tab, setTab] = useState<'apps' | 'profiles' | 'log'>('apps');
  const { busy, run } = useAction();
  const [preset, setPreset] = useState<GamePreset | null>(null);

  const active = state?.is_enabled ?? false;
  const chosen: GamePreset = preset ?? (active ? state!.preset : settings?.game_preset ?? state?.system_tier.recommended_preset ?? 'Performance');

  const toggle = async (enable: boolean, p: GamePreset = chosen) => {
    const r = await run('toggle', () => api.setGameMode(enable, p), enable ? `Game Mode on (${p})` : 'Game Mode off. Everything was restored.');
    if (r) {
      setPreset(null);
      refresh();
    }
  };

  return (
    <div className="animate-fade-up space-y-5">
      <PageHeader
        module="game"
        eyebrow="Game Mode"
        title="More frames, nothing broken"
        description="Every change is written to a recovery journal first and undone automatically when your game closes, when NEXORA closes, or on the next start after a crash."
      />

      {state?.recovered_from_crash && (
        <div className="panel p-4 flex items-center gap-3 border-ok/30">
          <RotateCcw className="size-4 text-ok" />
          <span className="text-[13px]">Your last Game Mode session didn't close cleanly. NEXORA restored your original settings.</span>
        </div>
      )}

      <section className={cx('panel relative overflow-hidden', active && 'border-transparent')}>
        {active && <div className="absolute inset-0 rounded-lg p-px brand-gradient [mask:linear-gradient(#000_0_0)_content-box_exclude,linear-gradient(#000_0_0)] pointer-events-none" aria-hidden />}
        <div className="grid grid-cols-[1fr_280px]">
          <div className="p-6">
            <div className="flex items-center gap-3">
              <div className={cx('size-11 rounded-lg grid place-items-center border', active ? 'border-magenta/40 bg-magenta/10 text-magenta' : 'hairline text-ink-2')}>
                <Gamepad2 className="size-5" />
              </div>
              <div className="flex-1 min-w-0">
                <div className="font-display text-xl font-semibold tracking-[-0.01em]">
                  {active ? (state?.active_game ? state.active_game.name : 'System tuned for gaming') : 'Game Mode is off'}
                </div>
                <div className="text-ink-2 text-[13px] mt-0.5">
                  {active
                    ? state?.active_game
                      ? `${state.active_game.executable} · ${bytes(state.active_game.memory_bytes)} · found ${state.active_game.source === 'library' ? 'in your game library' : state.active_game.source === 'fullscreen' ? 'as a fullscreen 3D game' : 'by profile'}`
                      : 'No game detected yet. Launch it, then press Apply again to prioritise it.'
                    : 'Pick a preset, start your game, then turn it on. Or let Auto start do it.'}
                </div>
              </div>
              {active && (
                <div className="text-right">
                  <div className="eyebrow">Session</div>
                  <div className="num text-xl mt-1">{clock(state?.session_duration_seconds ?? 0)}</div>
                </div>
              )}
            </div>

            <div role="radiogroup" aria-label="Preset" className="grid grid-cols-3 gap-3 mt-6">
              {PRESETS.map((p) => {
                const on = chosen === p.id;
                const rec = state?.system_tier.recommended_preset === p.id;
                return (
                  <button
                    key={p.id}
                    role="radio"
                    aria-checked={on}
                    onClick={() => setPreset(p.id)}
                    className={cx('text-left rounded-lg border p-4 transition-colors', on ? 'border-indigo/60 bg-indigo/[0.07]' : 'hairline hover:bg-raised')}
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-medium">{p.title}</span>
                      {rec && <Chip tone="info">for this PC</Chip>}
                    </div>
                    <p className="text-xs text-ink-3 mt-1">{p.body}</p>
                    <ul className="mt-3 space-y-1">
                      {p.changes.map((c) => (
                        <li key={c} className="flex gap-1.5 text-xs text-ink-2">
                          <Check className={cx('size-3 mt-0.5 shrink-0', on ? 'text-indigo' : 'text-ink-3')} />
                          {c}
                        </li>
                      ))}
                    </ul>
                  </button>
                );
              })}
            </div>

            <div className="flex items-center gap-2 mt-6">
              {!active ? (
                <button className="btn h-11 px-6 font-semibold text-[#07080d] brand-gradient hover:brightness-110" disabled={busy === 'toggle' || !state} onClick={() => toggle(true)}>
                  {busy === 'toggle' ? <Spinner /> : <Power className="size-4" />} Turn on Game Mode
                </button>
              ) : (
                <>
                  <button className="btn-ghost h-11 px-5" disabled={busy === 'toggle'} onClick={() => toggle(false)}>
                    {busy === 'toggle' ? <Spinner /> : <RotateCcw className="size-4" />} Turn off and restore
                  </button>
                  {chosen !== state?.preset || !state?.active_game ? (
                    <button className="btn-primary h-11" disabled={busy === 'toggle'} onClick={() => toggle(true)}>
                      Apply {chosen}
                    </button>
                  ) : null}
                </>
              )}
            </div>
          </div>

          <aside className="border-l hairline p-5 space-y-5 bg-sunken/40">
            <div>
              <div className="eyebrow mb-3">This PC</div>
              <div className="space-y-2 text-[13px]">
                <div className="flex items-center gap-2"><MemoryStick className="size-3.5 text-ink-3" /> <span className="num">{state?.system_tier.total_ram_gb ?? '—'} GB</span> RAM</div>
                <div className="flex items-center gap-2"><Cpu className="size-3.5 text-ink-3" /> <span className="num">{state?.system_tier.logical_cpus ?? '—'}</span> threads</div>
                <div className="flex items-center gap-2"><BatteryCharging className="size-3.5 text-ink-3" /> {state?.system_tier.on_battery ? 'On battery' : state?.system_tier.on_battery === false ? 'Plugged in' : 'Desktop power'}</div>
              </div>
              {state?.system_tier.is_low_end && <p className="text-xs text-ink-2 mt-3">This is a lighter PC, so Maximum is recommended. Lite interface is on to save resources.</p>}
              {state?.system_tier.on_battery && <p className="text-xs text-warn mt-3">On battery the power plan is left alone to protect battery life.</p>}
            </div>
            <label className="flex items-start gap-3 cursor-pointer">
              <Toggle checked={settings?.auto_game_mode ?? false} onChange={(v) => updateSettings({ auto_game_mode: v })} label="Auto start" />
              <span className="text-[13px] leading-snug">
                <span className="font-medium">Auto start</span>
                <span className="block text-ink-3 text-xs mt-0.5">Turns on when any game starts, even fullscreen games NEXORA has never seen, while NEXORA is open or in the tray. Uses your last preset.</span>
              </span>
            </label>
            <label className="flex items-start gap-3 cursor-pointer">
              <Toggle checked={settings?.streaming ?? false} onChange={(v) => updateSettings({ streaming: v })} label="I stream or record" />
              <span className="text-[13px] leading-snug">
                <span className="font-medium">I stream or record</span>
                <span className="block text-ink-3 text-xs mt-0.5">Raises OBS, Streamlabs, XSplit and similar apps, and keeps the game at Above normal so your stream never drops frames. Applies next time Game Mode turns on.</span>
              </span>
            </label>
            <div className="text-xs text-ink-3 flex gap-2">
              <ShieldCheck className="size-3.5 shrink-0 mt-0.5 text-ok" />
              Anti-cheat, audio, voice chat, overlays, drivers and Windows itself are never touched. No services are stopped. Start your game before or after: NEXORA picks it up either way.
            </div>
          </aside>
        </div>

        {active && state && state.actions.length > 0 && (
          <div className="border-t hairline px-6 py-4 grid grid-cols-2 gap-x-8 gap-y-2.5">
            {state.actions.map((a) => (
              <div key={a.id} className="flex items-start gap-2.5 text-[13px]">
                {a.applied ? <Check className="size-4 text-ok shrink-0" /> : <X className="size-4 text-ink-3 shrink-0" />}
                <span>
                  <span className="font-medium">{a.label}.</span> <span className="text-ink-2">{a.detail}</span>
                </span>
              </div>
            ))}
          </div>
        )}
      </section>

      <FpsMeter gameModeOn={active} />

      <section className="panel p-5">
        <div className="flex items-center justify-between mb-4">
          <Tabs value={tab} onChange={setTab} items={[{ id: 'apps', label: 'Background apps' }, { id: 'profiles', label: 'Game profiles' }, { id: 'log', label: 'Activity' }]} />
        </div>
        {tab === 'apps' && <BackgroundApps />}
        {tab === 'profiles' && <Profiles onToast={toast} />}
        {tab === 'log' && (
          <ul className="space-y-2 max-h-80 overflow-y-auto">
            {(state?.activity_logs ?? []).map((l, i) => (
              <li key={i} className="flex gap-4 text-[13px]">
                <span className="num text-2xs text-ink-3 w-20 shrink-0 pt-0.5">{relativeTime(l.timestamp)}</span>
                <span className="eyebrow w-20 shrink-0 pt-0.5">{l.event_type}</span>
                <span className="text-ink-2">{l.message}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

function BackgroundApps() {
  const [apps, refresh] = usePoll(api.backgroundApps, 6000);
  const { busy, run } = useAction();
  if (!apps) return <div className="skeleton h-32" />;
  if (!apps.length) return <Empty icon={<Check className="size-5" />} title="Nothing heavy running" body="No background app is using much memory or CPU right now." />;
  return (
    <>
      <p className="text-[13px] text-ink-2 mb-3">Game Mode never closes apps on its own. If one of these is slowing your game, you can close it here. Save your work first.</p>
      <table className="w-full text-[13px]">
        <thead>
          <tr className="text-left">
            <th className="eyebrow font-normal pb-2">App</th>
            <th className="eyebrow font-normal pb-2">Type</th>
            <th className="eyebrow font-normal pb-2 text-right">Memory</th>
            <th className="eyebrow font-normal pb-2 text-right">CPU</th>
            <th className="pb-2" />
          </tr>
        </thead>
        <tbody>
          {apps.map((a) => (
            <tr key={a.pid} className="border-t hairline">
              <td className="py-2.5 font-medium">{a.name}</td>
              <td className="py-2.5 text-ink-2">{a.category}</td>
              <td className="py-2.5 num text-right">{bytes(a.memory_bytes)}</td>
              <td className="py-2.5 num text-right">{a.cpu_usage.toFixed(1)}%</td>
              <td className="py-2.5 text-right">
                <ConfirmButton confirmLabel="Close it" disabled={busy === String(a.pid)} onConfirm={async () => { await run(String(a.pid), () => api.closeApp(a.pid, a.name), `Closed ${a.name}`); refresh(); }}>
                  Close
                </ConfirmButton>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

function Profiles({ onToast }: { onToast: (t: string, k?: 'ok' | 'error') => void }) {
  const [profiles, refresh] = usePoll(api.profiles, 60_000);
  const [name, setName] = useState('');
  const [exe, setExe] = useState('');
  const add = async () => {
    try {
      const p: GameProfile = { id: '', name, executable: exe, priority: 'High', auto_detect: true };
      await api.addProfile(p);
      setName('');
      setExe('');
      onToast(`${name} added`);
      refresh();
    } catch (e) {
      onToast((e as Error).message, 'error');
    }
  };
  return (
    <div>
      <p className="text-[13px] text-ink-2 mb-3">Games in Steam, Epic, Xbox, GOG, Riot, EA and Ubisoft folders are found automatically. Add anything else here.</p>
      <form className="flex gap-2 mb-4" onSubmit={(e) => { e.preventDefault(); add(); }}>
        <input className="field" placeholder="Game name" value={name} onChange={(e) => setName(e.target.value)} aria-label="Game name" />
        <input className="field num" placeholder="game.exe" value={exe} onChange={(e) => setExe(e.target.value)} aria-label="Executable file name" />
        <button className="btn-primary" disabled={!name.trim() || !exe.trim()}>
          <Plus className="size-4" /> Add
        </button>
      </form>
      <ul className="grid grid-cols-2 gap-x-6 max-h-72 overflow-y-auto">
        {(profiles ?? []).map((p) => (
          <li key={p.id} className="flex items-center justify-between py-2 border-t hairline text-[13px]">
            <span className="truncate">{p.name}</span>
            <span className="flex items-center gap-2">
              <span className="num text-2xs text-ink-3">{p.executable}</span>
              {!p.id.startsWith('builtin-') && (
                <button className="text-ink-3 hover:text-bad" aria-label={`Remove ${p.name}`} onClick={async () => { await api.removeProfile(p.id); refresh(); }}>
                  <Trash2 className="size-3.5" />
                </button>
              )}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
