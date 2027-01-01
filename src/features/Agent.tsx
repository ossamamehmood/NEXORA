import { useEffect, useState, type ReactNode } from 'react';
import { Mic, Send, Sparkles } from 'lucide-react';
import { api } from '../services/api';
import { useApp } from '../lib/app-state';
import { cx } from '../lib/format';
import { PageHeader, SectionTitle, Toggle } from '../components/ui';
import { Buddy, type BuddyKind, type BuddyState } from './Buddy';
import { COMMANDS, type VoiceCommand } from '../lib/voice';
import { runAgent } from '../lib/agentrun';
import { petSend } from '../services/petbus';
import type { Section } from '../types';
import { HATS, SKINS, TEES, VISORS, lookOf, speak } from '../lib/look';
import type { AppSettings } from '../types';

const MOODS: Array<[BuddyState, string]> = [
  ['idle', 'Chill'],
  ['wave', 'Wave'],
  ['music', 'Music'],
  ['cheer', 'Cheer'],
  ['sit', 'Sit'],
  ['sleep', 'Nap'],
];

function Row({ title, body, children }: { title: string; body: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-4 px-4 py-3">
      <div className="min-w-0 flex-1">
        <div className="text-[13.5px] font-medium">{title}</div>
        <div className="text-xs text-ink-3 mt-0.5 leading-relaxed">{body}</div>
      </div>
      {children}
    </div>
  );
}

function Swatches({ label, value, options, onPick }: { label: string; value: string; options: Array<[string, string, string]>; onPick: (id: string) => void }) {
  return (
    <div className="flex items-center gap-3 px-4 py-2.5">
      <div className="w-16 text-xs text-ink-3">{label}</div>
      <div className="flex flex-wrap gap-2">
        {options.map(([id, name, css]) => (
          <button
            key={id}
            title={name}
            aria-label={`${label}: ${name}`}
            aria-pressed={value === id}
            onClick={() => onPick(id)}
            className={cx('size-7 rounded-full border-2 transition-transform hover:scale-110', value === id ? 'border-ink scale-110' : 'border-fg/20')}
            style={{ background: css }}
          />
        ))}
      </div>
    </div>
  );
}

/** A cosy room for the buddy. Pure SVG and CSS, and it only animates while this page is open. */
function Home({ kind, state, look, scale, onTap }: { kind: BuddyKind; state: BuddyState; look: ReturnType<typeof lookOf>; scale: number; onTap: () => void }) {
  return (
    <div className="agent-home relative overflow-hidden rounded-3xl border border-fg/10" style={{ height: 372 }}>
      <svg className="absolute inset-0 size-full" viewBox="0 0 520 372" preserveAspectRatio="xMidYMid slice" aria-hidden>
        <defs>
          <linearGradient id="ah-wall" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#2a1f5c" />
            <stop offset="1" stopColor="#3a2a78" />
          </linearGradient>
          <linearGradient id="ah-floor" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#4a3590" />
            <stop offset="1" stopColor="#241a54" />
          </linearGradient>
          <radialGradient id="ah-lamp" cx="0.5" cy="0.5" r="0.5">
            <stop offset="0" stopColor="#ffd9a0" stopOpacity="0.55" />
            <stop offset="1" stopColor="#ffd9a0" stopOpacity="0" />
          </radialGradient>
          <linearGradient id="ah-pod" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#ff8fd8" />
            <stop offset="1" stopColor="#8b3fd8" />
          </linearGradient>
        </defs>
        <rect width="520" height="372" fill="url(#ah-wall)" />
        <rect y="262" width="520" height="110" fill="url(#ah-floor)" />
        <path d="M0 262 H520" stroke="#ffffff" strokeOpacity="0.12" />
        {/* window with a night sky */}
        <rect x="52" y="44" width="150" height="120" rx="14" fill="#0e0a2a" stroke="#6c5bd0" strokeWidth="4" />
        <path d="M127 44 V164 M52 104 H202" stroke="#6c5bd0" strokeWidth="3" />
        <g fill="#ffffff">
          <circle className="ah-twinkle" cx="80" cy="70" r="1.6" />
          <circle className="ah-twinkle t2" cx="160" cy="86" r="1.3" />
          <circle className="ah-twinkle t3" cx="100" cy="136" r="1.5" />
          <circle className="ah-twinkle" cx="176" cy="140" r="1.2" />
        </g>
        <circle cx="168" cy="66" r="11" fill="#ffe9b0" />
        <circle cx="173" cy="62" r="10" fill="#0e0a2a" />
        {/* shelf with a little ship and a plant */}
        <rect x="262" y="120" width="190" height="8" rx="4" fill="#6c5bd0" />
        <g transform="translate(290 92)">
          <ellipse cx="22" cy="24" rx="24" ry="7" fill="#c9c2e6" />
          <path d="M6 22 Q22 -2 38 22 Z" fill="#45e3f2" fillOpacity="0.55" />
        </g>
        <g transform="translate(392 86)">
          <rect x="6" y="22" width="26" height="12" rx="3" fill="#b0547a" />
          <path d="M19 24 C8 14 6 6 10 0 C16 6 18 12 19 24 Z M19 24 C30 14 32 6 28 0 C22 6 20 12 19 24 Z" fill="#34d8a0" />
        </g>
        {/* lamp glow and pod */}
        <circle cx="468" cy="226" r="90" fill="url(#ah-lamp)" />
        <rect x="462" y="188" width="6" height="74" fill="#c9c2e6" />
        <ellipse cx="465" cy="186" rx="18" ry="10" fill="#ffd9a0" />
        <ellipse cx="260" cy="320" rx="150" ry="26" fill="#000000" fillOpacity="0.22" />
        <ellipse cx="260" cy="298" rx="130" ry="30" fill="url(#ah-pod)" />
        <ellipse cx="260" cy="292" rx="104" ry="20" fill="#ffffff" fillOpacity="0.14" />
        <rect x="40" y="304" width="90" height="10" rx="5" fill="#ff5fc6" fillOpacity="0.5" />
      </svg>
      <div className="absolute left-1/2 -translate-x-1/2 cursor-pointer" style={{ bottom: 66 }} onClick={onTap}>
        <Buddy kind={kind} look={look} state={state} paused={false} scale={scale} onClick={() => undefined} />
      </div>
    </div>
  );
}

const BUDDY_MOVES = ['follow', 'dance', 'nap', 'wave', 'ship', 'home'];

/** Talk to the agent: say or type what you want from the fixed list of Windows things it can do. */
function Talk({ voiceOn, kind }: { voiceOn: boolean; kind: BuddyKind }) {
  const { go } = useApp();
  const [text, setText] = useState('');
  const [status, setStatus] = useState('');
  const [listening, setListening] = useState(false);
  const [all, setAll] = useState(false);

  const run = async (cmd: VoiceCommand) => {
    setStatus(cmd.reply);
    if (voiceOn) speak(cmd.reply, kind === 'mira');
    if (cmd.id === 'help') return setAll(true);
    if (cmd.id === 'app') return setStatus("You're already in NEXORA.");
    if (cmd.id.startsWith('page:')) return go(cmd.id.slice(5) as Section);
    if (BUDDY_MOVES.includes(cmd.id)) return void petSend({ t: 'cmd', id: cmd.id });
    if (cmd.id === 'ram') {
      const n = await api.freeMemoryNow().catch(() => null);
      return setStatus(n === null ? 'Could not free memory right now.' : n > 5_000_000 ? `Freed ${(n / 1_048_576).toFixed(0)} MB.` : 'Memory is already tidy.');
    }
    await api.agentOpen(cmd.id).catch(() => setStatus('Windows could not do that.'));
  };

  const handle = async (said: string) => {
    setStatus('Working on it...');
    const r = await runAgent(said).catch(() => null);
    if (!r) return setStatus('Something went wrong. Try again.');
    if (r.kind === 'buddy') return run(r.cmd);
    setStatus(r.reply);
    if (voiceOn && r.ok) speak(r.reply, kind === 'mira');
  };

  const submit = () => {
    const said = text.trim();
    if (!said) return;
    setText('');
    void handle(said);
  };

  const listen = async () => {
    if (listening) return;
    setListening(true);
    setStatus('Listening... say it now.');
    try {
      const heard = await api.agentListen();
      if (heard) {
        setStatus(`"${heard}"`);
        await handle(heard);
      } else setStatus("Sorry, I didn't catch that. Try again, a little closer to the mic.");
    } catch (e) {
      setStatus(String(e).replace(/^Error: /, ''));
    } finally {
      setListening(false);
    }
  };

  return (
    <section>
      <SectionTitle>Talk to your agent</SectionTitle>
      <div className="panel !rounded-2xl p-4 space-y-3">
        <p className="text-xs text-ink-3 leading-relaxed">
          Press Talk and say something like "open Chrome", "open Bluetooth settings", "open a new Notepad and write hello", "search for cats on YouTube" or "volume down", or just type it. It works offline with no account or key. It never shuts down, restarts, signs out or deletes anything, and the microphone is only open for a few seconds after you press the button. Speech is recognised by Windows itself.
        </p>
        <div className="flex items-center gap-2">
          <button className={cx('btn-primary btn-sm shrink-0', listening && 'opacity-70')} onClick={() => void listen()} disabled={listening} aria-label="Listen for a command">
            <Mic className="size-3.5" /> {listening ? 'Listening...' : 'Talk'}
          </button>
          <input className="field flex-1" placeholder="Or type: open firefox, open notepad and write..., bluetooth settings" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && submit()} aria-label="Type a command" />
          <button className="btn-ghost btn-sm shrink-0" onClick={submit} disabled={!text.trim()} aria-label="Run the command"><Send className="size-3.5" /></button>
        </div>
        <div className="flex items-center justify-between gap-3 min-h-5">
          <span className="text-[13px] text-ink-2" role="status">{status}</span>
          <button className="text-xs text-ink-3 hover:text-ink underline underline-offset-2 shrink-0" onClick={() => setAll((v) => !v)}>{all ? 'Hide the list' : 'What can I say?'}</button>
        </div>
        {all && (
          <div className="flex flex-wrap gap-1.5 pt-1">
            {COMMANDS.map((c) => (
              <button key={c.id} className="btn-ghost btn-sm" title={`Say: ${c.phrases[0]}`} onClick={() => void run(c)}>{c.label}</button>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

/** Super Agent: the desktop buddy's home, controls and looks. */
export function AgentView() {
  const { settings, updateSettings, section } = useApp();
  const [mood, setMood] = useState<BuddyState>('idle');
  const s = settings as AppSettings | null;

  // Poses are one-shots: after a few seconds he settles back.
  useEffect(() => {
    if (mood === 'idle' || mood === 'sleep') return;
    const t = window.setTimeout(() => setMood('idle'), 3800);
    return () => window.clearTimeout(t);
  }, [mood]);

  if (!s) return null;
  const kind: BuddyKind = s.pet_kind === 'mira' ? 'mira' : 'nex';
  const look = lookOf(s);
  const apply = (patch: Partial<AppSettings>) => {
    updateSettings(patch);
    window.setTimeout(() => api.petRefresh(), 450);
  };
  const tap = () => {
    setMood('wave');
    if (s.pet_voice) speak(kind === 'mira' ? "Hi, I'm Mira!" : "Hi, I'm Nex!", kind === 'mira');
  };

  return (
    <div className="animate-fade-up space-y-6">
      <PageHeader
        eyebrow="Super Agent"
        title="Your desktop agent"
        module="agent"
        description="Pick who lives on your desktop, how they look and what they can do. They only exist while the widget does, they stop the moment Game Mode starts, and they use almost nothing."
      />

      <div className="grid grid-cols-[1.15fr_1fr] gap-5 items-start">
        <section className="space-y-3">
          {section === 'agent' ? (
            <Home kind={kind} state={mood} look={look} scale={2.3} onTap={tap} />
          ) : (
            <div className="rounded-3xl" style={{ height: 372 }} />
          )}
          <div className="flex flex-wrap items-center gap-2">
            {MOODS.map(([m, label]) => (
              <button key={m} className={cx('btn-ghost btn-sm', mood === m && '!bg-fg/15')} onClick={() => setMood(m)}>{label}</button>
            ))}
            <span className="text-xs text-ink-3 ml-1">Just for fun, in here. On the desktop they act on their own.</span>
          </div>
        </section>

        <section className="space-y-5">
          <div>
            <SectionTitle>Who</SectionTitle>
            <div className="panel !rounded-2xl p-2 flex gap-2">
              {(['nex', 'mira'] as const).map((k) => (
                <button key={k} onClick={() => apply({ pet_kind: k })} className={cx('flex-1 rounded-xl py-2 text-[13px] font-medium transition-colors', kind === k ? 'bg-fg/15 text-ink' : 'text-ink-2 hover:bg-fg/[0.06]')}>
                  {k === 'nex' ? 'Nex' : 'Mira'}
                </button>
              ))}
            </div>
          </div>

          <div>
            <SectionTitle>Look</SectionTitle>
            <div className="panel !rounded-2xl divide-y divide-fg/10">
              <Swatches label={kind === 'mira' ? 'Hair' : 'Beanie'} value={look.hat} options={Object.entries(HATS).map(([id, h]) => [id, h.label, kind === 'mira' ? `linear-gradient(${h.hair[0]}, ${h.hair[1]})` : `linear-gradient(${h.rim}, ${h.top})`])} onPick={(v) => apply({ pet_hat: v })} />
              <Swatches label="Tee" value={look.tee} options={Object.entries(TEES).map(([id, t]) => [id, t.label, `linear-gradient(135deg, ${t.c[0]}, ${t.c[1]}, ${t.c[2]})`])} onPick={(v) => apply({ pet_tee: v })} />
              <Swatches label="Visor" value={look.visor} options={Object.entries(VISORS).map(([id, t]) => [id, t.label, `linear-gradient(135deg, ${t.c[0]}, ${t.c[1]}, ${t.c[2]}, ${t.c[3]})`])} onPick={(v) => apply({ pet_visor: v })} />
              <Swatches label="Skin" value={look.skin} options={Object.entries(SKINS).map(([id, t]) => [id, t.label, `linear-gradient(135deg, ${t.c[0]}, ${t.c[2]})`])} onPick={(v) => apply({ pet_skin: v })} />
            </div>
          </div>
        </section>
      </div>

      <Talk voiceOn={s.pet_voice} kind={kind} />

      <section>
        <SectionTitle>On your desktop</SectionTitle>
        <div className="panel !rounded-2xl divide-y divide-fg/10">
          <Row title="Show the agent" body="Turn this off and the agent is gone from your desktop. Turn it on and they come back next to the widget.">
            <Toggle checked={s.pet_on} onChange={(v) => apply({ pet_on: v })} label="Show the desktop agent" />
          </Row>
          <Row title="Show the desktop widget" body="The small panel with live CPU, memory and disk, Free RAM, quick scan and Game Mode. It appears when you close NEXORA to the tray and goes away by itself when Game Mode starts.">
            <div className="flex items-center gap-3">
              <button className="btn-ghost btn-sm" onClick={() => api.widgetShow()}>Show now</button>
              <Toggle checked={s.widget_on_close} onChange={(v) => updateSettings({ widget_on_close: v })} label="Show the desktop widget when NEXORA is closed" />
            </div>
          </Row>
          <Row title="Let Speak fix Windows settings" body="When you press Speak, NEXORA switches on Online speech recognition and microphone access for your Windows user, and if Windows has no speech language it asks Windows to add the English speech pack (Windows shows its own approval prompt). Turn this off and NEXORA changes nothing; Speak then only works if those are already set up. You can also type commands or use the mic button in the widget's type box for Windows voice typing.">
            <Toggle checked={s.speak_auto} onChange={(v) => updateSettings({ speak_auto: v })} label="Let Speak fix Windows settings" />
          </Row>
          <Row title="Wander around" body="Walks, flies and rides a spaceship around your desktop behind your windows. Off means they stay on the widget.">
            <Toggle checked={s.pet_roam} disabled={s.pet_stay} onChange={(v) => apply({ pet_roam: v })} label="Let the agent roam the desktop" />
          </Row>
          <Row title="Stay where I put them" body="Drag them anywhere and they stay there, even after a restart. No wandering.">
            <Toggle checked={s.pet_stay} onChange={(v) => apply({ pet_stay: v })} label="Stay where I put them" />
          </Row>
          <Row title="Shortcuts on click" body="One click opens three pages of buttons: Free RAM and your folders, Calculator, Notepad, Screenshot and Windows pages, and play moves (Follow me, Dance, Ship ride, Nap). They only open that fixed list. There is a Talk button there too. Double-click still drops them.">
            <Toggle checked={s.pet_menu} onChange={(v) => apply({ pet_menu: v })} label="Show shortcuts when I click the agent" />
          </Row>
          <Row title="Talk out loud" body="Speaks what they say with one of Windows' own voices. It works offline and nothing leaves your PC. Off by default.">
            <div className="flex items-center gap-3">
              <button className="btn-ghost btn-sm" onClick={() => speak(kind === 'mira' ? 'Hello! I am Mira.' : 'Hello! I am Nex.', kind === 'mira')}><Mic className="size-3.5" /> Test</button>
              <Toggle checked={s.pet_voice} onChange={(v) => apply({ pet_voice: v })} label="Talk out loud" />
            </div>
          </Row>
          <Row title="Animations" body="Turn off all idle motion on the desktop to save every last bit of power. Everything still works.">
            <Toggle checked={s.widget_animated} onChange={(v) => apply({ widget_animated: v })} label="Animate the agent" />
          </Row>
        </div>
        <p className="text-xs text-ink-3 mt-3 flex items-start gap-2"><Sparkles className="size-3.5 mt-0.5 shrink-0" />Right-click the agent for a ship ride, drag or toss them, and poke them too much if you dare. They add almost no load: one small window, no video, nothing running while they sleep.</p>
      </section>
    </div>
  );
}
