import type { AmbientSettings } from './node-ambient.js';
import { parseWireJson } from './agent-wire-json.js';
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

export interface StudioRefusal {
  readonly index?: number;
  readonly path: string;
  readonly code: 'invalid_json' | 'invalid_count' | 'invalid_field' | 'invalid_fence' | 'unknown_operation' | 'unavailable';
}

export type StudioBatch =
  | { readonly actions: readonly StudioAction[]; readonly refusal?: never }
  | { readonly actions: readonly []; readonly refusal: StudioRefusal };

class InvalidStudioInput extends Error {
  constructor(readonly path: string, readonly code: StudioRefusal['code']) {
    super(path);
  }
}

function reject(path: string, code: StudioRefusal['code'] = 'invalid_field'): never {
  throw new InvalidStudioInput(path, code);
}

export function studioRefusalMessage({ index, path, code }: StudioRefusal): string {
  const target = index === undefined ? path : `actions[${index}]${path === '' ? '' : '.' + path}`;
  const reason = {
    invalid_json: 'invalid JSON',
    invalid_count: 'count outside the allowed range',
    invalid_field: 'invalid or missing field',
    invalid_fence: 'expected one standalone desk-studio fence',
    unknown_operation: 'unknown operation',
    unavailable: 'operation unavailable',
  }[code];
  return `${target}: ${reason}`;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

type Field = 'boolean' | 'number' | 'string' | 'waveform';

function fields(raw: unknown, path: string, schema: Readonly<Record<string, Field>>, allowEmpty = false): Record<string, unknown> {
  if (!isRecord(raw) || (!allowEmpty && Object.keys(raw).length === 0)) reject(path);
  for (const [name, value] of Object.entries(raw)) {
    if (!Object.hasOwn(schema, name)) reject(path);
    const kind = schema[name];
    if (kind === 'waveform' && ((typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= 9)
      || (typeof value === 'string' && waveform(value) >= 0))) continue;
    if (kind !== 'waveform' && typeof value === kind
      && (typeof value !== 'number' || Number.isFinite(value))) continue;
    reject(`${path}.${name}`);
  }
  return raw;
}

function noteInteger(value: unknown, path: string, fallback: number, min: number, max: number): number {
  if (value === undefined) return fallback;
  if (typeof value !== 'number' || !Number.isInteger(value) || value < min || value > max) reject(path);
  return value;
}

function entries(value: unknown, path: string, max: number): unknown[] {
  if (!Array.isArray(value)) reject(path);
  if (value.length === 0 || value.length > max) reject(path, 'invalid_count');
  return value;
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

function readTrackSpec(raw: unknown): TrackSpecInput {
  if (!isRecord(raw)) reject('track');
  const rawPatches = entries(raw['patches'], 'track.patches', 8);
  const rawNotes = entries(raw['notes'], 'track.notes', 64);
  const delay = raw['delay'] === undefined ? {} : fields(raw['delay'], 'track.delay', {
    leftMs: 'number', rightMs: 'number', feedback: 'number', damp: 'number', mix: 'number',
  }, true);
  const reverb = raw['reverb'] === undefined ? {} : fields(raw['reverb'], 'track.reverb', {
    roomSize: 'number', damp: 'number', mix: 'number',
  }, true);
  if (raw['loop'] !== undefined && typeof raw['loop'] !== 'boolean') reject('track.loop');
  if (raw['name'] !== undefined && typeof raw['name'] !== 'string') reject('track.name');
  if (raw['bpm'] !== undefined && !Number.isFinite(raw['bpm'])) reject('track.bpm');
  if (raw['ticksPerBeat'] !== undefined && !Number.isFinite(raw['ticksPerBeat'])) reject('track.ticksPerBeat');

  const patches = Array.from(rawPatches, (patch, index): SynthPatchInput => {
    const rec = fields(patch, `track.patches[${index}]`, {
      waveform: 'waveform', detuneCents: 'number', cutoffHz: 'number', resonance: 'number',
      attackMs: 'number', decayMs: 'number', sustain: 'number', releaseMs: 'number',
    });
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

  const notes = Array.from(rawNotes, (note, index): SynthNoteInput => {
    const path = `track.notes[${index}]`;
    const rec = fields(note, path, {
      channel: 'number', midi: 'number', startTick: 'number', durationTicks: 'number', velocity: 'number',
    });
    const gain = rec['velocity'];
    if (typeof gain === 'number' && (gain < 0 || gain > 1000)) reject(path + '.velocity');
    return {
      channel: noteInteger(rec['channel'], path + '.channel', 0, 0, patches.length - 1),
      midi: noteInteger(rec['midi'], path + '.midi', 60, 0, 127),
      startTick: noteInteger(rec['startTick'], path + '.startTick', 0, 0, 4096),
      durationTicks: noteInteger(rec['durationTicks'], path + '.durationTicks', 4, 1, 256),
      velocity: velocity(gain),
    };
  });

  const bpm = num(raw['bpm'], 72, 30, 240);
  const ticksPerBeat = Math.round(num(raw['ticksPerBeat'], 4, 1, 16));
  // Match the native frame cap, release envelope and effects tail.
  for (const [index, note] of notes.entries()) {
    const end = (note.startTick + note.durationTicks) * 60 / (bpm * ticksPerBeat);
    const release = (patches[note.channel]?.releaseMs ?? 500) / 1000;
    if ((end + release + 1.5) * 44100 > 16_777_215) reject(`track.notes[${index}]`);
  }
  return {
    ...(typeof raw['loop'] === 'boolean' ? { loop: raw['loop'] } : {}),
    name: strOr(raw['name'], 48),
    bpm, ticksPerBeat,
    patches,
    notes,
    delay: {
      leftMs: num(delay['leftMs'], 351, 10, 1900),
      rightMs: num(delay['rightMs'], 468, 10, 1900),
      feedback: normalizeUnit(delay['feedback'], 0.55),
      damp: normalizeUnit(delay['damp'], 0.5),
      mix: normalizeUnit(delay['mix'], 0.4),
    },
    reverb: {
      roomSize: normalizeUnit(reverb['roomSize'], 0.8),
      damp: normalizeUnit(reverb['damp'], 0.3),
      mix: normalizeUnit(reverb['mix'], 0.5),
    },
  };
}

export function validateTrackSpec(raw: unknown): TrackSpecInput | undefined {
  try {
    return readTrackSpec(raw);
  } catch (error) {
    if (error instanceof InvalidStudioInput) return undefined;
    throw error;
  }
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

function parseActionObject(raw: unknown): StudioAction {
  if (!isRecord(raw)) reject('');
  const { op: primary, action, type, ...body } = raw;
  const op = primary ?? action ?? type;
  if ([primary, action, type].some((tag) => tag !== undefined && tag !== op)) reject('op');
  if (op === 'ambient.stop' || op === 'ambient.start' || op === 'studio.exit' || op === 'synth.stop') {
    fields(body, 'op', {}, true);
    return { type: op };
  }
  if (op === 'studio.enter') {
    fields(body, 'op', { title: 'string', activeTrackName: 'string' }, true);
    const title = strOr(body['title'], 48);
    const activeTrackName = strOr(body['activeTrackName'], 48);
    return {
      type: 'studio.enter',
      ...(title === undefined ? {} : { title }),
      ...(activeTrackName === undefined ? {} : { activeTrackName }),
    };
  }
  if (op === 'ambient.set') {
    const { params: nested, ...flat } = body;
    if (nested !== undefined && Object.keys(flat).length > 0) reject('params');
    const p = fields(nested === undefined ? flat : nested, 'params', {
      bpm: 'number', rootMidi: 'number', intensity: 'number', bassWeight: 'number',
      space: 'number', brightness: 'number', tension: 'number', masterGain: 'number',
    });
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
    if (Object.keys(body).some((name) => name !== 'spec')) reject('spec');
    const s = fields(raw['spec'], 'spec', {
      visible: 'boolean', heightRows: 'number', mode: 'number', showWaveform: 'boolean',
      showTracks: 'boolean', showMeters: 'boolean', title: 'string', activeTrackName: 'string',
    });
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
  if (op === 'synth.play') {
    if (Object.keys(body).some((name) => name !== 'track' && name !== 'path' && name !== 'loop')) reject('track');
    if (raw['loop'] !== undefined && typeof raw['loop'] !== 'boolean') reject('loop');
    const loop = typeof raw['loop'] === 'boolean' ? { loop: raw['loop'] } : {};
    if ('path' in raw) {
      if ('track' in raw || typeof raw['path'] !== 'string' || !raw['path'].endsWith('.json')) reject('path');
      return { type: 'synth.load', path: raw['path'], ...loop };
    }
    return { type: 'synth.play', track: { ...readTrackSpec(raw['track']), ...loop } };
  }
  reject('op', 'unknown_operation');
}

export function validateStudioBatch(raw: unknown): StudioBatch {
  if (!Array.isArray(raw) || raw.length === 0 || raw.length > 16) {
    return { actions: [], refusal: { path: 'actions', code: 'invalid_count' } };
  }
  const actions: StudioAction[] = [];
  for (const [index, item] of raw.entries()) {
    try {
      actions.push(parseActionObject(item));
    } catch (error) {
      if (error instanceof InvalidStudioInput) {
        return { actions: [], refusal: { index, path: error.path, code: error.code } };
      }
      throw error;
    }
  }
  return { actions };
}

export type StudioAdmission =
  | { readonly kind: 'none'; readonly actions: readonly []; readonly refusal?: never }
  | { readonly kind: 'proposal'; readonly actions: readonly StudioAction[]; readonly refusal?: never }
  | { readonly kind: 'refused'; readonly actions: readonly []; readonly refusal: StudioRefusal };

export function admitStudioBatch(raw: unknown): StudioAdmission {
  const batch = validateStudioBatch(raw);
  return batch.refusal ? { kind: 'refused', ...batch } : { kind: 'proposal', ...batch };
}

const studioMarker = /(?:`{3,}|~{3,})[ \t]*desk[-_]studio/iu;

// Display may quote examples. Narration stops before a control aperture even if
// its body is malformed, truncated, quoted or follows ordinary text.
export function speechPrefix(text: string): string {
  const otherControl = /(?:`{3,}|~{3,})[ \t]*jsonl?|(?:^|\n)[ \t>]*(?:\{|\[\s*\{)|(?:\[\s*)?\{\s*"|\bDESK_(?:TOOL|CHAT_SEARCH)\b/iu;
  const start = Math.min(studioMarker.exec(text)?.index ?? text.length, otherControl.exec(text)?.index ?? text.length);
  return start === text.length ? text : text.slice(0, start).replace(/(?:^|\n)[ \t>]*$/u, '').trimEnd();
}

export type StudioReply = StudioAdmission & {
  readonly display: string;
  readonly spoken?: string;
  readonly rejectedTaggedBatch?: true;
};

// Only the complete, unquoted, standalone fence may propose a batch.
export function studioReply(reply: string): StudioReply {
  const spoken = speechPrefix(reply);
  const plain = { kind: 'none' as const, display: reply, actions: [] as const,
    ...(spoken === reply ? {} : { spoken }) };
  const marker = studioMarker.exec(reply);
  if (!marker) return plain;
  const malformed = { kind: 'refused' as const, display: reply, spoken, actions: [] as const,
    refusal: { path: 'actions', code: 'invalid_fence' as const } };
  const trimmed = reply.trimEnd();
  if (!/\r?\n\x60{3}$/u.test(trimmed)) return malformed;
  const match = /(?:^|\r?\n)\x60{3}desk-studio[ \t]*\r?\n([^\x60]*(?:\x60(?!\x60{2})[^\x60]*)*)\r?\n\x60{3}$/u.exec(trimmed);
  if (match?.[1] === undefined) return malformed;
  const display = reply.slice(0, match.index).trim();
  if (/\x60{3}|~~~/u.test(display)) return malformed;
  let value: unknown;
  try {
    value = parseWireJson(match[1]);
  } catch {
    return { kind: 'refused', display, spoken, actions: [], refusal: { path: 'actions', code: 'invalid_json' } };
  }
  const items: unknown[] = Array.isArray(value) ? value : [value];
  const batch = admitStudioBatch(items);
  if (batch.refusal !== undefined) {
    // An invalid fence with a directive tag is ambiguous with a JSONL turn.
    const tagged = items.some(item => {
      if (!isRecord(item)) return false;
      if ('score' in item) return true;
      if (!('type' in item)) return false;
      const type = item['type'];
      return typeof type !== 'string' || !/^(?:ambient|studio|synth)\./u.test(type)
        || type !== (item['op'] ?? item['action'] ?? type);
    });
    return { ...batch, display, spoken, ...(tagged ? { rejectedTaggedBatch: true } : {}) };
  }
  if (display) return { ...malformed, display };
  return { ...batch, display: 'Sent to Studio.', spoken: '' };
}

export function parseStudioActions(reply: string): readonly StudioAction[] {
  return studioReply(reply).actions;
}
