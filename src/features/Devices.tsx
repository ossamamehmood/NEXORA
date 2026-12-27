import { useState } from 'react';
import { Battery, Bluetooth, Camera, ClipboardCopy, Gamepad2, HardDrive, Headphones, Keyboard, Mouse, RefreshCcw, Smartphone, Usb, Zap, type LucideIcon } from 'lucide-react';
import { api } from '../services/api';
import { useAction, useApp, usePoll } from '../lib/app-state';
import { cx } from '../lib/format';
import { Chip, Meter, PageHeader, SectionTitle, Spinner, Toggle } from '../components/ui';
import { AdminNotice } from '../components/AdminNotice';
import type { DeviceBattery, ToggleDevice } from '../types';

const KIND: Record<ToggleDevice['kind'], { label: string; icon: LucideIcon }> = {
  bluetooth: { label: 'Bluetooth device', icon: Bluetooth },
  camera: { label: 'Camera', icon: Camera },
  usb_drive: { label: 'USB drive', icon: Usb },
  phone: { label: 'Phone or tablet', icon: Smartphone },
};

function gb(bytes: number): string {
  return `${(bytes / 1e9).toFixed(bytes >= 1e11 ? 0 : 1)} GB`;
}

const PICTURE: Record<DeviceBattery['icon'], LucideIcon> = { headset: Headphones, mouse: Mouse, keyboard: Keyboard, controller: Gamepad2, other: Battery };

function BatteryCard({ b }: { b: DeviceBattery }) {
  const tone = b.percent <= 15 ? 'bad' : b.percent <= 30 ? 'warn' : 'mint';
  const Icon = PICTURE[b.icon] ?? Battery;
  return (
    <div className="panel !rounded-2xl p-4 flex items-center gap-3.5">
      <div className={cx('size-11 rounded-2xl grid place-items-center shrink-0', tone === 'bad' ? 'bg-bad/15 text-bad' : tone === 'warn' ? 'bg-warn/15 text-warn' : 'bg-ok/15 text-ok')}>
        <Icon className="size-5" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-2">
          <div className="font-medium truncate">{b.name}</div>
          <div className="num font-display text-lg font-semibold">
            {b.wired ? 'Wired' : <>{b.charging && <Zap className="inline size-3.5 mr-0.5 text-info" />}{b.approx ? '~' : ''}{b.percent}%</>}
          </div>
        </div>
        {!b.wired && <Meter value={b.percent} tone={tone} className="mt-2" />}
        <div className="text-xs text-ink-3 mt-1.5">
          {b.kind === 'controller' ? (b.wired ? 'Plugged in, nothing to charge.' : 'Controllers report four steps, so this is a range.') : b.percent <= 15 ? 'Low. Charge it soon.' : b.kind === 'hid' ? 'Read from the device itself.' : 'Level reported by Windows.'}
        </div>
      </div>
    </div>
  );
}

/** Battery levels for wireless gear, plus safe on/off and eject for devices. */
export function DevicesView() {
  const { settings, updateSettings, toast, section } = useApp();
  // Only look while this page is open: the check starts one PowerShell for about a second.
  const [snap, reload] = usePoll(() => (section === 'devices' ? api.devices() : Promise.reject(new Error('hidden'))), 30_000, [section === 'devices']);
  const { busy, run } = useAction();
  const [pending, setPending] = useState<Record<string, boolean>>({});

  const toggle = async (d: ToggleDevice, on: boolean) => {
    setPending((p) => ({ ...p, [d.id]: on }));
    const ok = await run(d.id, async () => {
      await api.deviceSetEnabled(d.id, on);
      return true;
    });
    if (ok) toast(`${d.name} is ${on ? 'on' : 'off'}.`);
    setPending((p) => {
      const { [d.id]: _gone, ...rest } = p;
      return rest;
    });
    reload();
  };

  const copyReport = async () => {
    try {
      await navigator.clipboard.writeText(await api.devicesHidReport());
      toast('Device list copied. Paste it into a message.');
    } catch {
      toast('Could not copy the list.');
    }
  };

  const eject = async (letter: string) => {
    const ok = await run(letter, async () => {
      await api.deviceEject(letter);
      return true;
    });
    if (ok) toast(`${letter} can be removed in a moment. Wait for Windows to say it's safe.`);
    window.setTimeout(reload, 1800);
  };

  return (
    <div className="animate-fade-up space-y-6">
      <PageHeader
        eyebrow="Devices"
        title="Your wireless gear"
        module="devices"
        description="See how much battery your headphones, controllers and other Bluetooth devices have left, switch devices off when you don't need them, and eject USB drives safely."
      >
        <button className="btn-ghost btn-sm" onClick={reload} aria-label="Refresh devices">
          <RefreshCcw className="size-3.5" /> Refresh
        </button>
      </PageHeader>

      {!snap ? (
        <div className="panel p-10 grid place-items-center"><Spinner /></div>
      ) : (
        <>
          <section>
            <SectionTitle action={<Chip tone="muted">{snap.batteries.length} found</Chip>}>Battery levels</SectionTitle>
            {snap.batteries.length === 0 ? (
              <div className="panel !rounded-2xl p-6 text-[13px] text-ink-2">
                No wireless device is reporting a battery level right now. Connect your headphones, mouse or controller and press Refresh. NEXORA reads Bluetooth devices, Xbox-style controllers and Logitech mice, keyboards and headsets (including ones on a USB receiver). Other brands that use their own private protocol can't be read yet.
              </div>
            ) : (
              <div className="grid grid-cols-2 gap-3">
                {snap.batteries.map((b) => <BatteryCard key={b.id} b={b} />)}
              </div>
            )}
            <div className="panel !rounded-2xl px-4 py-3 mt-3 flex items-center gap-3">
              <div className="flex-1">
                <div className="text-[13px] font-medium">Battery strip on the taskbar</div>
                <div className="text-xs text-ink-3">Each device's picture and its charge, like 93%, drawn right on the taskbar next to your clock with no box around it. It shows the moment NEXORA starts, uses almost no memory or CPU, and hides in games and full-screen apps. Windows has no official place for this, so it sits on the empty part of the taskbar.</div>
              </div>
              <Toggle checked={settings?.device_strip ?? true} onChange={(v) => updateSettings({ device_strip: v })} label="Battery strip on the taskbar" />
            </div>
            <div className="panel !rounded-2xl px-4 py-3 mt-3 flex items-center gap-3">
              <div className="flex-1">
                <div className="text-[13px] font-medium">Extra battery icons in the tray</div>
                <div className="text-xs text-ink-3">One small icon per device with its picture on top and its charge as a big number underneath, in the Windows tray. On Windows 11 new icons start in the ^ menu: drag them out to keep them visible. Windows doesn't allow apps to put anything in the Start menu itself.</div>
              </div>
              <Toggle checked={settings?.device_tray ?? true} onChange={(v) => updateSettings({ device_tray: v })} label="Battery icons in the tray" />
            </div>
            <div className="panel !rounded-2xl px-4 py-3 mt-3 flex items-center gap-3">
              <div className="flex-1">
                <div className="text-[13px] font-medium">Low battery alert</div>
                <div className="text-xs text-ink-3">A notification at 15% or less, once a day per device. Checks every 10 minutes while NEXORA runs in the tray, never during a game.</div>
              </div>
              <Toggle checked={settings?.device_alerts ?? true} onChange={(v) => updateSettings({ device_alerts: v })} label="Low battery alert" />
            </div>
          </section>

          <section>
            <div className="panel !rounded-2xl px-4 py-3 flex items-center gap-3">
              <div className="flex-1">
                <div className="text-[13px] font-medium">Device not showing a battery?</div>
                <div className="text-xs text-ink-3">Copy the list of devices Windows can see and send it to the NEXORA developer. It has only vendor, product and model names, no serial numbers or files.</div>
              </div>
              <button className="btn-ghost btn-sm" onClick={copyReport}><ClipboardCopy className="size-3.5" /> Copy device list</button>
            </div>
          </section>

          <section>
            <SectionTitle>Switch devices on or off</SectionTitle>
            {!snap.can_toggle && <div className="mb-3"><AdminNotice>Windows only lets administrators switch devices. Restart NEXORA as administrator to use the switches.</AdminNotice></div>}
            {snap.devices.length === 0 ? (
              <div className="panel !rounded-2xl p-6 text-[13px] text-ink-2">Nothing here can be switched safely right now.</div>
            ) : (
              <div className="panel !rounded-2xl divide-y divide-fg/10">
                {snap.devices.map((d) => {
                  const K = KIND[d.kind];
                  const on = pending[d.id] ?? d.enabled;
                  return (
                    <div key={d.id} className="flex items-center gap-3 px-4 py-3">
                      <K.icon className="size-4 text-ink-3 shrink-0" />
                      <div className="min-w-0 flex-1">
                        <div className="text-[13.5px] font-medium truncate">{d.name}</div>
                        <div className="text-xs text-ink-3">{K.label}{!d.enabled && ' · switched off'}</div>
                      </div>
                      {busy === d.id && <Spinner className="size-4" />}
                      <Toggle checked={on} disabled={!snap.can_toggle || busy === d.id} onChange={(v) => toggle(d, v)} label={`${d.name} on or off`} />
                    </div>
                  );
                })}
              </div>
            )}
            <p className="text-xs text-ink-3 mt-2">Keyboards, mice, touchpads, pens, the Bluetooth radio, screens, network cards and system devices never appear here, so you can't lock yourself out. Every switch can be flipped back.</p>
          </section>

          {snap.drives.length > 0 && (
            <section>
              <SectionTitle>USB drives</SectionTitle>
              <div className="panel !rounded-2xl divide-y divide-fg/10">
                {snap.drives.map((d) => (
                  <div key={d.letter} className="flex items-center gap-3 px-4 py-3">
                    <HardDrive className="size-4 text-ink-3 shrink-0" />
                    <div className="min-w-0 flex-1">
                      <div className="text-[13.5px] font-medium truncate">{d.label || 'USB drive'} ({d.letter})</div>
                      <div className="text-xs text-ink-3">{gb(d.free_bytes)} free of {gb(d.size_bytes)}</div>
                    </div>
                    {busy === d.letter && <Spinner className="size-4" />}
                    <button className="btn-ghost btn-sm" disabled={busy === d.letter} onClick={() => eject(d.letter)}>Eject safely</button>
                  </div>
                ))}
              </div>
            </section>
          )}
        </>
      )}
    </div>
  );
}
