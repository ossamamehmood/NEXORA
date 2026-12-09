import { api } from '../services/api';
import { userAway } from './visibility';

/** A Windows notification when the user isn't looking at NEXORA (the in-app toast covers the rest). */
export function notifyAway(title: string, body: string) {
  if (userAway()) api.notify(title, body).catch(() => undefined);
}
