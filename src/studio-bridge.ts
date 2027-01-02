import type { AmbientSettings } from './node-ambient.js';
import type { StudioPanelSpec } from './ui/synth-studio-drawer.js';

export interface SynthPatchInput {
  readonly waveform: number;
  readonly detuneCents: number;
  readonly cutoffHz: number;
  readonly resonance: number;
  readonly attackMs: number;
  readonly decayMs: number;
  readonly sustain: number;
  readonly releaseMs: number;
}

export interface SynthNoteInput {
  readonly channel: number;
  readonly midi: number;
  readonly startTick: number;
  readonly durationTicks: number;
  readonly velocity: number;
}

export interface SynthDelayInput {
  readonly leftMs: number;
  readonly rightMs: number;
  readonly feedback: number;
  readonly damp: number;
  readonly mix: number;
}

export interface SynthReverbInput {
  readonly roomSize: number;
  readonly damp: number;
  readonly mix: number;
}

export interface TrackSpecInput {
  readonly loop?: boolean;
  readonly name?: string | undefined;
  readonly bpm: number;
  readonly ticksPerBeat: number;
  readonly patches: readonly SynthPatchInput[];
  readonly notes: readonly SynthNoteInput[];
  readonly delay: SynthDelayInput;
  readonly reverb: SynthReverbInput;
}

export type StudioAction =
  | { readonly type: 'synth.load'; readonly path: string; readonly loop?: boolean }
  | { readonly type: 'synth.stop' }
  | { readonly type: 'ambient.stop' }
  | { readonly type: 'ambient.start' }
  | { readonly type: 'ambient.set'; readonly params: Partial<AmbientSettings> }
  | { readonly type: 'studio.enter'; readonly title?: string | undefined; readonly activeTrackName?: string | undefined }
  | { readonly type: 'studio.exit' }
  | { readonly type: 'studio.configure'; readonly spec: Partial<StudioPanelSpec> }
  | { readonly type: 'synth.play'; readonly track: TrackSpecInput };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function num(value: unknown, fallback: number, min: number, max: number): number {
  return typeof value === 'number' && Number.isFinite(value)
    ? Math.max(min, Math.min(max, value))
    : fallback;
}

function boolOr(value: unknown): boolean | undefined {
  return typeof value === 'boolean' ? value : undefined;
}

function strOr(value: unknown, maxLen: number): string | undefined {
  return typeof value === 'string' && value.trim().length > 0 ? value.trim().slice(0, maxLen) : undefined;
}

function normalizeUnit(value: unknown, fallback: number): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) return fallback;
  return value > 1 ? Math.max(0, Math.min(1, value / 1000)) : Math.max(0, Math.min(1, value));
}

const waves = ['sine', 'triangle', 'warmsaw', 'pulse', 'fmbell', 'subreese', 'kick', 'snare', 'hat', 'rim'];

function waveform(value: unknown): number {
  if (typeof value !== 'string') return Math.round(num(value, 1, 0, 9));
  return waves.indexOf(value.toLowerCase().replace(/[ _-]/gu, ''));
}

function velocity(value: unknown): number {
  return typeof value === 'number' && Number.isInteger(value) && value > 1 && value <= 127
    ? value / 127 : normalizeUnit(value, 0.75);
}

export function validateTrackSpec(raw: unknown): TrackSpecInput | undefined {
  if (!isRecord(raw)) return undefined;
  const rawPatches = Array.isArray(raw['patches']) ? raw['patches'] : [];
  const rawNotes = Array.isArray(raw['notes']) ? raw['notes'] : [];
  if (rawPatches.length === 0 || rawNotes.length === 0) return undefined;

  if (!rawPatches.every(isRecord) || !rawNotes.every(isRecord) || rawPatches.length > 8 || rawNotes.length > 64) return undefined;
  if (raw['loop'] !== undefined && typeof raw['loop'] !== 'boolean') return undefined;
  const patches: SynthPatchInput[] = rawPatches.slice(0, 8).map((p) => {
    const rec = isRecord(p) ? p : {};
    return {
      waveform: waveform(rec['waveform']),
      detuneCents: num(rec['detuneCents'], 8, 0, 50),
      cutoffHz: num(rec['cutoffHz'], 1200, 40, 12000),
      resonance: normalizeUnit(rec['resonance'], 0.2),
      attackMs: num(rec['attackMs'], 20, 1, 4000),
      decayMs: num(rec['decayMs'], 250, 5, 4000),
      sustain: normalizeUnit(rec['sustain'], 0.7),
      releaseMs: num(rec['releaseMs'], 500, 10, 5000),
    };
  });

  if (patches.some(p => p.waveform < 0)) return undefined;
  const notes: SynthNoteInput[] = rawNotes.slice(0, 64).map((n) => {
    const rec = isRecord(n) ? n : {};
    return {
      channel: Math.round(num(rec['channel'], 0, 0, Math.max(0, patches.length - 1))),
      midi: Math.round(num(rec['midi'], 60, 0, 127)),
      startTick: Math.round(num(rec['startTick'], 0, 0, 4096)),
      durationTicks: Math.round(num(rec['durationTicks'], 4, 1, 256)),
      velocity: velocity(rec['velocity']),
    };
  });

  const bpm = num(raw['bpm'], 72, 30, 240);
  const ticksPerBeat = Math.round(num(raw['ticksPerBeat'], 4, 1, 16));
  // Match the native frame cap, release envelope and effects tail.
  for (const note of notes) {
    const end = (note.startTick + note.durationTicks) * 60 / (bpm * ticksPerBeat);
    const release = (patches[note.channel]?.releaseMs ?? 500) / 1000;
    if ((end + release + 1.5) * 44100 > 16_777_215) return undefined;
  }
  const rawDelay = isRecord(raw['delay']) ? raw['delay'] : {};
  const rawReverb = isRecord(raw['reverb']) ? raw['reverb'] : {};
  return {
    ...(typeof raw['loop'] === 'boolean' ? { loop: raw['loop'] } : {}),
    name: strOr(raw['name'], 48),
    bpm, ticksPerBeat,
    patches,
    notes,
    delay: {
      leftMs: num(rawDelay['leftMs'], 351, 10, 1900),
      rightMs: num(rawDelay['rightMs'], 468, 10, 1900),
      feedback: normalizeUnit(rawDelay['feedback'], 0.55),
      damp: normalizeUnit(rawDelay['damp'], 0.5),
      mix: normalizeUnit(rawDelay['mix'], 0.4),
    },
    reverb: {
      roomSize: normalizeUnit(rawReverb['roomSize'], 0.8),
      damp: normalizeUnit(rawReverb['damp'], 0.3),
      mix: normalizeUnit(rawReverb['mix'], 0.5),
    },
  };
}

export function serializeTrackSpec(spec: TrackSpecInput): string {
  const lines: string[] = [
    `DESK-TRACK/1 patches=${spec.patches.length} notes=${spec.notes.length}`,
    `TRACK bpm=${spec.bpm} ticks_per_beat=${spec.ticksPerBeat}`,
    `DELAY left_ms=${spec.delay.leftMs} right_ms=${spec.delay.rightMs} feedback=${spec.delay.feedback} damp=${spec.delay.damp} mix=${spec.delay.mix}`,
    `REVERB room_size=${spec.reverb.roomSize} damp=${spec.reverb.damp} mix=${spec.reverb.mix}`,
  ];
  for (const p of spec.patches) {
    lines.push(
      `PATCH waveform=${p.waveform} detune=${p.detuneCents} cutoff=${p.cutoffHz} resonance=${p.resonance} attack=${p.attackMs} decay=${p.decayMs} sustain=${p.sustain} release=${p.releaseMs}`,
    );
  }
  for (const n of spec.notes) {
    lines.push(
      `NOTE channel=${n.channel} midi=${n.midi} start=${n.startTick} dur=${n.durationTicks} vel=${n.velocity}`,
    );
  }
  lines.push('END');
  return `${lines.join('\n')}\n`;
}

function parseActionObject(raw: unknown): StudioAction | undefined {
  if (!isRecord(raw)) return undefined;
  const op = raw['op'] ?? raw['action'] ?? raw['type'];
  // A JSONL directive cannot acquire Studio authority through a second tag.
  if ('type' in raw && raw['type'] !== op) return undefined;
  if (op === 'ambient.stop') return { type: 'ambient.stop' };
  if (op === 'ambient.start') return { type: 'ambient.start' };
  if (op === 'studio.exit') return { type: 'studio.exit' };
  if (op === 'studio.enter') {
    return {
      type: 'studio.enter',
      title: strOr(raw['title'], 48),
      activeTrackName: strOr(raw['activeTrackName'], 48),
    };
  }
  if (op === 'ambient.set') {
    const p = isRecord(raw['params']) ? raw['params'] : raw;
    const params: Partial<AmbientSettings> = {
      ...(typeof p['bpm'] === 'number' ? { bpm: num(p['bpm'], 64, 40, 120) } : {}),
      ...(typeof p['rootMidi'] === 'number' ? { rootMidi: Math.round(num(p['rootMidi'], 38, 24, 48)) } : {}),
      ...(typeof p['intensity'] === 'number' ? { intensity: normalizeUnit(p['intensity'], 0.65) } : {}),
      ...(typeof p['bassWeight'] === 'number' ? { bassWeight: normalizeUnit(p['bassWeight'], 0.85) } : {}),
      ...(typeof p['space'] === 'number' ? { space: normalizeUnit(p['space'], 0.8) } : {}),
      ...(typeof p['brightness'] === 'number' ? { brightness: normalizeUnit(p['brightness'], 0.35) } : {}),
      ...(typeof p['tension'] === 'number' ? { tension: normalizeUnit(p['tension'], 0.25) } : {}),
      ...(typeof p['masterGain'] === 'number' ? { masterGain: normalizeUnit(p['masterGain'], 0.78) } : {}),
    };
    return { type: 'ambient.set', params };
  }
  if (op === 'studio.configure') {
    const s = isRecord(raw['spec']) ? raw['spec'] : raw;
    const visible = boolOr(s['visible']);
    const showWaveform = boolOr(s['showWaveform']);
    const showTracks = boolOr(s['showTracks']);
    const showMeters = boolOr(s['showMeters']);
    const title = strOr(s['title'], 48);
    const activeTrackName = strOr(s['activeTrackName'], 48);
    const spec: Partial<StudioPanelSpec> = {
      ...(visible !== undefined ? { visible } : {}),
      ...(typeof s['heightRows'] === 'number' ? { heightRows: Math.round(num(s['heightRows'], 14, 6, 24)) } : {}),
      ...(typeof s['mode'] === 'number' ? { mode: Math.round(num(s['mode'], 2, 0, 2)) } : {}),
      ...(showWaveform !== undefined ? { showWaveform } : {}),
      ...(showTracks !== undefined ? { showTracks } : {}),
      ...(showMeters !== undefined ? { showMeters } : {}),
      ...(title !== undefined ? { title } : {}),
      ...(activeTrackName !== undefined ? { activeTrackName } : {}),
    };
    return { type: 'studio.configure', spec };
  }
  if (op === 'synth.stop') return { type: 'synth.stop' };
  if (op === 'synth.play') {
    if (raw['loop'] !== undefined && typeof raw['loop'] !== 'boolean') return undefined;
    const loop = typeof raw['loop'] === 'boolean' ? { loop: raw['loop'] } : {};
    if ('path' in raw) {
      if ('track' in raw || typeof raw['path'] !== 'string' || !raw['path'].endsWith('.json')) return undefined;
      return { type: 'synth.load', path: raw['path'], ...loop };
    }
    const track = validateTrackSpec(raw['track'] ?? raw);
    if (track !== undefined) return { type: 'synth.play', track: { ...track, ...loop } };
  }
  return undefined;
}

// Only a final, unquoted fence may carry controls. Reject the whole batch on error.
export function studioReply(reply: string): { display: string; actions: StudioAction[] } {
  const plain = { display: reply, actions: [] };
  const trimmed = reply.trimEnd();
  if (!/\r?\n\x60{3}$/u.test(trimmed)) return plain;
  const match = /(?:^|\r?\n)\x60{3}desk-studio[ \t]*\r?\n([^\x60]*(?:\x60(?!\x60{2})[^\x60]*)*)\r?\n\x60{3}$/u.exec(trimmed);
  if (!match?.[1]) return plain;
  const display = reply.slice(0, match.index).trim();
  if (/\x60{3}|~~~/u.test(display)) return plain;
  try {
    const value: unknown = JSON.parse(match[1]);
    const items: unknown[] = Array.isArray(value) ? value : [value];
    if (!items.length || items.length > 16) return plain;
    const actions = items.map(parseActionObject);
    if (!actions.every((a): a is StudioAction => a !== undefined)) return plain;
    return { display: display || 'Sent to Studio.', actions };
  } catch {
    return plain;
  }
}

export function parseStudioActions(reply: string): StudioAction[] {
  return studioReply(reply).actions;
}
