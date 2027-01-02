import { spawn, type ChildProcess } from 'node:child_process';
import { constants } from 'node:fs';
import { access } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serializeTrackSpec, type TrackSpecInput } from './studio-bridge.js';

export interface AmbientSettings {
  readonly bpm: number;
  readonly rootMidi: number;
  readonly intensity: number;
  readonly bassWeight: number;
  readonly space: number;
  readonly brightness: number;
  readonly tension: number;
  readonly masterGain: number;
}

export interface AmbientTelemetry {
  readonly bpm: number;
  readonly intensity: number;
  readonly bassWeight: number;
  readonly space: number;
  readonly brightness: number;
  readonly tension: number;
  readonly samples: readonly number[];
  readonly sliceIndex: number;
  readonly playing: boolean;
}

export interface TrackEndDetail {
  readonly ambientStopped?: boolean;
}

export interface AmbientPort {
  readonly available: boolean;
  start(): void;
  stop(): void;
  setParams(params: Partial<AmbientSettings>): void;
  playTrack?(spec: TrackSpecInput, onEnded?: (error?: string, detail?: TrackEndDetail) => void): boolean | void;
  stopTrack?(): void;
  telemetry?(): AmbientTelemetry | undefined;
  onEnded?(listener: (error: string) => void): { dispose(): void };
}

export const TELEMETRY_SAMPLE_RATE = 44_100;
export const TELEMETRY_SLICE_MS = 50;

export interface ParsedWaveLine {
  readonly bpm?: number;
  readonly intensity?: number;
  readonly bass?: number;
  readonly space?: number;
  readonly brightness?: number;
  readonly tension?: number;
  readonly periodFrames?: number;
  readonly slices: number[][];
}

export function parseWaveLine(line: string): ParsedWaveLine | undefined {
  if (!line.startsWith('WAVE ')) return undefined;
  const parts = line.slice(5).trim().split(/\s+/u);
  let bpm: number | undefined;
  let intensity: number | undefined;
  let bass: number | undefined;
  let space: number | undefined;
  let brightness: number | undefined;
  let tension: number | undefined;
  let periodFrames: number | undefined;
  let dataHex = '';
  for (const part of parts) {
    const eq = part.indexOf('=');
    if (eq < 0) continue;
    const key = part.slice(0, eq);
    const val = part.slice(eq + 1);
    const num = Number(val);
    if (key === 'bpm' && Number.isFinite(num)) bpm = num;
    else if (key === 'intensity' && Number.isFinite(num)) intensity = num;
    else if (key === 'bass' && Number.isFinite(num)) bass = num;
    else if (key === 'space' && Number.isFinite(num)) space = num;
    else if (key === 'brightness' && Number.isFinite(num)) brightness = num;
    else if (key === 'tension' && Number.isFinite(num)) tension = num;
    else if (key === 'period' && Number.isFinite(num) && num > 0) periodFrames = num;
    else if (key === 'data') dataHex = val;
  }
  const sliceCount = Math.floor(dataHex.length / 32);
  const slices: number[][] = [];
  for (let s = 0; s < sliceCount; s += 1) {
    const slice: number[] = [];
    for (let t = 0; t < 16; t += 1) {
      const offset = (s * 16 + t) * 2;
      const byte = Number.parseInt(dataHex.slice(offset, offset + 2), 16);
      slice.push(Number.isFinite(byte) ? (byte - 128) / 127 : 0);
    }
    slices.push(slice);
  }
  return {
    ...(bpm === undefined ? {} : { bpm }),
    ...(intensity === undefined ? {} : { intensity }),
    ...(bass === undefined ? {} : { bass }),
    ...(space === undefined ? {} : { space }),
    ...(brightness === undefined ? {} : { brightness }),
    ...(tension === undefined ? {} : { tension }),
    ...(periodFrames === undefined ? {} : { periodFrames }),
    slices,
  };
}

export function selectTelemetrySlice(
  sliceCount: number,
  elapsedMs: number,
  loopingTrack: boolean,
  periodFrames?: number,
): number {
  if (sliceCount <= 0) return 0;
  const clampedElapsed = Math.max(0, elapsedMs);
  if (loopingTrack) {
    if (periodFrames !== undefined && periodFrames > 0) {
      const periodMs = (periodFrames * 1000) / TELEMETRY_SAMPLE_RATE;
      const positionMs = clampedElapsed % periodMs;
      return Math.min(sliceCount - 1, Math.floor(positionMs / TELEMETRY_SLICE_MS));
    }
    return Math.floor(clampedElapsed / TELEMETRY_SLICE_MS) % sliceCount;
  }
  return Math.min(sliceCount - 1, Math.floor(clampedElapsed / TELEMETRY_SLICE_MS));
}

const repoRoot = fileURLToPath(new URL('..', import.meta.url));

async function findExecutable(path: string): Promise<boolean> {
  return access(path, constants.X_OK).then(() => true, () => false);
}

export async function openAmbient(): Promise<AmbientPort> {
  if (process.platform !== 'darwin') {
    return {
      available: false,
      start() {},
      stop() {},
      setParams() {},
    };
  }

  const hasAfplay = await findExecutable('/usr/bin/afplay');
  if (!hasAfplay) {
    return {
      available: false,
      start() {},
      stop() {},
      setParams() {},
    };
  }

  const releaseBin = join(repoRoot, 'target/release/desk-ambient');
  const debugBin = join(repoRoot, 'target/debug/desk-ambient');
  const binary = (await findExecutable(releaseBin))
    ? releaseBin
    : (await findExecutable(debugBin))
      ? debugBin
      : undefined;

  const synthReleaseBin = join(repoRoot, 'target/release/desk-synth');
  const synthDebugBin = join(repoRoot, 'target/debug/desk-synth');
  const synthBinary = (await findExecutable(synthReleaseBin))
    ? synthReleaseBin
    : (await findExecutable(synthDebugBin))
      ? synthDebugBin
      : undefined;

  if (binary === undefined) {
    return {
      available: false,
      start() {},
      stop() {},
      setParams() {},
    };
  }

  let child: ChildProcess | undefined;
  let looping = false;
  let synthChild: ChildProcess | undefined;
  let chunkStartedAt = 0;
  let chunkSlices: number[][] = [];
  let chunkPeriodFrames: number | undefined;
  let chunkBpm = 64;
  let chunkIntensity = 0.65;
  let chunkBass = 0.85;
  let chunkSpace = 0.8;
  let chunkBrightness = 0.35;
  let chunkTension = 0.25;
  let stdoutBuffer = '';
  const endedListeners = new Set<(error: string) => void>();

  const parseTelemetryLine = (line: string): void => {
    const parsed = parseWaveLine(line);
    if (parsed === undefined) return;
    if (parsed.bpm !== undefined) chunkBpm = parsed.bpm;
    if (parsed.intensity !== undefined) chunkIntensity = parsed.intensity;
    if (parsed.bass !== undefined) chunkBass = parsed.bass;
    if (parsed.space !== undefined) chunkSpace = parsed.space;
    if (parsed.brightness !== undefined) chunkBrightness = parsed.brightness;
    if (parsed.tension !== undefined) chunkTension = parsed.tension;
    chunkPeriodFrames = parsed.periodFrames;
    if (parsed.slices.length > 0) {
      chunkSlices = parsed.slices;
      chunkStartedAt = performance.now();
    }
  };

  const stopTrack = (): void => {
    const running = synthChild;
    synthChild = undefined;
    if (running === undefined || running.pid === undefined) return;
    try {
      process.kill(-running.pid, 'SIGTERM');
    } catch {
      try {
        running.kill('SIGTERM');
      } catch {
        // Already exited.
      }
    }
  };

  const stop = (): void => {
    stopTrack();
    const running = child;
    child = undefined;
    chunkSlices = [];
    chunkStartedAt = 0;
    chunkPeriodFrames = undefined;
    stdoutBuffer = '';
    if (running === undefined || running.pid === undefined) return;
    try {
      // Stop the entire playback process group.
      process.kill(-running.pid, 'SIGTERM');
    } catch {
      try {
        running.kill('SIGTERM');
      } catch {
        // Already exited.
      }
    }
  };

  const playTrack = (spec: TrackSpecInput, onEnded?: (error?: string, detail?: TrackEndDetail) => void): boolean => {
    if (synthBinary === undefined) {
      onEnded?.('Studio needs the desk-synth binary.', { ambientStopped: false });
      return false;
    }
    looping = spec.loop === true;
    stop();
    chunkSlices = [];
    chunkStartedAt = 0;
    chunkPeriodFrames = undefined;
    let synthBuf = '';
    const spawned = spawn(synthBinary, ['--track-stdin', '--telemetry', ...(looping ? ['--loop'] : [])], {
      cwd: repoRoot,
      detached: true,
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    spawned.stdout?.setEncoding('utf8');
    spawned.stdout?.on('data', (chunk: string) => {
      if (synthChild !== spawned) return;
      synthBuf += chunk;
      let nl = synthBuf.indexOf('\n');
      while (nl >= 0) {
        parseTelemetryLine(synthBuf.slice(0, nl));
        synthBuf = synthBuf.slice(nl + 1);
        nl = synthBuf.indexOf('\n');
      }
    });
    const ended = (error?: string): void => {
      if (synthChild === spawned) {
        synthChild = undefined;
        onEnded?.(error, { ambientStopped: true });
      }
    };
    spawned.once('error', error => ended(error.message));
    spawned.stdin?.once('error', error => ended(error.message));
    spawned.once('exit', code => ended(code === 0 ? undefined : 'Studio playback failed. Check the audio output.'));
    synthChild = spawned;
    spawned.stdin?.end(serializeTrackSpec(spec));
    return true;
  };

  const start = (): void => {
    stopTrack();
    if (child !== undefined) return;
    chunkSlices = [];
    chunkStartedAt = 0;
    chunkPeriodFrames = undefined;
    chunkBpm = 64;
    stdoutBuffer = '';
    const spawned = spawn(binary, ['--loop', '--telemetry'], {
      cwd: repoRoot,
      detached: true,
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    spawned.stdout?.setEncoding('utf8');
    spawned.stdout?.on('data', (chunk: string) => {
      if (child !== spawned) return;
      stdoutBuffer += chunk;
      let nl = stdoutBuffer.indexOf('\n');
      while (nl >= 0) {
        parseTelemetryLine(stdoutBuffer.slice(0, nl));
        stdoutBuffer = stdoutBuffer.slice(nl + 1);
        nl = stdoutBuffer.indexOf('\n');
      }
    });
    const notifyUnexpectedExit = (reason: string): void => {
      if (child !== spawned) return;
      child = undefined;
      chunkSlices = [];
      chunkPeriodFrames = undefined;
      stdoutBuffer = '';
      for (const listener of endedListeners) listener(reason);
    };
    spawned.once('error', (error) => notifyUnexpectedExit(error.message));
    spawned.once('exit', (code, signal) => {
      notifyUnexpectedExit(
        code === 0
          ? 'Background music ended unexpectedly.'
          : `Background music failed (${signal ?? code ?? 'unknown'}). Check the audio output.`,
      );
    });
    spawned.stdin?.once('error', (error) => {
      if (child !== spawned) return;
      stop();
      for (const listener of endedListeners) listener(error.message || 'Background music stream failed.');
    });
    child = spawned;
  };

  const setParams = (params: Partial<AmbientSettings>): void => {
    const stdin = child?.stdin;
    if (stdin === undefined || stdin === null || stdin.destroyed) return;
    const entries: string[] = [];
    if (params.bpm !== undefined) entries.push(`bpm=${params.bpm}`);
    if (params.rootMidi !== undefined) entries.push(`root_midi=${params.rootMidi}`);
    if (params.intensity !== undefined) entries.push(`intensity=${params.intensity}`);
    if (params.bassWeight !== undefined) entries.push(`bass_weight=${params.bassWeight}`);
    if (params.space !== undefined) entries.push(`space=${params.space}`);
    if (params.brightness !== undefined) entries.push(`brightness=${params.brightness}`);
    if (params.tension !== undefined) entries.push(`tension=${params.tension}`);
    if (params.masterGain !== undefined) entries.push(`master_gain=${params.masterGain}`);
    if (entries.length > 0) stdin.write(`${entries.join(',')}\n`);
  };

  const telemetry = (): AmbientTelemetry | undefined => {
    if ((child === undefined && synthChild === undefined) || chunkSlices.length === 0) return undefined;
    const elapsedMs = Math.max(0, performance.now() - chunkStartedAt);
    const sliceIndex = selectTelemetrySlice(chunkSlices.length, elapsedMs, Boolean(synthChild && looping), chunkPeriodFrames);
    const samples = chunkSlices[sliceIndex] ?? [];
    return {
      bpm: chunkBpm,
      intensity: chunkIntensity,
      bassWeight: chunkBass,
      space: chunkSpace,
      brightness: chunkBrightness,
      tension: chunkTension,
      samples,
      sliceIndex,
      playing: true,
    };
  };

  const onEnded = (listener: (error: string) => void): { dispose(): void } => {
    endedListeners.add(listener);
    return { dispose() { endedListeners.delete(listener); } };
  };

  return {
    available: true,
    start,
    stop,
    setParams,
    ...(synthBinary === undefined ? {} : { playTrack }),
    stopTrack,
    telemetry,
    onEnded,
  };
}
