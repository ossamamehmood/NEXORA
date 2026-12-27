import { describe, expect, it } from 'vitest';
import { COMMANDS, PHRASES, interpret } from './voice';

describe('voice commands', () => {
  it('matches spoken phrases exactly', () => {
    expect(interpret('open file explorer')?.id).toBe('explorer');
    expect(interpret('Lock the PC')?.id).toBe('lock');
    expect(interpret('volume down')?.id).toBe('voldown');
  });
  it('understands looser typed sentences', () => {
    expect(interpret('hey, could you please open the downloads folder?')?.id).toBe('downloads');
    expect(interpret('please show my devices now')?.id).toBe('page:devices');
    expect(interpret('open sound settings please')?.id).toBe('sound');
  });
  it('prefers the longest phrase', () => {
    expect(interpret('open display settings')?.id).toBe('display');
    expect(interpret('open battery settings')?.id).toBe('batterysettings');
  });
  it('never guesses and never offers shutdown or restart', () => {
    expect(interpret('banana')).toBeNull();
    expect(interpret('')).toBeNull();
    expect(interpret('shut down the computer')).toBeNull();
    expect(interpret('restart the pc')).toBeNull();
    expect(interpret('format c drive')).toBeNull();
  });
  it('has no duplicate phrases, and every phrase is plain words the recognizer accepts', () => {
    expect(new Set(PHRASES).size).toBe(PHRASES.length);
    for (const p of PHRASES) expect(p).toMatch(/^[a-z' ]{2,48}$/);
    expect(COMMANDS.length).toBeGreaterThan(40);
  });
});
