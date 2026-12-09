/** Weekly care: a scheduled launch asks Smart Care to start a scan by itself. Nothing is cleaned without a click. */
let pending = false;
let pendingFull = false;
const EVENT = 'nexora:care';

export function requestCare(full = false) {
  pending = true;
  pendingFull = full;
  window.dispatchEvent(new Event(EVENT));
}

/** Calls `start` once when weekly care is waiting, now or later. */
export function onCare(start: (full: boolean) => void): () => void {
  const fire = () => {
    if (!pending) return;
    pending = false;
    start(pendingFull);
  };
  fire();
  window.addEventListener(EVENT, fire);
  return () => window.removeEventListener(EVENT, fire);
}
