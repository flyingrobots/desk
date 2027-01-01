import { workspaceShortcuts } from '../blocks/shortcuts.js';
import { button, component, input, key, label, moveBy, terminal, type Mount } from '../blocks/view.js';
import { clipToWidth, sanitizePlainTerminalText, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';
import type { Cmd, KeyMsg } from '@flyingrobots/bijou-tui';
import type { ProjectFile, ProjectPort, ProjectTrace } from '../project.js';
import { bindInspector, inspectorActions, lowerInspector } from './inspector.js';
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
  private trace: ProjectTrace | undefined;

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
    this.trace?.close();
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
    if (this.trace || (msg.key === 'g' && !buffer && this.target === undefined && file && this.project.inspect)) {
      this.notice = '';
      try {
        if (!this.trace && file) this.trace = this.project.inspect?.(file);
        else if (msg.key === 'escape' || msg.key === 'g' || msg.key === workspaceShortcuts.files.key) {
          this.trace?.close();
          this.trace = undefined;
        } else {
          const command = inspectorActions.find(a => a.keybindings?.includes(msg.key))?.command;
          if (command === 'inspect.parent') this.trace?.step('parent');
          if (command === 'inspect.child') this.trace?.step('child');
        }
      } catch {
        const failed = this.trace;
        this.trace = undefined;
        this.notice = 'Inspector unavailable.';
        try { failed?.close(); } catch { /* Already unavailable. */ }
      }
      return;
    }
    if (msg.key === workspaceShortcuts.files.key || (!buffer && msg.key === 'escape')) {
      if (this.target !== undefined) { this.target = undefined; return; }
      if (!buffer) return 'close';
      if (buffer.source() !== file?.source && !this.discard) {
        this.notice = `Unsaved changes · ${workspaceShortcuts.files.hint} again to discard · F10 to save`;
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
        if (file.owner !== 'human:local') { this.notice = `Read only · ${workspaceShortcuts.files.hint} then f to fork`; return; }
        const source = buffer.source();
        if (source === file.source) { this.notice = 'No changes'; return; }
        return this.task(async () => {
          const state = await this.project.contribute({ action: 'edit', name: file.name, revision: file.revision, source })
            .catch(async error => {
              const current = (await this.project.read()).files.find(entry => entry.path === file.path);
              if (current?.revision !== file.revision) {
                throw new Error(`Revision changed in Echo · draft retained · ${workspaceShortcuts.files.hint} to discard, then r to refresh`);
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

  draw(ctx: BijouContext, columns: number, rows: number, mount: Mount = terminal) {
    return editorBlock(mount, this, ctx, columns, rows);
  }

  render(m: Mount, ctx: BijouContext, columns: number, rows: number) {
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
    if (this.trace) {
      const surface = revisionBlock(m, this.trace.current, columns, rows);
      screen.blit(surface, 0, 0, 0, 0, Math.min(columns, surface.width), Math.min(rows, surface.height));
      paint(rows - 1, ' [ Older   ] Newer   Esc Files', true);
      return screen;
    }
    if (this.buffer && file) {
      paint(0, ' JIM  ·  ' + file.path + '  r' + file.revision + (owned ? '  ·  local draft' : '  ·  read only'), true);
      const buffer = this.buffer.view();
      screen.blit(buffer, 0, 1);
      if (m.node) {
        const editor = m.child('JimEditor');
        editor.describe({ role: 'panel', identity: file.path + '/' + file.revision });
        label(editor, [1, 0, columns - 25, 1], file.path + (owned ? '   ·   local draft' : '   ·   read only'), 'accent');
        editor.child('JimBuffer').image(buffer, [0, 1, columns, rows - 2]);
        button(editor, [columns - 11, 0, 10, 1], 'Files', 'jim.files', key(workspaceShortcuts.files.key));
        if (owned) button(editor, [columns - 22, 0, 10, 1], 'Save', 'jim.save', key('f10'));
      }
    } else {
      paint(0, ' PROJECT FILES  ·  Echo  ·  ' + this.files.length + ' attachments', true);
      const limit = Math.max(1, rows - 4);
      const start = Math.max(0, this.index - limit + 1);
      if (m.node) {
        const files = m.child('ProjectFiles');
        files.describe({ role: 'panel', identity: file ? file.path + '/' + file.revision : '' });
        label(files, [1, 0, columns - 30, 1.8], 'Project files   ·   Echo   ·   ' + this.files.length + (this.files.length === 1 ? ' attachment' : ' attachments'), 'accent', true);
        if (!this.files.length && !this.busy) label(files, [1, 2, columns - 2, 1.5], 'No attachments yet.');
        const disabled = this.busy || this.target !== undefined;
        this.files.slice(start, start + limit).forEach((entry, i) => {
          const delta = start + i - this.index;
          const title = entry.path + '    r' + entry.revision + '    ·    ' + entry.owner;
          button(files, [1, 2 + i, columns - 2, 1], title, 'file.' + (start + i),
            disabled ? [] : delta ? moveBy(delta) : [key('enter')], !delta);
        });
        if (this.target !== undefined) {
          const edit = files.child('ForkName');
          edit.describe({ role: 'card', box: [1, rows - 4, columns - 2, 3] });
          input(edit, [1, 0.5, columns - 26, 2], this.target + '▏', true);
          button(edit, [columns - 24, 0.5, 10, 2], 'Confirm', 'fork.confirm', this.target ? key('enter') : []);
          button(edit, [columns - 13, 0.5, 10, 2], 'Cancel', 'fork.cancel', key('escape'));
        } else {
          const actions = [
            ['Open Jim', 'enter', !!file], ['Graph', 'g', !!file && !!this.project.inspect],
            ['Fork', 'f', !!file], ['Refresh', 'r', true], ['Back', workspaceShortcuts.files.key, true],
          ] as const;
          actions.forEach(([name, shortcut, available], i) =>
            button(files, [1 + i * 12, rows - 2.7, 11, 1.55], name, 'files.' + shortcut,
              !disabled && available ? key(shortcut) : []));
        }
      }
      if (!this.files.length && !this.busy) paint(2, '   No attachments yet.');
      this.files.slice(start, start + limit).forEach((entry, i) => {
        const selected = start + i === this.index;
        paint(2 + i, (selected ? ' › ' : '   ') + entry.path + '   r' + entry.revision + '  ·  ' + entry.owner, selected);
      });
    }
    const hint = this.buffer ? `${workspaceShortcuts.files.hint} Files` + (owned ? '   F10 Save to Echo' : '   Fork to edit')
      : this.target !== undefined ? 'Fork to ' + this.target + (file?.name.startsWith('/') ? '▏' : '▏.ambyte') + '   Enter confirm'
        : '↑ ↓ Select   Enter Jim   ' + (this.project.inspect ? 'g Graph   ' : '') + `f Fork   r Refresh   ${workspaceShortcuts.files.hint} Back`;
    const status = this.busy ? 'Working…' : this.notice || hint;
    if (m.node) label(m, [1, rows - 1, columns - 2, 1], status, 'muted');
    paint(rows - 1, ' ' + status, true);
    return screen;
  }
}

const editorBlock = component('ProjectEditor', 'workspace', 'Select a revision, edit a buffer or inspect lineage.',
  (m, editor: ProjectEditor, ctx: BijouContext, columns: number, rows: number) => editor.render(m, ctx, columns, rows));

const revisionBlock = component('RevisionInspector', 'panel', 'Inspect a bound revision and move through its lineage.',
  (m, current: ProjectTrace['current'], columns: number, rows: number) => {
    const bound = bindInspector(current);
    if (m.node) {
      const w = Math.min(74, columns - 4);
      m.describe({ role: 'panel', box: [(columns - w) / 2, (rows - 20) / 2, w, 20], identity: current.receipt });
      button(m, [2, 1, 12, 1.8], 'Files', 'inspect.close', key('escape'));
      let y = 3.5;
      let x = 2;
      for (const node of bound.scene.nodes) {
        if (!node.text) continue;
        const text = node.text.kind === 'literal' ? node.text.value : node.text.fallback ?? '';
        const intent = bound.scene.actions.find(a => a.targetNodeId === node.id);
        const shortcut = intent?.keybindings?.[0];
        if (intent?.command && shortcut) {
          button(m, [x, 16.4, 12, 2], text, intent.command, bound.enabled.has(intent.command) ? key(shortcut) : []);
          x += 13;
        } else {
          const title = node.style?.fg?.token.endsWith('title') === true;
          label(m, [2, y, w - 4, title ? 2.2 : 1.65], text,
            node.style?.fg?.token.endsWith('accent') ? 'success' : 'normal', title);
          y += title ? 2.4 : 1.85;
        }
      }
    }
    return lowerInspector(bound).surface;
  });
