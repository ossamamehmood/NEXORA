import { useSyncExternalStore } from 'react';
import type { Section } from '../types';
import { api } from '../services/api';

/**
 * One long job at a time. While Smart Care (or a cleanup) is scanning or working,
 * the other pages can still be looked at, but their buttons are paused so two
 * jobs never touch the same files or settings at once.
 */
export interface Busy {
  owner: Section;
  label: string;
}

let busy: Busy | null = null;
const listeners = new Set<() => void>();

export function setBusy(b: Busy | null) {
  if (busy?.owner === b?.owner && busy?.label === b?.label) return;
  busy = b;
  // While a job runs, going to the tray keeps the window alive instead of closing it.
  api.setUiBusy(Boolean(b)).catch(() => undefined);
  listeners.forEach((l) => l());
}

export function clearBusy(owner: Section) {
  if (busy?.owner === owner) setBusy(null);
}

export function getBusy() {
  return busy;
}

export function useBusy(): Busy | null {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => busy,
  );
}
