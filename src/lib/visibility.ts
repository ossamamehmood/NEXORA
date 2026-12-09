import { isDesktop } from '../services/api';

/** True while NEXORA's window is hidden in the tray. Polling stops completely then. */
let hidden = false;

export function isAppHidden() {
  return hidden || (typeof document !== 'undefined' && document.visibilityState !== 'visible');
}

/** True when the user can't see NEXORA right now (tray, minimized or another app in front). */
export function userAway() {
  return isAppHidden() || (typeof document !== 'undefined' && !document.hasFocus());
}

if (isDesktop) {
  import('@tauri-apps/api/event').then(({ listen }) =>
    listen<boolean>('window-visible', (e) => {
      hidden = !e.payload;
      document.documentElement.dataset.idle = String(hidden);
    }),
  );
}
