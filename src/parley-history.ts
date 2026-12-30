import { constants } from 'node:fs';
import { open, readdir } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';

const MAX_BYTES = 512 * 1024;
const MAX_RECORDS = 256;
const SEGMENT = /^\d{4}-\d{2}-\d{2}\.jsonl$/u;

export interface HistoryRecord {
  readonly key: string;
  readonly title: string;
  readonly details: string;
}

export type HistorySnapshot =
  | { readonly status: 'missing' | 'unavailable' }
  | { readonly status: 'ready'; readonly records: readonly HistoryRecord[] };

export type ReadHistory = () => Promise<HistorySnapshot>;

export function historyDirectory(): string {
  const configured = process.env['PARLEY_VOUS_HISTORY']?.trim();
  if (configured && isAbsolute(configured)) return configured;
  const state = process.env['XDG_STATE_HOME'];
  return join(state && isAbsolute(state) ? state : join(homedir(), '.local', 'state'), 'parley-vous', 'history');
}

function readRecord(key: string, line: string): HistoryRecord | undefined {
  try {
    const value: unknown = JSON.parse(line);
    if (typeof value !== 'object' || value === null || !('event' in value) || typeof value.event !== 'string') {
      return undefined;
    }
    const topTool = 'tool' in value && typeof value.tool === 'string' ? value.tool.trim() : '';
    const producer = 'producer' in value ? value.producer : undefined;
    const producerTool = typeof producer === 'object' && producer !== null && 'tool' in producer && typeof producer.tool === 'string'
      ? producer.tool.trim() : '';
    const tool = topTool || producerTool || undefined;
    const stamp = '_schema' in value ? value._schema : undefined;
    const schema = typeof stamp === 'object' && stamp !== null && 'id' in stamp && typeof stamp.id === 'string'
      ? stamp.id : undefined;
    const tick = schema === 'desk.echo.tick' && 'worldlineTickAfter' in value
      && typeof value.worldlineTickAfter === 'string' && /^\d+$/u.test(value.worldlineTickAfter)
      ? `#${value.worldlineTickAfter}` : undefined;
    const title = [schema ?? value.event, tick, tool].filter(Boolean).join(' · ');
    // Keep the source line for display so exact JSON numbers survive the preview.
    return { key, title, details: line };
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error;
    return undefined;
  }
}

function missing(error: unknown): boolean {
  return typeof error === 'object' && error !== null && 'code' in error && error.code === 'ENOENT';
}

export async function readParleyHistory(): Promise<HistorySnapshot> {
  const directory = historyDirectory();

  try {
    const entries = await readdir(directory, { withFileTypes: true });
    const segments = entries.filter((entry) => entry.isFile() && SEGMENT.test(entry.name))
      .map((entry) => entry.name).sort().reverse();
    const records: HistoryRecord[] = [];
    let remainingBytes = MAX_BYTES;
    for (const segment of segments) {
      if (remainingBytes === 0 || records.length === MAX_RECORDS) break;
      try {
        const file = await open(join(directory, segment), constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW);
        try {
          const stat = await file.stat();
          if (!stat.isFile() || stat.size === 0) continue;
          const end = stat.size;
          const start = Math.max(0, end - remainingBytes);
          // The extra byte tells us whether the read starts at a record boundary.
          const position = Math.max(0, start - 1);
          const buffer = Buffer.alloc(end - position);
          const { bytesRead } = await file.read(buffer, 0, buffer.length, position);
          remainingBytes -= Math.min(remainingBytes, bytesRead);

          if (bytesRead === 0) continue;
          let lineEnd = buffer.lastIndexOf(10, bytesRead - 1);
          while (lineEnd > 0 && records.length < MAX_RECORDS) {
            const previous = buffer.lastIndexOf(10, lineEnd - 1);
            if (previous < 0 && position !== 0) break;
            const lineStart = previous + 1;
            const key = `${segment}:${stat.ino}:${position + lineStart}`;
            const record = readRecord(key, buffer.toString('utf8', lineStart, lineEnd));
            if (record !== undefined) records.push(record);
            lineEnd = previous;
          }
        } finally {
          await file.close();
        }
      } catch (error) {
        if (!missing(error)) throw error;
      }
    }
    return { status: 'ready', records };
  } catch (error) {
    return { status: missing(error) ? 'missing' : 'unavailable' };
  }
}
