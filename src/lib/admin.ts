import { useSyncExternalStore } from 'react';
import { api } from '../services/api';
import type { Section } from '../types';

/** Whether NEXORA has administrator rights. Read once; it can't change while running. */
let elevated: boolean | null = null;
const listeners = new Set<() => void>();

function load() {
  if (elevated !== null) return;
  elevated = false;
  api
    .isElevated()
    .then((v) => {
      elevated = v;
      listeners.forEach((l) => l());
    })
    .catch(() => undefined);
}

export function useElevated(): boolean {
  load();
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => Boolean(elevated),
  );
}

/** Restarts NEXORA with administrator rights and reopens `page`. Windows asks first. */
export function restartAsAdmin(page: Section) {
  return api.restartAsAdmin(page);
}
