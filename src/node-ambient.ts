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

export interface AmbientPort {
  readonly available: boolean;
  start(): void;
  stop(): void;
  setParams(params: Partial<AmbientSettings>): void;
  playTrack?(spec: TrackSpecInput, onEnded?: () => void): void;
  stopTrack?(): void;
  telemetry?(): AmbientTelemetry | undefined;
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
  let synthChild: ChildProcess | undefined;
  let chunkStartedAt = 0;
  let chunkSlices: number[][] = [];
  let chunkBpm = 64;
  let chunkIntensity = 0.65;
  let chunkBass = 0.85;
  let chunkSpace = 0.8;
  let chunkBrightness = 0.35;
  let chunkTension = 0.25;
  let stdoutBuffer = '';

  const parseTelemetryLine = (line: string): void => {
    if (!line.startsWith('WAVE ')) return;
    const parts = line.slice(5).trim().split(/\s+/u);
    let dataHex = '';
    for (const part of parts) {
      const eq = part.indexOf('=');
      if (eq < 0) continue;
      const key = part.slice(0, eq);
      const val = part.slice(eq + 1);
      const num = Number(val);
      if (key === 'bpm' && Number.isFinite(num)) chunkBpm = num;
      else if (key === 'intensity' && Number.isFinite(num)) chunkIntensity = num;
      else if (key === 'bass' && Number.isFinite(num)) chunkBass = num;
      else if (key === 'space' && Number.isFinite(num)) chunkSpace = num;
      else if (key === 'brightness' && Number.isFinite(num)) chunkBrightness = num;
      else if (key === 'tension' && Number.isFinite(num)) chunkTension = num;
      else if (key === 'data') dataHex = val;
    }
    const sliceCount = Math.floor(dataHex.length / 32);
    const nextSlices: number[][] = [];
    for (let s = 0; s < sliceCount; s += 1) {
      const slice: number[] = [];
      for (let t = 0; t < 16; t += 1) {
        const offset = (s * 16 + t) * 2;
        const byte = Number.parseInt(dataHex.slice(offset, offset + 2), 16);
        slice.push(Number.isFinite(byte) ? (byte - 128) / 127 : 0);
      }
      nextSlices.push(slice);
    }
    if (nextSlices.length > 0) {
      chunkSlices = nextSlices;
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
    stdoutBuffer = '';
    if (running === undefined || running.pid === undefined) return;
    try {
      // Kill the process group so afplay exits immediately alongside desk-ambient.
      process.kill(-running.pid, 'SIGTERM');
    } catch {
      try {
        running.kill('SIGTERM');
      } catch {
        // Already exited.
      }
    }
  };

  const playTrack = (spec: TrackSpecInput, onEnded?: () => void): void => {
    if (synthBinary === undefined) return;
    stop();
    chunkSlices = [];
    let synthBuf = '';
    const spawned = spawn(synthBinary, ['--track-stdin', '--telemetry'], {
      cwd: repoRoot,
      detached: true,
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    spawned.stdout?.setEncoding('utf8');
    spawned.stdout?.on('data', (chunk: string) => {
      synthBuf += chunk;
      let nl = synthBuf.indexOf('\n');
      while (nl >= 0) {
        parseTelemetryLine(synthBuf.slice(0, nl));
        synthBuf = synthBuf.slice(nl + 1);
        nl = synthBuf.indexOf('\n');
      }
    });
    spawned.on('exit', () => {
      if (synthChild === spawned) {
        synthChild = undefined;
        onEnded?.();
      }
    });
    synthChild = spawned;
    spawned.stdin?.end(serializeTrackSpec(spec));
  };

  const start = (): void => {
    if (child !== undefined) return;
    const spawned = spawn(binary, ['--loop', '--telemetry', '--seconds', '15'], {
      cwd: repoRoot,
      detached: true,
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    spawned.stdout?.setEncoding('utf8');
    spawned.stdout?.on('data', (chunk: string) => {
      stdoutBuffer += chunk;
      let nl = stdoutBuffer.indexOf('\n');
      while (nl >= 0) {
        parseTelemetryLine(stdoutBuffer.slice(0, nl));
        stdoutBuffer = stdoutBuffer.slice(nl + 1);
        nl = stdoutBuffer.indexOf('\n');
      }
    });
    spawned.on('exit', () => {
      if (child === spawned) child = undefined;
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
    const sliceIndex = Math.min(chunkSlices.length - 1, Math.floor(elapsedMs / 50));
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

  return {
    available: true,
    start,
    stop,
    setParams,
    playTrack,
    stopTrack,
    telemetry,
  };
}
