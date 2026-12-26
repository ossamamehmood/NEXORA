import type { AppSettings } from '../types';

/** The buddy's colours. Presets only, so the picture stays crisp and costs nothing extra. */
export interface Look {
  hat: string;
  tee: string;
  visor: string;
  skin: string;
}

export const HATS: Record<string, { label: string; rim: string; top: string; fold: string; hair: [string, string, string] }> = {
  white: { label: 'Snow', rim: '#ffffff', top: '#d9d6ee', fold: '#bdb8dc', hair: ['#ff8fd8', '#b25cf0', '#4b2a9c'] },
  black: { label: 'Night', rim: '#5a5473', top: '#16121f', fold: '#3b3552', hair: ['#8a86b0', '#4a4570', '#1a1630'] },
  pink: { label: 'Bubblegum', rim: '#ffd6f1', top: '#ff7ac8', fold: '#e257ab', hair: ['#ffb0e6', '#ff6fc2', '#a02a8a'] },
  mint: { label: 'Mint', rim: '#d8fff0', top: '#4fe0b0', fold: '#2fb88c', hair: ['#9affd8', '#2fd6a0', '#126b5a'] },
  sky: { label: 'Sky', rim: '#e0f0ff', top: '#5aa8ff', fold: '#3f86e0', hair: ['#a8d6ff', '#5a8cff', '#2a3a9c'] },
};

export const TEES: Record<string, { label: string; c: [string, string, string] }> = {
  tiedye: { label: 'Tie-dye', c: ['#2f8cff', '#7a5cff', '#d65cff'] },
  sunset: { label: 'Sunset', c: ['#ffb347', '#ff5f8f', '#9b3cff'] },
  ocean: { label: 'Ocean', c: ['#2dd4ff', '#2f6bff', '#1a2a9c'] },
  mint: { label: 'Mint', c: ['#7dffd0', '#2dc9a0', '#2a7fd0'] },
  mono: { label: 'Mono', c: ['#7a7e96', '#3f4260', '#1c1e32'] },
};

export const VISORS: Record<string, { label: string; c: [string, string, string, string] }> = {
  aurora: { label: 'Aurora', c: ['#2dffb4', '#3aa8ff', '#c05cff', '#ff5fc6'] },
  ice: { label: 'Ice', c: ['#c9f4ff', '#6fd0ff', '#4a8cff', '#b6a4ff'] },
  fire: { label: 'Fire', c: ['#ffe45e', '#ffa43a', '#ff5a3a', '#ff3a8f'] },
  lime: { label: 'Lime', c: ['#e8ff6a', '#7aff6a', '#2de0a0', '#2dc2ff'] },
};

export const SKINS: Record<string, { label: string; c: [string, string, string] }> = {
  light: { label: 'Light', c: ['#ffe9dc', '#ffd0b8', '#eaa68a'] },
  tan: { label: 'Tan', c: ['#f6d3b0', '#e5b088', '#c4875f'] },
  brown: { label: 'Brown', c: ['#d9a47a', '#b97c52', '#8f5a37'] },
  deep: { label: 'Deep', c: ['#a8734f', '#85533a', '#5e3624'] },
};

export const DEFAULT_LOOK: Look = { hat: 'white', tee: 'tiedye', visor: 'aurora', skin: 'light' };

const pick = <T,>(table: Record<string, T>, id: string | undefined, fallback: string): string => (id && id in table ? id : fallback);

export function lookOf(s: Pick<AppSettings, 'pet_hat' | 'pet_tee' | 'pet_visor' | 'pet_skin'> | null | undefined): Look {
  return {
    hat: pick(HATS, s?.pet_hat, 'white'),
    tee: pick(TEES, s?.pet_tee, 'tiedye'),
    visor: pick(VISORS, s?.pet_visor, 'aurora'),
    skin: pick(SKINS, s?.pet_skin, 'light'),
  };
}

/** Speaks with one of Windows' own offline voices. Nothing leaves the PC. */
export function speak(text: string, mira: boolean): void {
  try {
    const synth = window.speechSynthesis;
    if (!synth) return;
    synth.cancel();
    const u = new SpeechSynthesisUtterance(text);
    const voices = synth.getVoices().filter((v) => v.localService && v.lang.toLowerCase().startsWith('en'));
    const female = voices.find((v) => /zira|aria|jenny|hazel|susan|female/i.test(v.name));
    const male = voices.find((v) => /david|guy|mark|ryan|male/i.test(v.name));
    u.voice = (mira ? female : male) ?? voices[0] ?? null;
    u.pitch = mira ? 1.25 : 1.05;
    u.rate = 1.05;
    u.volume = 0.7;
    synth.speak(u);
  } catch {
    /* no voices on this PC: stay silent */
  }
}
