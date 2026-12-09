import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { isAppHidden } from './visibility';
import { api } from '../services/api';
import type { AppSettings, Section } from '../types';

type ToastKind = 'ok' | 'error' | 'info';
interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
}

interface AppState {
  section: Section;
  go: (s: Section) => void;
  settings: AppSettings | null;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  lite: boolean;
  isLowEnd: boolean;
  setLowEnd: (v: boolean) => void;
  toast: (text: string, kind?: ToastKind) => void;
  toasts: Toast[];
  dismiss: (id: number) => void;
}

const Ctx = createContext<AppState | null>(null);

export function applyTheme(theme: AppSettings['theme'], lite: boolean) {
  // Lite keeps light or dark as chosen and drops the glass (see data-lite).
  const t = lite && theme === 'aurora' ? 'midnight' : theme;
  for (const name of ['aurora', 'midnight', 'daylight']) document.documentElement.classList.toggle(name, t === name);
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [section, setSection] = useState<Section>('care');
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [isLowEnd, setLowEnd] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextId = useRef(1);

  useEffect(() => {
    api.settings().then(setSettings).catch(() => undefined);
  }, []);

  // Pause every animation while the window isn't in front, so NEXORA uses no GPU in the background.
  useEffect(() => {
    const set = () => {
      document.documentElement.dataset.idle = String(!document.hasFocus() || document.visibilityState !== 'visible');
    };
    set();
    window.addEventListener('focus', set);
    window.addEventListener('blur', set);
    document.addEventListener('visibilitychange', set);
    return () => {
      window.removeEventListener('focus', set);
      window.removeEventListener('blur', set);
      document.removeEventListener('visibilitychange', set);
    };
  }, []);

  // Lite mode: explicit setting wins, otherwise follow the hardware tier.
  const lite = settings?.lite_mode ?? isLowEnd;
  useEffect(() => {
    applyTheme(settings?.theme ?? 'aurora', Boolean(lite));
    document.documentElement.dataset.lite = String(Boolean(lite || settings?.reduce_motion));
  }, [settings?.theme, lite, settings?.reduce_motion]);

  const dismiss = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);
  const toast = useCallback(
    (text: string, kind: ToastKind = 'ok') => {
      const id = nextId.current++;
      setToasts((t) => [...t.slice(-3), { id, kind, text }]);
      window.setTimeout(() => dismiss(id), kind === 'error' ? 7000 : 4000);
    },
    [dismiss],
  );

  const updateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      if (!settings) return;
      const optimistic = { ...settings, ...patch };
      setSettings(optimistic);
      try {
        setSettings(await api.saveSettings(optimistic));
      } catch (e) {
        setSettings(settings);
        toast((e as Error).message, 'error');
      }
    },
    [settings, toast],
  );

  const value = useMemo<AppState>(
    () => ({ section, go: setSection, settings, updateSettings, lite: Boolean(lite), isLowEnd, setLowEnd, toast, toasts, dismiss }),
    [section, settings, updateSettings, lite, isLowEnd, toast, toasts, dismiss],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useApp(): AppState {
  const v = useContext(Ctx);
  if (!v) throw new Error('useApp outside AppProvider');
  return v;
}

/** Polls `fn` every `ms` while the window is visible. */
export function usePoll<T>(fn: () => Promise<T>, ms: number, deps: unknown[] = []): [T | null, () => void] {
  const [data, setData] = useState<T | null>(null);
  const fnRef = useRef(fn);
  fnRef.current = fn;
  const run = useCallback(() => {
    fnRef.current().then(setData).catch(() => undefined);
  }, []);
  useEffect(() => {
    run();
    let last = Date.now();
    const id = window.setInterval(() => {
      if (isAppHidden()) return;
      // In the background (or behind a game), refresh at most every 15 s.
      if (!document.hasFocus() && Date.now() - last < Math.max(ms, 15_000)) return;
      last = Date.now();
      run();
    }, ms);
    return () => window.clearInterval(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ms, run, ...deps]);
  return [data, run];
}

/** Runs an async action with busy state and error toasts. */
export function useAction() {
  const { toast } = useApp();
  const [busy, setBusy] = useState<string | null>(null);
  const run = useCallback(
    async <T,>(key: string, fn: () => Promise<T>, ok?: string | ((v: T) => string)): Promise<T | undefined> => {
      setBusy(key);
      try {
        const v = await fn();
        if (ok) toast(typeof ok === 'function' ? ok(v) : ok);
        return v;
      } catch (e) {
        toast((e as Error).message || 'Something went wrong', 'error');
        return undefined;
      } finally {
        setBusy(null);
      }
    },
    [toast],
  );
  return { busy, run };
}
