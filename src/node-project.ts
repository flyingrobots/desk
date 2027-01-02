import { admitRoom } from './room-ledger.js';
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, readdir, rename, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { isDeepStrictEqual, promisify } from 'node:util';
import { openEchoDraftEngine, tickPayload, type TickArtifactSink } from './echo-draft-engine.js';
import type { DraftChanged } from './desk-engine.js';
import {
  ProjectLifecycleError,
  type Change,
  type Collaboration,
  type CommittedWarpAttachment,
  type ProjectEchoLifecyclePort,
  type ProjectFile,
  type ProjectLifecycleState,
  type ProjectState,
  type ProjectTrace,
  type Revision,
  type Tick,
  type VerifiedEchoHead,
  type WarpAtomQuery,
  type WarpAttachmentRequest,
  type WarpClosureQuery,
  type WarpClosureResult,
  type WarpEdgeQuery,
  type WarpEdgeRow,
  type WarpProjectProjection,
  type WarpReadScope,
} from './project.js';
import { RustProjectHostClient, type ProjectHostOptions } from './project-echo-host.js';
import { object, TOOL_NAME } from './pure-tool-protocol.js';
import { evaluateFiles, filePublication, transaction, type FileArtifact, type ReplacementGrant, type Transaction } from './project-files.js';
import { GitContentStore } from './adapters/git-content-store.js';
import { CASKey, type ContentStore } from './ports/content-store.js';
import { prepareAttachments, restoreAttachments } from './project-content.js';

const gate = '77518ff6c4ed26619ac38147008511dcabe7dcec15b2e01680463df899e9e7e7';
const require = createRequire(import.meta.url);
const hash = (text: string) => createHash('sha256').update(text).digest('hex');

interface Event {
  project: string;
  previous: string;
  actor: string;
  change: Change | Transaction;
  invocation: string;
}
interface Entry { event: Event; admission: string; tick: Tick }

async function admit(kit: string | undefined, event: Event, owner: string) {
  if (!kit) throw new Error('Project changes require the Desk SDK.');
  const sdk = join(kit, 'sdk');
  const artifacts = await Promise.all(['executable-operation-package', 'verification-report'].map(
    async file => (await readFile(join(sdk, 'project', file + '.cbor'))).toString('hex')));
  const change = hash(JSON.stringify(event));
  const request = { actor: event.actor, owner, edit: event.change.action === 'edit', change };
  const child = promisify(execFile)(join(sdk, 'desk-pure-tool'), [], { timeout: 8000, env: {} });
  child.child.stdin?.on('error', () => { /* A failed evaluator cannot produce an accepted reply. */ });
  child.child.stdin?.end(['run-sdk', ...artifacts, gate, JSON.stringify(request), ''].join('\n'));
  const { stdout } = await child;
  const { result } = JSON.parse(stdout);
  if (result?.allowed !== true || result.change !== change) throw new Error('Echo refused project collaboration.');
  return gate;
}

// Version-one journal entries use the pinned Echo text atom. Each new segment
// starts with an event that names the previous segment's final commit.
function projectSegment() {
  const bindings: unknown = require('../target/desk-echo/index.cjs');
  if (!bindings || typeof bindings !== 'object' || !('PilotDraft' in bindings)
    || typeof bindings.PilotDraft !== 'function' || !('projectSegment' in bindings.PilotDraft)
    || typeof bindings.PilotDraft.projectSegment !== 'function') {
    throw new Error('Echo project segment bindings are unavailable.');
  }
  const segment: unknown = bindings.PilotDraft.projectSegment();
  if (!segment || typeof segment !== 'object' || !('commit' in segment) || typeof segment.commit !== 'function'
    || !('free' in segment) || typeof segment.free !== 'function') {
    throw new Error('Incompatible Echo project segment.');
  }
  const commit: (text: string) => unknown = segment.commit.bind(segment);
  const close: () => void = segment.free.bind(segment);
  return {
    close,
    commit(text: string) {
      return tickPayload.parse(commit(text));
    },
  };
}

function inspectionSession() {
  let reading: DraftChanged | undefined;
  let artifact: unknown;
  const engine = openEchoDraftEngine(require('../target/desk-echo/index.cjs'), 'normal', tick => { artifact = tick; }, true);
  engine.subscribeToDraft(next => { reading = next; });
  return {
    close: () => engine.dispose(),
    commit(text: string) {
      artifact = undefined;
      engine.dispatch({ type: 'draft.replace', basis: reading?.basis, text });
      const tick = tickPayload.parse(artifact);
      if (tick.commitId !== reading?.commitId || reading.text !== text) {
        throw new Error('Echo project inspection receipt and readback disagree.');
      }
      return tick;
    },
  };
}

// New file changes always arrive as compiled transactions. Only legacy ticks have loose source copies.
function projectEvent(state: ProjectState, event: Event): ProjectFile | undefined {
  const { actor, change } = event;
  const tick = state.ticks.length + 1;
  if (change.action === 'activity' || change.action === 'files') return undefined;
  const name = change.action === 'fork' ? change.target : change.name;
  if (!TOOL_NAME.test(name) && !(change.action === 'comment' && name.startsWith('/'))) throw new Error('Invalid project file name.');
  const current = state.files.find(file => file.name === name);
  const origin = 'revision' in change
    ? state.history.find(file => file.name === change.name && file.revision === change.revision) : undefined;
  if ('revision' in change && !origin) throw new Error('Unknown project revision.');
  if (change.action === 'comment' && origin) {
    if (!Number.isSafeInteger(change.line) || change.line < 1 || change.line > origin.source.split('\n').length
      || !change.text.trim() || change.text.length > 2000) throw new Error('Invalid comment or line number.');
    origin.comments.push({ author: actor, line: change.line, text: change.text });
    return undefined;
  }
  if (change.action === 'edit') {
    if (current !== origin) throw new Error('Stale revision. Read the latest file first.');
    if (current?.author !== actor) throw new Error('Only the author can edit this file.');
  } else if (current) throw new Error('Project file already exists. Edit your own revision or choose a new name.');
  const source = 'source' in change ? change.source : origin?.source;
  if (!source || Buffer.byteLength(source) > 66_000 || !source.isWellFormed()) throw new Error('Invalid or oversized source.');
  const file = { name, path: name + '.ambyte', source, tick, creator: actor, owner: actor, author: actor, comments: [], revision: (current?.revision ?? 0) + 1,
    ...(change.action === 'fork' ? { parent: { name: change.name, revision: change.revision } } : {}) };
  if (current) state.files[state.files.indexOf(current)] = file;
  else state.files.push(file);
  state.history.push(file);
  return file;
}

/** Follow only the selected branch, with an independent, disposable Echo cursor. */
export function inspectLineage(state: Pick<ProjectState, 'history' | 'ticks'>, revision: Revision): ProjectTrace {
  const key = (r: Revision) => JSON.stringify([r.name, r.revision]);
  const history = new Map(state.history.map(file => [key(file), file]));
  const chain: ProjectFile[] = [];
  let next: Revision | undefined = revision;
  while (next) {
    const file = history.get(key(next));
    if (!file || !history.delete(key(next))) throw new Error('Missing or cyclic project lineage.');
    chain.push(file);
    next = file.parent ?? (!file.attachment && file.revision > 1
      ? { name: file.name, revision: file.revision - 1 } : undefined);
  }
  const cut = state.ticks.at(-1)?.commitId;
  const view = inspectionSession();
  const label = (file: ProjectFile) => file.path + ' r' + file.revision;
  let position = 0;
  let current: ProjectTrace['current'] | undefined;
  function apply(command: 'open' | 'parent' | 'child' | 'flip' | 'close') {
    const index = position + (command === 'parent' ? 1 : command === 'child' ? -1 : 0);
    const file = chain[index];
    if (!file) return;
    const tick = state.ticks[file.tick - 1];
    if (!cut || !tick?.commitId || tick.posture !== 'committed') throw new Error('Missing project tick.');
    const { path, revision, author, owner, attachment } = file;
    const parent = chain[index + 1];
    const child = chain[index - 1];
    const bytes = Buffer.from(file.source);
    const content = CASKey.fromBytes(bytes);
    const previous = current?.presentation ?? 'bijou';
    const presentation = command === 'flip' ? (previous === 'bijou' ? 'native' : 'bijou') : previous;
    const receipt = view.commit(JSON.stringify({
      kind: 'project.inspect.v1', actor: 'human:local', command, cut, basis: current?.receipt,
      path, revision, commit: tick.commitId, key: content.encode(), presentation,
    }));
    position = index;
    current = {
      file: { path, revision, author, owner, tick: file.tick, ...(attachment && { attachment: { ...attachment } }) },
      tick: { ...tick }, content, bytes: bytes.length, presentation, receipt: receipt.commitId,
      ...(parent && { parent: label(parent) }), ...(child && { child: label(child) }),
    };
  }
  try { apply('open'); } catch (error) { view.close(); throw error; }
  return {
    get current() {
      if (!current) throw new Error('Inspector closed.');
      return current;
    },
    step(command) {
      if (!current) throw new Error('Inspector closed.');
      if (command !== 'parent' && command !== 'child' && command !== 'flip') throw new Error('Unknown inspector action.');
      apply(command);
    },
    close() {
      if (!current) return;
      try { apply('close'); } finally { current = undefined; view.close(); }
    },
  };
}

// Two sessions can briefly overlap while closing and reopening the same room.
// Serialize replay + publication per project directory, including the final
// speech receipt from a session whose UI has already closed.
const pendingProjects = new Map<string, Promise<void>>();

export class Project implements ProjectEchoLifecyclePort {
  constructor(
    private readonly root: string,
    private readonly kit: string | undefined,
    private readonly name = 'desk',
    private readonly emitTick?: TickArtifactSink,
    private readonly grant?: ReplacementGrant,
    private readonly content: ContentStore = new GitContentStore(root),
    options?: ProjectHostOptions,
  ) {
    this.echoHost = new RustProjectHostClient(this.root, this.name, options?.projectHostBin, () => {
      if (this.lifecycle.status === 'ready') {
        this.applyLifecycleState({ status: 'refused', error: {
          code: 'Refused', message: 'Desk Project host exited without releasing its verified session.',
        } });
      }
    });
  }

  private cached: ProjectState | undefined;
  private host: ReturnType<typeof projectSegment> | undefined;
  private readonly echoHost: RustProjectHostClient;
  private lifecycle: ProjectLifecycleState = { status: 'unopened' };

  lifecycleState(): ProjectLifecycleState {
    return structuredClone(this.lifecycle);
  }

  open(): Promise<VerifiedEchoHead> {
    return this.enqueueLifecycle(async () => {
      if (this.lifecycle.status === 'refused') {
        throw new ProjectLifecycleError('Refused', this.lifecycle.error.message);
      }
      return this.runEchoHost(async () => this.echoHost.open(state => this.applyLifecycleState(state)));
    });
  }

  verify(): Promise<VerifiedEchoHead> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      return this.runEchoHost(async () => this.echoHost.verify(state => this.applyLifecycleState(state)));
    });
  }

  recover(): Promise<VerifiedEchoHead> {
    return this.enqueueLifecycle(async () =>
      this.runEchoHost(async () => this.echoHost.recover(state => this.applyLifecycleState(state))),
    );
  }

  close(): Promise<void> {
    return this.enqueueLifecycle(async () => {
      await this.echoHost.close(state => this.applyLifecycleState(state));
    });
  }

  attachWarpRevision(request: WarpAttachmentRequest): Promise<CommittedWarpAttachment> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      const committed = await this.runEchoHost(async () =>
        this.echoHost.attachAgentRevision(request, state => this.applyLifecycleState(state)),
      );
      this.emitTick?.({
        commitId: committed.commitHash,
        stateRootBefore: committed.stateRootBefore,
        stateRootAfter: committed.stateRootAfter,
        worldlineTickAfter: String(committed.worldlineTick),
        posture: 'committed',
      });
      return committed;
    });
  }

  readWarpProjection(): Promise<WarpProjectProjection> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      const projection = await this.runEchoHost(async () =>
        this.echoHost.projection(state => this.applyLifecycleState(state)),
      );
      return structuredClone(projection);
    });
  }

  readWarpAtom(scope: WarpReadScope, query: WarpAtomQuery): Promise<Uint8Array> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      return this.runEchoHost(async () =>
        this.echoHost.readAtom(scope, query, state => this.applyLifecycleState(state)),
      );
    });
  }

  readWarpOutgoingEdges(scope: WarpReadScope, query: WarpEdgeQuery): Promise<readonly WarpEdgeRow[]> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      return this.runEchoHost(async () =>
        this.echoHost.outgoingEdges(scope, query, state => this.applyLifecycleState(state)),
      );
    });
  }

  readWarpClosure(scope: WarpReadScope, query: WarpClosureQuery): Promise<WarpClosureResult> {
    return this.enqueueLifecycle(async () => {
      this.requireReadyForEcho();
      return this.runEchoHost(async () =>
        this.echoHost.closure(scope, query, state => this.applyLifecycleState(state)),
      );
    });
  }

  read() { return this.enqueue(); }

  inspect(revision: Revision): ProjectTrace {
    this.assertNotRefused();
    const state = this.cached;
    if (!state) throw new Error('Refresh the project before inspecting.');
    return inspectLineage(state, revision);
  }
  async readAttachment(path: string, revision: number): Promise<string> {
    const [row] = await this.transact('human:local', [{ op: 'read', path, revision }]);
    const text = object(row)?.['text'];
    if (typeof text !== 'string') throw new Error('Echo did not return attachment text.');
    return text;
  }
  contribute(change: Collaboration) { return this.change('human:local', change); }
  change(actor: string, change: Change, invocation = '') { return this.enqueue({ actor, change, invocation }); }

  chatProjection(path: string): string {
    return hash(JSON.stringify([this.name, resolve(this.root), resolve(path)]));
  }

  async transact(actor: string, operations: unknown, invocation = '', artifact?: FileArtifact) {
    const input = structuredClone(operations);
    if (!Array.isArray(input)) throw new Error('Expected an array of std.files operations.');
    let output: unknown[] = [];
    await this.enqueue({ actor, invocation, change: {
      action: 'files', name: 'std-files', operations: input, delegated: [],
    } }, rows => { output = rows; }, artifact);
    return output;
  }

  private requireReadyForEcho(): void {
    switch (this.lifecycle.status) {
      case 'ready':
        return;
      case 'unopened':
        throw new ProjectLifecycleError(
          'NotReady',
          'Project Echo worldline is not open and verified. Call open() before reading or writing WARP state.',
        );
      case 'refused':
        throw new ProjectLifecycleError('Refused', this.lifecycle.error.message);
      default: {
        const exhaustive: never = this.lifecycle;
        throw new ProjectLifecycleError('Refused', `Unexpected lifecycle state: ${String(exhaustive)}`);
      }
    }
  }

  private applyLifecycleState(next: ProjectLifecycleState): void {
    // A failed recovery or closing an already refused handle cannot reopen legacy access.
    if (this.lifecycle.status === 'refused' && next.status === 'unopened') return;
    this.lifecycle = next;
    if (next.status === 'refused') {
      this.host?.close();
      this.host = undefined;
      this.cached = undefined;
    }
  }

  private async runEchoHost<T>(operation: () => Promise<T>): Promise<T> {
    try {
      return await operation();
    } catch (error) {
      if (error instanceof ProjectLifecycleError
          && (error.code === 'Refused' || error.code === 'ProtocolError' || error.code === 'HostIoError')) {
        this.applyLifecycleState({
          status: 'refused',
          error: { code: 'Refused', message: error.message },
        });
        if (error.code !== 'Refused') await this.echoHost.terminateProcess();
      }
      throw error;
    }
  }

  private enqueue(next?: Pick<Event, 'actor' | 'change' | 'invocation'>, receive?: (rows: unknown[]) => void, artifact?: FileArtifact) {
    return this.enqueueLifecycle(() => this.replay(next, receive, artifact));
  }

  private enqueueLifecycle<T>(operation: () => Promise<T>): Promise<T> {
    const path = resolve(this.root);
    const previous = pendingProjects.get(path) ?? Promise.resolve();
    const result = previous.then(operation);
    const release = () => {
      if (pendingProjects.get(path) === pending) pendingProjects.delete(path);
    };
    const pending = result.then(release, release);
    pendingProjects.set(path, pending);
    return result;
  }

  private assertNotRefused(): void {
    if (this.lifecycle.status === 'refused') {
      throw new ProjectLifecycleError('Refused', this.lifecycle.error.message);
    }
  }

  private async replay(next?: Pick<Event, 'actor' | 'change' | 'invocation'>, receive?: (rows: unknown[]) => void, artifact?: FileArtifact) {
    this.assertNotRefused();
    const state: ProjectState = this.cached ?? { name: this.name, files: [], history: [], ticks: [], activity: [] };
    try {
      await mkdir(this.root, { recursive: true, mode: 0o700 });
      const count = (await readdir(this.root)).filter(key => /^\d+$/u.test(key)).length;
      if (count < state.ticks.length) throw new Error('Project history shortened.');
      for (let index = state.ticks.length + 1; index <= count + (next ? 1 : 0); index++) {
        const folder = join(this.root, String(index));
        const stored: Entry | undefined = index <= count ? JSON.parse(await readFile(join(folder, 'tick.json'), 'utf8')) : undefined;
        const previous = state.ticks.at(-1)?.commitId ?? '';
        const event = stored?.event ?? (next && { project: this.name, previous, ...next });
        if (!event || event.project !== this.name || event.previous !== previous) throw new Error('Project causal chain mismatch.');
        const { actor, invocation } = event;
        if (!stored) {
          const requested = event.change;
          if (requested.action === 'files') {
            event.change = transaction(actor, requested.operations, invocation, state, this.grant);
          } else if (requested.action !== 'activity' && requested.action !== 'comment') {
            const path = state.files.find(f => f.name === requested.name)?.path ?? requested.name + '.ambyte';
            const operation = requested.action === 'fork'
              ? { op: 'fork', path, revision: requested.revision, destination: requested.name.startsWith('/') ? requested.target : requested.target + '.ambyte' }
              : requested.action === 'edit' ? { op: 'replace', path, revision: requested.revision, text: requested.source }
                : { op: 'create', path, text: requested.source };
            event.change = transaction(actor, [operation], invocation, state, this.grant);
          }
        }
        const { change } = event;
        const activityRule = change.action === 'activity' && change.room
          ? admitRoom(state, change.room, actor, invocation, stored?.admission === '') : '';
        const batch = change.action === 'files' && !stored
          ? await evaluateFiles(this.kit, state, change, actor, invocation, artifact) : undefined;
        const prepared = batch && prepareAttachments(batch.rows);
        if (prepared && change.action === 'files') {
          change.attachments = prepared.attachments;
          change.operations = change.operations.map(value => {
            const call = { ...object(value) };
            delete call['text'];
            return call;
          });
        }
        const owner = state.files.find(file => file.name === change.name)?.owner ?? actor;
        const admission = change.action === 'files' ? hash(JSON.stringify(event)) : change.action === 'activity'
          ? activityRule : stored ? stored.admission : await admit(this.kit, event, owner);
        if ((stored && stored.admission !== admission) || (change.action !== 'files' && change.action !== 'activity' && admission !== gate)) {
          throw new Error('Project lawpack mismatch.');
        }
        this.assertNotRefused();
        const file = projectEvent(state, event);
        if ((index - 1) % 128 === 0) {
          this.host?.close();
          this.host = undefined;
          this.host = projectSegment();
        }
        const tick = this.host?.commit(JSON.stringify({ event, admission }));
        if (!tick) throw new Error('Echo unavailable.');
        if (stored) {
          if (!isDeepStrictEqual(tick, stored.tick) || (file && await readFile(join(folder, file.name + '.ambyte'), 'utf8') !== file.source)) {
            throw new Error('Echo project replay mismatch.');
          }
          if (change.action === 'files') {
            const rows = await restoreAttachments(change.attachments ?? [], this.content);
            filePublication(state, rows, actor).publish(tick);
          }
        } else {
          // Echo has committed the exact references. Retain their bytes before
          // making the tick visible. A failed write leaves no published revision.
          batch?.publish(tick);
          await prepared?.retain(this.content);
          const stage = await mkdtemp(join(this.root, '.pending-'));
          try {
            await writeFile(join(stage, 'tick.json'), JSON.stringify({ event, admission, tick }), { mode: 0o600 });
            this.assertNotRefused();
            await rename(stage, folder);
            if (batch) receive?.(batch.references());
            this.emitTick?.(tick);
          } finally { await rm(stage, { recursive: true, force: true }); }
        }
        state.ticks.push(tick);
        const detail = change.action === 'activity' ? change.detail : change.action === 'files' ? 'std.files · ' + change.operations.length + ' operations' : change.action + ' ' + (file?.name ?? change.name) + '.ambyte';
        state.activity.push({
          actor, text: '#' + index + ' ' + detail + ' · ' + tick.commitId.slice(0, 10),
          ...(change.action === 'activity' && change.room ? { room: change.room } : {}),
        });
      }
      this.assertNotRefused();
      this.cached = state;
      return structuredClone(state);
    } catch (error) {
      this.host?.close();
      this.host = undefined;
      this.cached = undefined;
      throw error;
    }
  }
}
