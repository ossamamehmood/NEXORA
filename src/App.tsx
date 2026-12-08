import { useEffect, useState } from 'react';
import { CommandPalette, NAV, Sidebar } from './components/Shell';
import { TitleBar } from './components/TitleBar';
import { Toasts } from './components/ui';
import { UpdateDialog } from './components/UpdateDialog';
import { checkForUpdate } from './lib/updates';
import { AppProvider, useApp } from './lib/app-state';
import { api, onLaunchIntent } from './services/api';
import { requestCare } from './lib/care';
import { Onboarding } from './features/Onboarding';
import { SmartCareView } from './features/SmartCare';
import { CleanerView } from './features/Cleaner';
import { ProtectionView } from './features/Protection';
import { PerformanceView } from './features/Performance';
import { GameModeView } from './features/GameMode';
import { AppsView } from './features/Apps';
import { ClutterView } from './features/Clutter';
import { HealthView } from './features/Health';
import { HistoryView } from './features/History';
import { SettingsView } from './features/Settings';
import type { Section } from './types';

const VIEWS = {
  care: SmartCareView,
  cleaner: CleanerView,
  protection: ProtectionView,
  performance: PerformanceView,
  game: GameModeView,
  apps: AppsView,
  clutter: ClutterView,
  health: HealthView,
  history: HistoryView,
  settings: SettingsView,
};

function Main() {
  const { section, go, setLowEnd, settings } = useApp();
  const [palette, setPalette] = useState(false);

  useEffect(() => {
    api.game().then((g) => setLowEnd(g.system_tier.is_low_end)).catch(() => undefined);
  }, [setLowEnd]);

  // Opened by "Restart as administrator" (reopen the same page) or by weekly care.
  useEffect(() => {
    const apply = (i: { page: Section | null; care: boolean } | null) => {
      if (!i) return;
      if (i.page) go(i.page);
      if (i.care) requestCare();
    };
    api.takeLaunchIntent().then(apply).catch(() => undefined);
    let off: (() => void) | undefined;
    onLaunchIntent(apply).then((f) => (off = f));
    return () => off?.();
  }, [go]);

  // Quiet update check a few seconds after opening, then every 6 hours while open.
  const updateCheck = settings?.update_check;
  useEffect(() => {
    if (!updateCheck) return;
    const first = window.setTimeout(() => checkForUpdate(true), 4000);
    const again = window.setInterval(() => checkForUpdate(true), 6 * 3600 * 1000);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(again);
    };
  }, [updateCheck]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPalette((p) => !p);
      }
      if (e.altKey && /^[0-9]$/.test(e.key)) {
        const n = NAV[e.key === '0' ? 9 : Number(e.key) - 1];
        if (n) go(n.id);
      }
    };
    window.addEventListener('keydown', onKey);
    // Block the browser's default context menu in the desktop app.
    const noMenu = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest('input,textarea,[data-selectable]')) e.preventDefault();
    };
    window.addEventListener('contextmenu', noMenu);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('contextmenu', noMenu);
    };
  }, [go]);

  const View = VIEWS[section];
  const title = NAV.find((n) => n.id === section)?.label ?? '';
  const firstRun = settings !== null && !settings.onboarded;

  return (
    <div className="h-full flex flex-col relative">
      <div className="sky" aria-hidden />
      <TitleBar title={firstRun ? 'Welcome' : title} />
      {firstRun ? (
        <Onboarding />
      ) : (
        <div className="flex-1 min-h-0 flex relative">
          <Sidebar onPalette={() => setPalette(true)} />
          <main className="flex-1 min-w-0 overflow-y-auto">
            <div className="max-w-[1180px] mx-auto px-8 pt-4 pb-8 min-h-full flex flex-col" key={section}>
              <View />
            </div>
          </main>
        </div>
      )}
      <CommandPalette open={palette} onClose={() => setPalette(false)} />
      <UpdateDialog />
      <Toasts />
    </div>
  );
}

export function App() {
  return (
    <AppProvider>
      <Main />
    </AppProvider>
  );
}
