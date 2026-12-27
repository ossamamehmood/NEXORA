/**
 * What you can say to (or type for) the agent. A fixed list: every command maps to one
 * of the agent's built-in ids, so a spoken or typed sentence can never run anything else.
 * Speech is matched offline by Windows against exactly these phrases.
 */
export interface VoiceCommand {
  /** Agent id: a place or action (opened by the app), `page:<id>`, or a buddy move. */
  id: string;
  /** Shown in the help list. */
  label: string;
  /** What the agent says back. */
  reply: string;
  phrases: string[];
}

const c = (id: string, label: string, reply: string, ...phrases: string[]): VoiceCommand => ({ id, label, reply, phrases });

export const COMMANDS: VoiceCommand[] = [
  // Windows places and apps
  c('explorer', 'File Explorer', 'Opening File Explorer.', 'open explorer', 'open file explorer', 'file explorer', 'explorer'),
  c('downloads', 'Downloads', 'Opening Downloads.', 'open downloads', 'downloads folder', 'show downloads'),
  c('desktop', 'Desktop folder', 'Opening your Desktop folder.', 'open desktop folder', 'desktop folder'),
  c('documents', 'Documents', 'Opening Documents.', 'open documents', 'documents folder'),
  c('pictures', 'Pictures', 'Opening Pictures.', 'open pictures', 'pictures folder', 'open photos'),
  c('videos', 'Videos', 'Opening Videos.', 'open videos', 'videos folder'),
  c('music', 'Music', 'Opening Music.', 'open music', 'music folder'),
  c('thispc', 'This PC', 'Opening This PC.', 'open this pc', 'open my computer', 'show my drives'),
  c('recyclebin', 'Recycle Bin', 'Opening the Recycle Bin.', 'open recycle bin', 'open the bin', 'recycle bin'),
  c('taskmgr', 'Task Manager', 'Opening Task Manager.', 'open task manager', 'task manager'),
  c('calc', 'Calculator', 'Opening Calculator.', 'open calculator', 'calculator'),
  c('notepad', 'Notepad', 'Opening Notepad.', 'open notepad', 'notepad'),
  c('paint', 'Paint', 'Opening Paint.', 'open paint', 'paint'),
  c('camera', 'Camera', 'Opening the camera.', 'open camera', 'open the camera'),
  c('snip', 'Screenshot', 'Ready to snip.', 'take a screenshot', 'screenshot', 'snip screen'),
  c('control', 'Control Panel', 'Opening Control Panel.', 'open control panel', 'control panel'),
  c('devmgr', 'Device Manager', 'Opening Device Manager.', 'open device manager', 'device manager'),
  // Windows settings
  c('display', 'Display settings', 'Opening display settings.', 'open display settings', 'display settings', 'screen settings'),
  c('sound', 'Sound settings', 'Opening sound settings.', 'open sound settings', 'sound settings'),
  c('wifi', 'Wi-Fi', 'Opening Wi-Fi settings.', 'open wifi', 'wifi settings', 'open internet settings'),
  c('bluetooth', 'Bluetooth', 'Opening Bluetooth settings.', 'open bluetooth', 'bluetooth settings'),
  c('apps', 'Installed apps', 'Opening installed apps.', 'open installed apps', 'installed apps', 'apps settings'),
  c('defaults', 'Default apps', 'Opening default apps.', 'open default apps', 'default apps'),
  c('personalize', 'Personalization', 'Opening personalization.', 'open personalization', 'change wallpaper', 'change theme'),
  c('about', 'About this PC', 'Opening About.', 'about this pc', 'show pc specs', 'open about'),
  c('batterysettings', 'Battery settings', 'Opening battery settings.', 'open battery settings', 'battery settings'),
  c('nightlight', 'Night light', 'Opening night light.', 'open night light', 'night light'),
  c('startup', 'Startup apps', 'Opening startup apps.', 'open startup apps', 'startup apps'),
  c('storage', 'Storage', 'Opening storage settings.', 'open storage', 'storage settings'),
  c('updates', 'Windows Update', 'Opening Windows Update.', 'open windows update', 'check for windows updates', 'windows update'),
  // Doing things
  c('lock', 'Lock the PC', 'Locking your PC.', 'lock the pc', 'lock my pc', 'lock the screen', 'lock computer'),
  c('mute', 'Mute / unmute', 'Done.', 'mute', 'unmute', 'mute the sound', 'mute volume'),
  c('volup', 'Volume up', 'Louder.', 'volume up', 'turn it up', 'louder', 'increase volume'),
  c('voldown', 'Volume down', 'Quieter.', 'volume down', 'turn it down', 'quieter', 'decrease volume'),
  c('showdesktop', 'Show the desktop', 'Here is your desktop.', 'show desktop', 'show the desktop', 'minimize everything', 'minimise everything'),
  // NEXORA
  c('ram', 'Free RAM', 'Freeing memory.', 'free ram', 'free memory', 'free up memory', 'clean memory', 'speed up my pc'),
  c('app', 'Open NEXORA', 'Opening NEXORA.', 'open nexora', 'show nexora', 'nexora'),
  c('page:care', 'Smart Care', 'Opening Smart Care.', 'scan my pc', 'run a scan', 'smart care', 'check my pc'),
  c('page:cleaner', 'Cleaner', 'Opening the Cleaner.', 'open cleaner', 'clean my pc', 'clean junk'),
  c('page:protection', 'Protection', 'Opening Protection.', 'open protection', 'check security'),
  c('page:performance', 'Performance', 'Opening Performance.', 'open performance', 'speed tweaks'),
  c('page:devices', 'Devices and battery', 'Opening Devices.', 'show my devices', 'open devices', 'device battery', 'check device battery'),
  c('page:game', 'Game Mode', 'Opening Game Mode.', 'game mode', 'open game mode'),
  c('page:apps', 'Apps', 'Opening Apps.', 'uninstall apps', 'manage apps'),
  c('page:settings', 'NEXORA settings', 'Opening NEXORA settings.', 'open settings', 'nexora settings'),
  // The agent itself
  c('follow', 'Follow me', 'Right behind you!', 'follow me', 'come with me'),
  c('dance', 'Dance', 'Watch this!', 'dance', 'do a dance', 'party time'),
  c('nap', 'Nap', 'Zzz...', 'take a nap', 'go to sleep', 'nap time'),
  c('wave', 'Wave', 'Hi hi hi!', 'say hi', 'wave', 'hello'),
  c('ship', 'Ship ride', 'Hop in!', 'ride the ship', 'take a ride', 'spaceship'),
  c('home', 'Go home', 'Heading home.', 'go home', 'come home', 'back to your spot'),
  c('help', 'What can you do', 'Say things like open explorer, lock the pc, volume down or show my devices.', 'what can you do', 'help', 'help me'),
];

/** Every phrase, for the speech recognizer. */
export const PHRASES: string[] = COMMANDS.flatMap((x) => x.phrases);

const FILLER = new Set(['please', 'can', 'could', 'you', 'would', 'hey', 'nex', 'mira', 'now', 'just', 'for', 'me', 'kindly', 'to', 'go', 'ahead', 'and']);

export function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z' -]/g, ' ')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ');
}

const stripFiller = (t: string) => t.split(' ').filter((w) => !FILLER.has(w)).join(' ');

/**
 * Finds the command for what was said or typed. A spoken phrase matches exactly. Typed
 * sentences can be looser ("hey, could you please open the downloads folder"): the longest
 * known phrase found inside wins. Nothing matches by guessing.
 */
export function interpret(text: string): VoiceCommand | null {
  const raw = normalize(text);
  if (!raw) return null;
  const forms = [raw, stripFiller(raw)].filter(Boolean);
  const table = COMMANDS.flatMap((cmd) => cmd.phrases.map((p) => ({ cmd, p: normalize(p) })));
  for (const f of forms) {
    const hit = table.find((x) => x.p === f);
    if (hit) return hit.cmd;
  }
  let best: { cmd: VoiceCommand; len: number } | null = null;
  for (const f of forms) {
    const padded = ` ${f} `;
    for (const { cmd, p } of table) {
      if (p.length >= 5 && padded.includes(` ${p} `) && (!best || p.length > best.len)) best = { cmd, len: p.length };
    }
  }
  return best?.cmd ?? null;
}
