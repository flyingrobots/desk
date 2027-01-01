export const instruments = ['Mixed', 'Glass', 'Wood', 'Piano'] as const;
export interface TypingSettings {
  readonly keys: number;
  readonly kittens: number;
  readonly instrument: typeof instruments[number];
}

export const defaultTyping: TypingSettings = { keys: 40, kittens: 20, instrument: 'Mixed' };

export interface Note {
  readonly midi: number;
  readonly voice: number;
  readonly pan: number;
  readonly gain: number;
  readonly duration: number;
}

export interface TypingPort {
  now(): number;
  play(note: Note): void;
}

const scale = [0, 3, 5, 7, 10];
const rows = ['zxcvbnm', 'asdfghjkl', 'qwertyuiop', '1234567890'];
function pitch(root: number, index: number): number {
  return root + 12 * Math.floor(index / 5) + (scale[index % 5] ?? 0);
}

function kittenVoice(id: string): number {
  switch (id.toLowerCase()) {
    case 'codex': return 0;
    case 'grok': return 2;
    case 'local': return 1;
    case 'agy': return 3;
    default: return (id.codePointAt(0) ?? 0) % 4;
  }
}

export function typingSounds(port: TypingPort) {
  let previousKey = -Infinity;
  let previousReply = -Infinity;
  let speaker = '';
  return {
    key(key: string, shift: boolean, settings: TypingSettings, root = 38) {
      if (!settings.keys) return;
      const now = port.now();
      const spacing = Math.min(1, Math.max(0, (now - previousKey) / 180));
      previousKey = now;
      const gain = settings.keys * (0.45 + 0.55 * spacing);
      const duration = 80 + spacing * 150;
      const play = (midi: number, voice: number, pan = 0, level = gain) =>
        port.play({ midi, voice, pan, gain: level, duration });
      const selected = settings.instrument === 'Piano' ? 0 : instruments.indexOf(settings.instrument);
      if (key === 'enter') {
        for (const interval of [12, 15, 19]) play(root + interval, selected, 0, settings.keys * 0.5);
        return;
      }
      if (key === 'space' || key === ' ') return play(root + 12, 4);
      if (key === 'delete' || key === 'backspace') return play(root + 24, 5);
      const lower = key.toLowerCase();
      const row = rows.findIndex(keys => keys.includes(lower));
      const keys = rows[row];
      if (!keys) return play(pitch(root + 36, (key.codePointAt(0) ?? 0) % 5), 1);
      const column = keys.indexOf(lower);
      const octave = Math.min(row, 2) + 1 + Number(shift || key !== lower);
      const voice = settings.instrument === 'Mixed' ? [2, 0, 1, 3][row] ?? 0 : selected;
      play(pitch(root + 12 * octave, column), voice, column / (keys.length - 1) * 1.3 - 0.65);
    },
    reply(id: string, delta: string, settings: TypingSettings, root = 38) {
      if (!settings.kittens || !delta.trim()) return;
      const now = port.now();
      if (id === speaker && now - previousReply < 125) return;
      speaker = id;
      previousReply = now;
      const voice = kittenVoice(id);
      const midi = pitch(root + 24, (delta.trim().codePointAt(0) ?? 0) % 7);
      port.play({ midi, voice, pan: (voice - 1.5) * 0.3, gain: settings.kittens, duration: 135 });
    },
  };
}
