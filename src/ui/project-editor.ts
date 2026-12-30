import { clipToWidth, sanitizePlainTerminalText, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { Cmd, KeyMsg } from '@flyingrobots/bijou-tui';
import type { ProjectFile, ProjectPort } from '../project.js';
import { createWorkspaceSurface } from './bijou-workspace.js';

interface BufferSession {
  dispatch(event: object): void;
  pulse(dt: number): void;
  view(): Surface;
  source(): string;
  dispose(): void;
}
export type OpenEditor = (file: ProjectFile, columns: number, rows: number,
  invalidate: (error?: string) => void) => Promise<BufferSession>;
export type EditorEvent = { type: 'jim.changed' };

export class ProjectEditor {
  private files: ProjectFile[] = [];
  private index = 0;
  private buffer: BufferSession | undefined;
  private size: { columns: number; rows: number } | undefined;
  private notice = '';
  private busy = false;
  private discard = false;
  private target: string | undefined;
  private closed = false;

  constructor(private project: ProjectPort, private open: OpenEditor) {}

  private task(operation: (refresh: (error?: string) => void) => Promise<void>): Cmd<EditorEvent> {
    this.busy = true;
    this.notice = '';
    return async emit => {
      try {
        await operation(error => {
          if (this.closed) return;
          if (error) this.notice = error;
          emit({ type: 'jim.changed' });
        });
      } catch (error) {
        this.notice = error instanceof Error ? error.message : 'Project operation failed.';
      } finally {
        this.busy = false;
      }
      return { type: 'jim.changed' };
    };
  }

  load() {
    return this.task(async () => {
      this.files = (await this.project.read()).files;
      this.index = 0;
    });
  }

  dispose() {
    this.closed = true;
    this.buffer?.dispose();
  }

  pasteNotice() { this.notice = 'Bracketed paste is unavailable in this Jim view.'; }
  pulse(dt: number) { this.buffer?.pulse(dt); }
  resize(columns: number, rows: number) {
    this.size = { columns, rows };
    this.buffer?.dispatch({ type: 'resize', columns, rows: Math.max(1, rows - 2) });
  }

  key(msg: KeyMsg, columns: number, rows: number): Cmd<EditorEvent> | 'close' | undefined {
    if (this.busy) return;
    const file = this.files[this.index];
    const buffer = this.buffer;
    if (msg.key === 'f9' || (!buffer && msg.key === 'escape')) {
      if (this.target !== undefined) { this.target = undefined; return; }
      if (!buffer) return 'close';
      if (buffer.source() !== file?.source && !this.discard) {
        this.notice = 'Unsaved changes · F9 again to discard · F10 to save';
        this.discard = true;
        return;
      }
      buffer.dispose();
      this.buffer = undefined;
      this.notice = '';
      this.discard = false;
      return;
    }
    this.notice = '';
    this.discard = false;
    if (buffer && file) {
      if (msg.key === 'f10' || (msg.ctrl && msg.key === 's')) {
        if (file.owner !== 'human:local') { this.notice = 'Read only · F9 then f to fork'; return; }
        const source = buffer.source();
        if (source === file.source) { this.notice = 'No changes'; return; }
        return this.task(async () => {
          const state = await this.project.contribute({ action: 'edit', name: file.name, revision: file.revision, source })
            .catch(async error => {
              const current = (await this.project.read()).files.find(entry => entry.path === file.path);
              if (current?.revision !== file.revision) {
                throw new Error('Revision changed in Echo · draft retained · F9 to discard, then r to refresh');
              }
              throw error;
            });
          this.files = state.files;
          this.index = Math.max(0, this.files.findIndex(f => f.path === file.path));
          buffer.dispose();
          this.buffer = undefined;
          this.notice = 'Saved ' + file.path + ' through Echo';
        });
      }
      buffer.dispatch(msg.key === 'space' ? { ...msg, key: ' ' } : msg);
      return;
    }
    if (this.target !== undefined && file) {
      const target = this.target;
      if (msg.key === 'backspace') this.target = target.slice(0, -1);
      else if (msg.key === 'enter' && target) {
        return this.task(async () => {
          const state = await this.project.contribute({ action: 'fork', name: file.name, revision: file.revision, target });
          const path = file.name.startsWith('/') ? target : target + '.ambyte';
          this.files = state.files;
          this.index = Math.max(0, this.files.findIndex(f => f.path === path));
          this.target = undefined;
        });
      } else if (!msg.ctrl && !msg.alt && /^[a-zA-Z0-9_./-]$/u.test(msg.key)) this.target += msg.key;
      return;
    }
    if (msg.key === 'r') return this.load();
    if (!file) return;
    if (msg.key === 'f') this.target = '';
    if (msg.key === 'down' || msg.key === 'j') this.index = Math.min(this.files.length - 1, this.index + 1);
    if (msg.key === 'up' || msg.key === 'k') this.index = Math.max(0, this.index - 1);
    if (msg.key === 'enter') {
      if (columns < 40 || rows < 18) { this.notice = 'Jim needs at least 40 × 18 cells'; return; }
      this.size = { columns, rows };
      return this.task(async refresh => {
        const source = await this.project.readAttachment(file.path, file.revision);
        if (this.closed) return;
        const current = this.size ?? { columns, rows };
        const openedRows = Math.max(1, current.rows - 2);
        const session = await this.open({ ...file, source }, current.columns, openedRows, refresh);
        if (this.closed) { session.dispose(); return; }
        this.buffer = session;
        const latest = this.size;
        if (latest !== undefined && (latest.columns !== current.columns || Math.max(1, latest.rows - 2) !== openedRows)) {
          session.dispatch({ type: 'resize', columns: latest.columns, rows: Math.max(1, latest.rows - 2) });
        }
      });
    }
    return;
  }

  draw(ctx: BijouContext, columns: number, rows: number) {
    const screen = createWorkspaceSurface(ctx, columns, rows);
    const panel = ctx.surface('secondary');
    const accent = ctx.semantic('accent').hex;
    const paint = (y: number, text: string, selected = false) => {
      if (y < 0 || y >= rows || columns < 1) return;
      const line = stringToSurface(clipToWidth(sanitizePlainTerminalText(text), columns), columns, 1);
      line.fill({ char: ' ', fg: selected ? accent : panel.hex, bg: selected ? panel.bg : ctx.surface('primary').bg },
        0, 0, columns, 1, { fg: true, bg: true });
      screen.blit(line, 0, y);
    };
    const file = this.files[this.index];
    const owned = file?.owner === 'human:local';
    if (this.buffer && file) {
      paint(0, ' JIM  ·  ' + file.path + '  r' + file.revision + (owned ? '  ·  local draft' : '  ·  read only'), true);
      screen.blit(this.buffer.view(), 0, 1);
    } else {
      paint(0, ' PROJECT FILES  ·  Echo  ·  ' + this.files.length + ' attachments', true);
      const limit = Math.max(1, rows - 4);
      const start = Math.max(0, this.index - limit + 1);
      if (!this.files.length && !this.busy) paint(2, '   No attachments yet.');
      this.files.slice(start, start + limit).forEach((entry, i) => {
        const selected = start + i === this.index;
        paint(2 + i, (selected ? ' › ' : '   ') + entry.path + '   r' + entry.revision + '  ·  ' + entry.owner, selected);
      });
    }
    const hint = this.buffer ? 'F9 Files' + (owned ? '   F10 Save to Echo' : '   Fork to edit')
      : this.target !== undefined ? 'Fork to ' + this.target + (file?.name.startsWith('/') ? '▏' : '▏.ambyte') + '   Enter confirm'
        : '↑ ↓ Select   Enter Jim   f Fork   r Refresh   F9 Back';
    paint(rows - 1, ' ' + (this.busy ? 'Working…' : this.notice || hint), true);
    return screen;
  }
}
