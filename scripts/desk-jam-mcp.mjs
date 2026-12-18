#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = fileURLToPath(new URL('..', import.meta.url));
const jamBin = join(repoRoot, 'target/release/desk-jam');

const initialState = {
  running: false,
  bpm: 92,
  channels: Array.from({ length: 8 }, (_, index) => ({
    channel: index,
    owner: '',
    muted: false,
    waveform: 1,
    cutoffHz: 1200,
    noteCount: 0,
  })),
};

let state = structuredClone(initialState);
let child;

function startJam() {
  if (child !== undefined) return;
  child = spawn(jamBin, ['--telemetry'], {
    cwd: repoRoot,
    detached: true,
    stdio: ['pipe', 'ignore', 'ignore'],
  });
  const current = child;
  const onExit = () => {
    if (child !== current) return;
    child = undefined;
    state = structuredClone(initialState);
  };
  current.once('exit', onExit);
  current.once('error', onExit);
  current.stdin.on('error', () => { if (child === current) stopJam(); });
  state.running = true;
}

function stopJam() {
  const running = child;
  child = undefined;
  state = structuredClone(initialState);
  if (running?.pid === undefined) return;
  try {
    process.kill(-running.pid, 'SIGTERM');
  } catch {
    try {
      running.kill('SIGTERM');
    } catch {
      // Already exited.
    }
  }
}

function sendLine(line) {
  if (child === undefined) startJam();
  child?.stdin?.write(`${line}\n`);
}

const TOOLS = [
  {
    name: 'jam_status',
    description: 'Inspect the live bar-quantized multi-agent jam session (BPM and all 8 channels).',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'jam_start',
    description: 'Start the continuous bar-quantized desk-jam mixer.',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'jam_stop',
    description: 'Stop the live desk-jam mixer.',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'jam_set_bpm',
    description: 'Set jam tempo in BPM (40..200), applied at the next bar boundary.',
    inputSchema: {
      type: 'object',
      properties: { bpm: { type: 'number', minimum: 40, maximum: 200 } },
      required: ['bpm'],
    },
  },
  {
    name: 'jam_claim_channel',
    description: 'Assign ownership of channel 0..7 to a kitten/agent.',
    inputSchema: {
      type: 'object',
      properties: {
        channel: { type: 'integer', minimum: 0, maximum: 7 },
        owner: { type: 'string', minLength: 1, maxLength: 32 },
      },
      required: ['channel', 'owner'],
    },
  },
  {
    name: 'jam_set_patch',
    description: 'Set synth or percussion patch (waveform 0..9: Sine, Triangle, WarmSaw, Pulse, FmBell, SubReese, Kick, Snare, Hat, Rim) for a channel.',
    inputSchema: {
      type: 'object',
      properties: {
        channel: { type: 'integer', minimum: 0, maximum: 7 },
        waveform: { type: 'integer', minimum: 0, maximum: 9 },
        detuneCents: { type: 'number' },
        cutoffHz: { type: 'number' },
        resonance: { type: 'number' },
        attackMs: { type: 'number' },
        decayMs: { type: 'number' },
        sustain: { type: 'number' },
        releaseMs: { type: 'number' },
      },
      required: ['channel', 'waveform'],
    },
  },
  {
    name: 'jam_set_notes',
    description: 'Replace the 4-bar note pattern on channel 0..7, quantized to the next bar boundary.',
    inputSchema: {
      type: 'object',
      properties: {
        channel: { type: 'integer', minimum: 0, maximum: 7 },
        notes: {
          type: 'array',
          items: {
            type: 'object',
            properties: {
              midi: { type: 'integer', minimum: 0, maximum: 127 },
              startTick: { type: 'integer', minimum: 0, maximum: 63 },
              durationTicks: { type: 'integer', minimum: 1, maximum: 64 },
              velocity: { type: 'number', minimum: 0, maximum: 1 },
            },
            required: ['midi', 'startTick', 'durationTicks', 'velocity'],
          },
        },
      },
      required: ['channel', 'notes'],
    },
  },
  {
    name: 'jam_mute',
    description: 'Mute or unmute channel 0..7.',
    inputSchema: {
      type: 'object',
      properties: {
        channel: { type: 'integer', minimum: 0, maximum: 7 },
        muted: { type: 'boolean' },
      },
      required: ['channel', 'muted'],
    },
  },
];

function handleToolCall(name, args) {
  const ch = Math.max(0, Math.min(7, Math.round(Number(args?.channel ?? 0))));
  const slot = state.channels[ch];
  switch (name) {
    case 'jam_status':
      return state;
    case 'jam_start':
      startJam();
      return { ok: true, running: state.running };
    case 'jam_stop':
      stopJam();
      return { ok: true, running: false };
    case 'jam_set_bpm': {
      const bpm = Math.max(40, Math.min(200, Number(args?.bpm ?? 92)));
      state.bpm = bpm;
      sendLine(`BPM ${bpm}`);
      return { ok: true, bpm };
    }
    case 'jam_claim_channel': {
      const owner = String(args?.owner ?? '').trim().slice(0, 32);
      if (slot) slot.owner = owner;
      sendLine(`CLAIM channel=${ch} owner=${owner}`);
      return { ok: true, channel: ch, owner };
    }
    case 'jam_set_patch': {
      const waveform = Math.max(0, Math.min(9, Math.round(Number(args?.waveform ?? 1))));
      const cutoffHz = Math.max(40, Math.min(12000, Number(args?.cutoffHz ?? 1200)));
      if (slot) {
        slot.waveform = waveform;
        slot.cutoffHz = cutoffHz;
      }
      sendLine(
        `PATCH channel=${ch} waveform=${waveform} detune=${Number(args?.detuneCents ?? 8)} cutoff=${cutoffHz} `
        + `resonance=${Number(args?.resonance ?? 0.2)} attack=${Number(args?.attackMs ?? 20)} `
        + `decay=${Number(args?.decayMs ?? 250)} sustain=${Number(args?.sustain ?? 0.7)} release=${Number(args?.releaseMs ?? 350)}`,
      );
      return { ok: true, channel: ch, waveform, cutoffHz };
    }
    case 'jam_set_notes': {
      const notes = Array.isArray(args?.notes) ? args.notes.slice(0, 64) : [];
      if (notes.length === 0) {
        if (slot) slot.noteCount = 0;
        sendLine(`CLEAR_NOTES ${ch}`);
      } else {
        for (const n of notes) {
          sendLine(
            `NOTE channel=${ch} midi=${Math.round(Number(n.midi ?? 60))} `
            + `start=${Math.round(Number(n.startTick ?? 0))} `
            + `dur=${Math.max(1, Math.round(Number(n.durationTicks ?? 4)))} `
            + `vel=${Math.max(0, Math.min(1, Number(n.velocity ?? 0.75)))}`,
          );
        }
        sendLine(`COMMIT_NOTES ${ch}`);
        if (slot) slot.noteCount = notes.length;
      }
      return { ok: true, channel: ch, noteCount: notes.length };
    }
    case 'jam_mute': {
      const muted = Boolean(args?.muted);
      if (slot) slot.muted = muted;
      sendLine(`MUTE channel=${ch} muted=${muted}`);
      return { ok: true, channel: ch, muted };
    }
    default:
      throw new Error(`Unknown tool: ${name}`);
  }
}

function respond(id, result) {
  process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', id, result })}\n`);
}

function respondError(id, code, message) {
  process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', id, error: { code, message } })}\n`);
}

const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on('line', (line) => {
  if (!line.trim()) return;
  let req;
  try {
    req = JSON.parse(line);
  } catch {
    return;
  }
  const { id, method, params } = req;
  if (id === undefined) return;
  try {
    if (method === 'initialize') {
      respond(id, {
        protocolVersion: '2024-11-05',
        serverInfo: { name: 'desk-jam', version: '0.1.0' },
        capabilities: { tools: {} },
      });
    } else if (method === 'tools/list') {
      respond(id, { tools: TOOLS });
    } else if (method === 'tools/call') {
      const result = handleToolCall(params?.name, params?.arguments);
      respond(id, { content: [{ type: 'text', text: JSON.stringify(result) }] });
    } else {
      respondError(id, -32601, `Method not found: ${method}`);
    }
  } catch (err) {
    respondError(id, -32000, err instanceof Error ? err.message : String(err));
  }
});

rl.on('close', stopJam);
process.on('SIGINT', () => { stopJam(); process.exit(0); });
process.on('SIGTERM', () => { stopJam(); process.exit(0); });
