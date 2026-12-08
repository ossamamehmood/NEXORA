import { useSyncExternalStore } from 'react';
import { api, onUpdateProgress } from '../services/api';
import type { UpdateInfo } from '../types';

/** Update state shared by the title bar badge, the dialog and Settings. */
export interface UpdateState {
  info: UpdateInfo | null;
  checking: boolean;
  /** Last check result for Settings: "up to date", an error, or empty. */
  message: string;
  open: boolean;
  phase: 'idle' | 'downloading' | 'starting' | 'error';
  done: number;
  total: number;
  error: string;
}

let state: UpdateState = { info: null, checking: false, message: '', open: false, phase: 'idle', done: 0, total: 0, error: '' };
const listeners = new Set<() => void>();
const set = (patch: Partial<UpdateState>) => {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
};

export function useUpdates(): UpdateState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => state,
  );
}

/** Asks GitHub for a newer release. `quiet` checks never show errors. */
export async function checkForUpdate(quiet = false) {
  if (state.checking || state.phase === 'downloading') return;
  set({ checking: true, message: '' });
  try {
    const info = await api.checkUpdate();
    set({ info, message: info ? '' : 'You have the latest version.' });
  } catch (e) {
    set({ message: quiet ? '' : (e as Error).message });
  } finally {
    set({ checking: false });
  }
}

export const openUpdate = () => set({ open: true, error: '', phase: state.phase === 'error' ? 'idle' : state.phase });
export const closeUpdate = () => {
  if (state.phase !== 'downloading' && state.phase !== 'starting') set({ open: false });
};

/** Downloads, verifies and starts the installer. NEXORA closes itself afterwards. */
export async function installUpdate() {
  if (!state.info || state.phase === 'downloading') return;
  set({ phase: 'downloading', done: 0, total: state.info.installer_size, error: '' });
  const off = await onUpdateProgress((p) => set({ done: p.done, total: p.total }));
  try {
    await api.installUpdate(state.info);
    set({ phase: 'starting' });
  } catch (e) {
    set({ phase: 'error', error: (e as Error).message });
  } finally {
    off();
  }
}
