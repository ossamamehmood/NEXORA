import { isDesktop } from './api';
import type { BuddyState } from '../features/Buddy';

/** Messages between the widget and the desktop pet. Both are tiny pages in their own windows. */
export type PetMsg =
  | { t: 'play'; state?: BuddyState; ms?: number; say?: string; sayMs?: number; aloud?: boolean }
  | { t: 'errand'; rid: number; x: number; y: number; w: number; h: number }
  | { t: 'pressed'; rid: number }
  | { t: 'clicked' }
  | { t: 'home' }
  | { t: 'cmd'; id: string };

const NAME = 'nexora-pet';
let chan: BroadcastChannel | null = null;
const channel = () => (chan ??= new BroadcastChannel(NAME));

export async function petSend(m: PetMsg): Promise<void> {
  if (isDesktop) {
    const { emit } = await import('@tauri-apps/api/event');
    await emit(NAME, m).catch(() => undefined);
  } else if (typeof BroadcastChannel !== 'undefined') {
    channel().postMessage(m);
  }
}

export async function petListen(fn: (m: PetMsg) => void): Promise<() => void> {
  if (isDesktop) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<PetMsg>(NAME, (e) => fn(e.payload));
  }
  if (typeof BroadcastChannel === 'undefined') return () => undefined;
  const c = new BroadcastChannel(NAME);
  c.onmessage = (e) => fn(e.data as PetMsg);
  return () => c.close();
}

/** Rust side events: the widget window moved, or settings changed (pet-refresh). */
export async function onTauri(name: string, fn: () => void): Promise<() => void> {
  if (!isDesktop) return () => undefined;
  const { listen } = await import('@tauri-apps/api/event');
  return listen(name, () => fn());
}
