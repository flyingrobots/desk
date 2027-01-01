import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { createInterface, type Interface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import {
  ProjectLifecycleError,
  type CommittedWarpAttachment,
  type ProjectLifecycleErrorCode,
  type ProjectLifecycleState,
  type VerifiedEchoHead,
  type WarpAtomQuery,
  type WarpAttachmentOrigin,
  type WarpAttachmentRecord,
  type WarpAttachmentRequest,
  type WarpClosureQuery,
  type WarpClosureResult,
  type WarpEdgeQuery,
  type WarpEdgeRow,
  type WarpProjectProjection,
  type WarpReadScope,
  type WarpTickRecord,
} from './project.js';

export interface ProjectHostOptions {
  readonly projectHostBin?: string;
}

const VALID_ERROR_CODES: ReadonlyMap<string, ProjectLifecycleErrorCode> = new Map<string, ProjectLifecycleErrorCode>([
  ['NotReady', 'NotReady'],
  ['Refused', 'Refused'],
  ['WriterHeadBusy', 'WriterHeadBusy'],
  ['InvalidInput', 'InvalidInput'],
  ['InvalidAtom', 'InvalidAtom'],
  ['HostUnavailable', 'HostUnavailable'],
  ['HostIoError', 'HostIoError'],
  ['ProtocolError', 'ProtocolError'],
  ['FootprintLawViolation', 'FootprintLawViolation'],
  ['BudgetExceeded', 'BudgetExceeded'],
  ['UnreachableWarp', 'UnreachableWarp'],
  ['echo.warp@1.AtomMissing', 'echo.warp@1.AtomMissing'],
  ['echo.warp@1.AtomTypeMismatch', 'echo.warp@1.AtomTypeMismatch'],
  ['echo.warp@1.AtomRequired', 'echo.warp@1.AtomRequired'],
  ['echo.warp@1.AtomByteBoundExceeded', 'echo.warp@1.AtomByteBoundExceeded'],
  ['echo.warp@1.EdgeSourceMissing', 'echo.warp@1.EdgeSourceMissing'],
  ['echo.warp@1.EdgeBoundExceeded', 'echo.warp@1.EdgeBoundExceeded'],
  ['echo.warp@1.EdgeScanBoundExceeded', 'echo.warp@1.EdgeScanBoundExceeded'],
  ['echo.warp@1.ClosureStartMissing', 'echo.warp@1.ClosureStartMissing'],
  ['echo.warp@1.ClosureNodeBoundExceeded', 'echo.warp@1.ClosureNodeBoundExceeded'],
  ['echo.warp@1.ClosureDepthBoundExceeded', 'echo.warp@1.ClosureDepthBoundExceeded'],
  ['echo.warp@1.ClosureScanBoundExceeded', 'echo.warp@1.ClosureScanBoundExceeded'],
  ['echo.warp@1.ClosureWorkBoundExceeded', 'echo.warp@1.ClosureWorkBoundExceeded'],
  ['echo.warp@1.ClosureSelectorInsufficient', 'echo.warp@1.ClosureSelectorInsufficient'],
  ['echo.warp@1.ClosureStorageMalformed', 'echo.warp@1.ClosureStorageMalformed'],
  ['echo.warp.atom@1.AtomMissing', 'echo.warp.atom@1.AtomMissing'],
  ['echo.warp.atom@1.AtomTypeMismatch', 'echo.warp.atom@1.AtomTypeMismatch'],
  ['echo.warp.atom@1.AtomRequired', 'echo.warp.atom@1.AtomRequired'],
  ['echo.warp.atom@1.AtomByteBoundExceeded', 'echo.warp.atom@1.AtomByteBoundExceeded'],
  ['InvalidQuery', 'InvalidQuery'],
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function reqString(rec: Record<string, unknown>, key: string): string {
  const value = rec[key];
  if (typeof value !== 'string') {
    throw new ProjectLifecycleError('ProtocolError', `Expected string field '${key}' from desk-project-host.`);
  }
  return value;
}

function reqNumber(rec: Record<string, unknown>, key: string): number {
  const value = rec[key];
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) {
    throw new ProjectLifecycleError('ProtocolError', `Expected non-negative integer field '${key}' from desk-project-host.`);
  }
  return value;
}

function reqNullableString(rec: Record<string, unknown>, key: string): string | null {
  const value = rec[key];
  if (value === null || value === undefined) return null;
  if (typeof value !== 'string') {
    throw new ProjectLifecycleError('ProtocolError', `Expected nullable string field '${key}' from desk-project-host.`);
  }
  return value;
}

function parseErrorCode(raw: string): ProjectLifecycleErrorCode {
  return VALID_ERROR_CODES.get(raw) ?? 'ProtocolError';
}

function parseHead(raw: unknown): VerifiedEchoHead {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid verified head payload from desk-project-host.');
  }
  return {
    project: reqString(raw, 'project'),
    warpId: reqString(raw, 'warp_id'),
    worldlineId: reqString(raw, 'worldline_id'),
    rootNodeId: reqString(raw, 'root_node_id'),
    worldlineTick: reqNumber(raw, 'worldline_tick'),
    stateRoot: reqString(raw, 'state_root'),
    commitHash: reqNullableString(raw, 'commit_hash'),
    attachmentCount: reqNumber(raw, 'attachment_count'),
  };
}

function parseLifecycleState(raw: unknown): ProjectLifecycleState {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid lifecycle state payload from desk-project-host.');
  }
  const status = reqString(raw, 'status');
  if (status === 'unopened') return { status: 'unopened' };
  if (status === 'ready') return { status: 'ready', head: parseHead(raw['head']) };
  if (status === 'refused') {
    return {
      status: 'refused',
      error: {
        code: 'Refused',
        message: `${reqString(raw, 'code')}: ${reqString(raw, 'message')}`,
      },
    };
  }
  throw new ProjectLifecycleError('ProtocolError', `Unknown lifecycle status '${status}' from desk-project-host.`);
}

function parseOrigin(raw: unknown): WarpAttachmentOrigin {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid attachment origin payload from desk-project-host.');
  }
  const kind = reqString(raw, 'kind');
  if (kind === 'agent_produced') {
    return { kind: 'agent_produced', author: reqString(raw, 'author') };
  }
  if (kind === 'read_only_disk_projection') {
    return { kind: 'read_only_disk_projection', sourceDigest: reqString(raw, 'source_digest') };
  }
  throw new ProjectLifecycleError('ProtocolError', `Unknown attachment origin '${kind}' from desk-project-host.`);
}

function parseAttachment(raw: unknown): WarpAttachmentRecord {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid attachment payload from desk-project-host.');
  }
  return {
    revisionNodeId: reqString(raw, 'revision_node_id'),
    metaNodeId: reqString(raw, 'meta_node_id'),
    payloadNodeId: reqString(raw, 'payload_node_id'),
    path: reqString(raw, 'path'),
    revision: reqNumber(raw, 'revision'),
    mediaType: reqString(raw, 'media_type'),
    origin: parseOrigin(raw['origin']),
    payloadAtomType: reqString(raw, 'payload_atom_type'),
    byteLength: reqNumber(raw, 'byte_length'),
    payloadDigest: reqString(raw, 'payload_digest'),
    parentNodeId: reqNullableString(raw, 'parent_node_id'),
  };
}

function parseTick(raw: unknown): WarpTickRecord {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid tick payload from desk-project-host.');
  }
  return {
    worldlineTick: reqNumber(raw, 'worldline_tick'),
    commitHash: reqString(raw, 'commit_hash'),
    stateRootBefore: reqString(raw, 'state_root_before'),
    stateRootAfter: reqString(raw, 'state_root_after'),
    patchDigest: reqString(raw, 'patch_digest'),
  };
}

function parseProjection(raw: unknown): WarpProjectProjection {
  if (!isRecord(raw) || !Array.isArray(raw['attachments']) || !Array.isArray(raw['ticks'])) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid projection payload from desk-project-host.');
  }
  return {
    head: parseHead(raw['head']),
    attachments: raw['attachments'].map(parseAttachment),
    ticks: raw['ticks'].map(parseTick),
  };
}

function parseCommitted(raw: unknown): CommittedWarpAttachment {
  if (!isRecord(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid committed attachment payload from desk-project-host.');
  }
  return {
    revisionNodeId: reqString(raw, 'revision_node_id'),
    metaNodeId: reqString(raw, 'meta_node_id'),
    payloadNodeId: reqString(raw, 'payload_node_id'),
    worldlineTick: reqNumber(raw, 'worldline_tick'),
    stateRootBefore: reqString(raw, 'state_root_before'),
    stateRootAfter: reqString(raw, 'state_root_after'),
    commitHash: reqString(raw, 'commit_hash'),
    patchDigest: reqString(raw, 'patch_digest'),
    receiptContentDigest: reqString(raw, 'receipt_content_digest'),
  };
}

function parseEdges(raw: unknown): readonly WarpEdgeRow[] {
  if (!Array.isArray(raw)) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid edges payload from desk-project-host.');
  }
  return raw.map(entry => {
    if (!isRecord(entry)) {
      throw new ProjectLifecycleError('ProtocolError', 'Invalid edge row from desk-project-host.');
    }
    return {
      edgeId: reqString(entry, 'edge_id'),
      toId: reqString(entry, 'to_id'),
    };
  });
}

function parseClosure(raw: unknown): WarpClosureResult {
  if (!isRecord(raw) || !Array.isArray(raw['nodes']) || !Array.isArray(raw['edges']) || !Array.isArray(raw['occurrences'])) {
    throw new ProjectLifecycleError('ProtocolError', 'Invalid closure payload from desk-project-host.');
  }
  return {
    nodes: raw['nodes'].map(node => {
      if (!isRecord(node)) throw new ProjectLifecycleError('ProtocolError', 'Invalid closure node row.');
      return {
        nodeId: reqString(node, 'node_id'),
        nodeType: reqString(node, 'node_type'),
        atomType: reqString(node, 'atom_type'),
        atomBytesHex: reqString(node, 'atom_bytes_hex'),
      };
    }),
    edges: raw['edges'].map(edge => {
      if (!isRecord(edge)) throw new ProjectLifecycleError('ProtocolError', 'Invalid closure edge row.');
      return {
        from: reqNumber(edge, 'from'),
        slot: reqNumber(edge, 'slot'),
        edgeId: reqString(edge, 'edge_id'),
        node: reqNumber(edge, 'node'),
      };
    }),
    occurrences: raw['occurrences'].map(occ => {
      if (!isRecord(occ)) throw new ProjectLifecycleError('ProtocolError', 'Invalid closure occurrence row.');
      return {
        node: reqNumber(occ, 'node'),
        depth: reqNumber(occ, 'depth'),
      };
    }),
  };
}

function encodeScope(scope: WarpReadScope) {
  return {
    allowed_node_ids: [...scope.allowedNodeIds],
    allowed_node_types: [...scope.allowedNodeTypes],
    allowed_edge_types: [...scope.allowedEdgeTypes],
    allowed_atom_types: [...scope.allowedAtomTypes],
  };
}

export function resolveProjectHostBinary(explicitPath?: string): string {
  if (explicitPath) {
    if (existsSync(explicitPath)) return explicitPath;
    throw new ProjectLifecycleError('HostUnavailable', `Configured desk-project-host binary does not exist: ${explicitPath}`);
  }
  const envBin = process.env['DESK_PROJECT_HOST_BIN'];
  if (envBin && envBin.trim() !== '') {
    if (existsSync(envBin)) return envBin;
    throw new ProjectLifecycleError('HostUnavailable', `DESK_PROJECT_HOST_BIN does not exist: ${envBin}`);
  }
  const repoRoot = fileURLToPath(new URL('..', import.meta.url));
  const configured = process.env['CARGO_TARGET_DIR'];
  const dir = configured ? resolve(configured) : resolve(repoRoot, 'rust/project-host/target');
  const candidates = ['debug', 'release']
    .map(mode => resolve(dir, mode, 'desk-project-host'))
    .filter(path => existsSync(path))
    .sort((left, right) => statSync(right).mtimeMs - statSync(left).mtimeMs);
  if (candidates[0]) return candidates[0];
  throw new ProjectLifecycleError(
    'HostUnavailable',
    'desk-project-host native binary not found. Build rust/project-host before opening Echo Project lifecycle.',
  );
}

export interface HostCallOutcome<T> {
  readonly value: T;
  readonly state: ProjectLifecycleState;
}

export class RustProjectHostClient {
  private child: ChildProcessWithoutNullStreams | undefined;
  private lines: Interface | undefined;
  private pending: {
    resolve: (line: string) => void;
    reject: (error: Error) => void;
  } | undefined;
  private stderrChunks: string[] = [];

  constructor(
    private readonly root: string,
    private readonly projectName: string,
    private readonly explicitBinary?: string,
    private readonly onUnexpectedExit?: () => void,
  ) {}

  private ensureSpawned(): ChildProcessWithoutNullStreams {
    if (this.child && this.child.exitCode === null && !this.child.killed) {
      return this.child;
    }
    const bin = resolveProjectHostBinary(this.explicitBinary);
    this.stderrChunks = [];
    const child = spawn(bin, [this.root, this.projectName], {
      stdio: ['pipe', 'pipe', 'pipe'],
      env: {},
    });
    const rl = createInterface({ input: child.stdout, crlfDelay: Infinity });
    rl.on('line', line => {
      if (this.child !== child) return;
      const waiting = this.pending;
      this.pending = undefined;
      waiting?.resolve(line);
    });
    child.stderr.on('data', (chunk: Buffer) => {
      if (this.stderrChunks.length < 16) {
        this.stderrChunks.push(chunk.toString('utf8').slice(0, 512));
      }
    });
    child.on('error', err => {
      if (this.child !== child) return;
      this.onUnexpectedExit?.();
      const waiting = this.pending;
      this.pending = undefined;
      this.cleanup();
      waiting?.reject(new ProjectLifecycleError('HostUnavailable', `Failed to spawn desk-project-host: ${err.message}`));
    });
    child.on('exit', () => {
      if (this.child === child) this.onUnexpectedExit?.();
    });
    child.on('close', (code, signal) => {
      if (this.child !== child) return;
      this.onUnexpectedExit?.();
      const waiting = this.pending;
      this.pending = undefined;
      const detail = this.stderrChunks.join('').trim();
      this.cleanup();
      if (waiting) {
        waiting.reject(
          new ProjectLifecycleError(
            'Refused',
            `desk-project-host exited unexpectedly (code=${String(code)}, signal=${String(signal)})${detail ? `: ${detail}` : ''}`,
          ),
        );
      }
    });
    child.stdin.on('error', () => {
      // Closed stdin errors are surfaced through the child close/error handlers.
    });
    this.child = child;
    this.lines = rl;
    return child;
  }

  private cleanup(): void {
    this.lines?.close();
    this.lines = undefined;
    this.child = undefined;
  }

  async send(
    command: Record<string, unknown>,
    onStateUpdate: (state: ProjectLifecycleState) => void,
  ): Promise<Record<string, unknown>> {
    if (this.pending) {
      throw new ProjectLifecycleError('ProtocolError', 'Concurrent IPC request on single desk-project-host client.');
    }
    const child = this.ensureSpawned();
    const rawLine = await new Promise<string>((resolvePromise, rejectPromise) => {
      this.pending = { resolve: resolvePromise, reject: rejectPromise };
      child.stdin.write(`${JSON.stringify(command)}\n`, err => {
        if (err && this.pending) {
          const waiting = this.pending;
          this.pending = undefined;
          waiting.reject(new ProjectLifecycleError('HostIoError', `Failed writing to desk-project-host: ${err.message}`));
        }
      });
    });

    let parsed: unknown;
    try {
      parsed = JSON.parse(rawLine);
    } catch (err) {
      throw new ProjectLifecycleError(
        'ProtocolError',
        `Malformed JSON reply from desk-project-host: ${err instanceof Error ? err.message : String(err)}`,
      );
    }
    if (!isRecord(parsed) || typeof parsed['ok'] !== 'boolean') {
      throw new ProjectLifecycleError('ProtocolError', 'Missing boolean ok field from desk-project-host.');
    }

    const nextState = parseLifecycleState(parsed['state']);
    onStateUpdate(nextState);

    if (!parsed['ok']) {
      const code = parseErrorCode(reqString(parsed, 'code'));
      const message = reqString(parsed, 'message');
      if (nextState.status === 'unopened') {
        await this.terminateProcess();
      }
      throw new ProjectLifecycleError(code, message);
    }
    return parsed;
  }

  async terminateProcess(): Promise<void> {
    const proc = this.child;
    this.cleanup();
    if (proc && proc.exitCode === null && !proc.killed) {
      await new Promise<void>(resolveClose => {
        const timer = setTimeout(() => {
          proc.kill('SIGKILL');
          resolveClose();
        }, 2000);
        proc.once('close', () => {
          clearTimeout(timer);
          resolveClose();
        });
        proc.stdin.end();
      });
    }
  }

  async open(onStateUpdate: (state: ProjectLifecycleState) => void): Promise<VerifiedEchoHead> {
    const reply = await this.send({ op: 'open' }, onStateUpdate);
    return parseHead(reply['head']);
  }

  async verify(onStateUpdate: (state: ProjectLifecycleState) => void): Promise<VerifiedEchoHead> {
    const reply = await this.send({ op: 'verify' }, onStateUpdate);
    return parseHead(reply['head']);
  }

  async recover(onStateUpdate: (state: ProjectLifecycleState) => void): Promise<VerifiedEchoHead> {
    const reply = await this.send({ op: 'recover' }, onStateUpdate);
    return parseHead(reply['head']);
  }

  async projection(onStateUpdate: (state: ProjectLifecycleState) => void): Promise<WarpProjectProjection> {
    const reply = await this.send({ op: 'projection' }, onStateUpdate);
    return parseProjection(reply['projection']);
  }

  async attachAgentRevision(
    request: WarpAttachmentRequest,
    onStateUpdate: (state: ProjectLifecycleState) => void,
  ): Promise<CommittedWarpAttachment> {
    const payloadBytes = typeof request.payload === 'string'
      ? Buffer.from(request.payload, 'utf8')
      : Buffer.from(request.payload);
    const reply = await this.send({
      op: 'attach_agent_revision',
      path: request.path,
      revision: request.revision,
      author: request.author,
      media_type: request.mediaType,
      payload_atom_kind: request.payloadAtomKind ?? 'raw',
      payload_hex: payloadBytes.toString('hex'),
      parent_node_id: request.parentNodeId ?? null,
    }, onStateUpdate);
    return parseCommitted(reply['committed']);
  }

  async readAtom(
    scope: WarpReadScope,
    query: WarpAtomQuery,
    onStateUpdate: (state: ProjectLifecycleState) => void,
  ): Promise<Uint8Array> {
    const reply = await this.send({
      op: 'read_atom',
      scope: encodeScope(scope),
      warp_id: query.warpId,
      node_id: query.nodeId,
      type_id: query.typeId,
    }, onStateUpdate);
    return new Uint8Array(Buffer.from(reqString(reply, 'atom_bytes_hex'), 'hex'));
  }

  async outgoingEdges(
    scope: WarpReadScope,
    query: WarpEdgeQuery,
    onStateUpdate: (state: ProjectLifecycleState) => void,
  ): Promise<readonly WarpEdgeRow[]> {
    const reply = await this.send({
      op: 'outgoing_edges',
      scope: encodeScope(scope),
      warp_id: query.warpId,
      node_id: query.nodeId,
      edge_type: query.edgeType,
    }, onStateUpdate);
    return parseEdges(reply['edges']);
  }

  async closure(
    scope: WarpReadScope,
    query: WarpClosureQuery,
    onStateUpdate: (state: ProjectLifecycleState) => void,
  ): Promise<WarpClosureResult> {
    const reply = await this.send({
      op: 'closure',
      scope: encodeScope(scope),
      warp_id: query.warpId,
      node_id: query.nodeId,
      edge_types: [...query.edgeTypes],
      max_nodes: query.maxNodes,
      max_depth: query.maxDepth,
      guide: {
        a: query.guide.a,
        b: query.guide.b,
        follow_a: query.guide.followA,
        follow_b: query.guide.followB,
        reach: query.guide.reach,
      },
    }, onStateUpdate);
    return parseClosure(reply['closure']);
  }

  async close(onStateUpdate: (state: ProjectLifecycleState) => void): Promise<void> {
    const child = this.child;
    if (!child) {
      onStateUpdate({ status: 'unopened' });
      return;
    }
    try {
      if (child.exitCode === null && !child.killed) {
        await this.send({ op: 'close' }, onStateUpdate);
      }
    } catch {
      // Best-effort graceful close before shutting down child process.
    } finally {
      await this.terminateProcess();
      onStateUpdate({ status: 'unopened' });
    }
  }
}
