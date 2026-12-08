import { useEffect, useState } from 'react';
import { CommandPalette, Sidebar } from './components/Shell';
import { Toasts } from './components/ui';
import { AppProvider, useApp } from './lib/app-state';
import { api } from './services/api';
import { HomeView } from './features/Home';
import { CleanerView } from './features/Cleaner';
import { GameModeView } from './features/GameMode';
import { PerformanceView } from './features/Performance';
import { AppsView } from './features/Apps';
import { StorageView } from './features/Storage';
import { MaintenanceView } from './features/Maintenance';
import { HistoryView } from './features/History';
import { SettingsView } from './features/Settings';
import { NAV } from './components/Shell';

function Main() {
  const { section, go, setLowEnd } = useApp();
  const [palette, setPalette] = useState(false);

  useEffect(() => {
    api.game().then((g) => setLowEnd(g.system_tier.is_low_end)).catch(() => undefined);
  }, [setLowEnd]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPalette((p) => !p);
      }
      if (e.altKey && /^[1-9]$/.test(e.key)) {
        const n = NAV[Number(e.key) - 1];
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

  const View = {
    home: HomeView,
    cleaner: CleanerView,
    game: GameModeView,
    performance: PerformanceView,
    apps: AppsView,
    storage: StorageView,
    maintenance: MaintenanceView,
    history: HistoryView,
    settings: SettingsView,
  }[section];

  return (
    <div className="h-full flex">
      <Sidebar onPalette={() => setPalette(true)} />
      <main className="flex-1 min-w-0 overflow-y-auto">
        <div className="max-w-[1180px] mx-auto px-8 py-8" key={section}>
          <View />
        </div>
      </main>
      <CommandPalette open={palette} onClose={() => setPalette(false)} />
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
