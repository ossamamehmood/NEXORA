import { api } from '../services/api';
import { interpret, type VoiceCommand } from './voice';

/** What the agent did with a sentence. */
export type AgentResult =
  | { kind: 'done'; ok: boolean; reply: string }
  /** One of the buddy's own commands (dance, follow me, a NEXORA page, free RAM...). */
  | { kind: 'buddy'; ok: true; reply: string; cmd: VoiceCommand }
  | { kind: 'unknown'; ok: false; reply: string };

/**
 * Does what was said or typed. Windows things (apps, settings, folders, websites, typing into
 * Notepad, shortcuts) are done by the Rust agent; if it does not know the sentence, the buddy's
 * own list is tried (dance, Free RAM, NEXORA pages...).
 */
export async function runAgent(text: string): Promise<AgentResult> {
  const r = await api.agentDo(text);
  if (r.known) return { kind: 'done', ok: r.ok, reply: r.reply };
  const cmd = interpret(text);
  if (cmd) return { kind: 'buddy', ok: true, reply: cmd.reply, cmd };
  return { kind: 'unknown', ok: false, reply: "I don't know that one yet. Try: open Chrome, open Notepad and write hello, or open Bluetooth settings." };
}

/** Listens once (only when asked), then does what was said. */
export async function listenAndRun(): Promise<(AgentResult & { heard: string }) | null> {
  const heard = await api.agentListen();
  if (!heard) return null;
  return { ...(await runAgent(heard)), heard };
}
