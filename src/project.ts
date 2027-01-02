import type { RoomRecord } from './room-ledger.js';
import type { CASKey } from './ports/content-store.js';

export type Revision = { name: string; revision: number };
export type Collaboration = Revision & (
  | { action: 'fork'; target: string }
  | { action: 'edit'; source: string }
  | { action: 'comment'; line: number; text: string }
);
export type Change = Collaboration | { action: 'create'; name: string; source: string }
  | { action: 'activity'; name: string; detail: string; room?: RoomRecord };
export interface ProjectFile extends Revision {
  path: string;
  creator: string;
  owner: string;
  attachment?: { patch: string; node: string; commit: string; parent: string | null; parentNode: string | null };
  author: string;
  source: string;
  tick: number;
  parent?: Revision;
  comments: { line: number; text: string; author: string }[];
}
export interface Tick {
  commitId: string;
  stateRootBefore: string;
  stateRootAfter: string;
  worldlineTickAfter: string;
  posture: string;
}
export interface ProjectState {
  name: string;
  files: ProjectFile[];
  history: ProjectFile[];
  ticks: Tick[];
  activity: { actor: string; text: string; room?: RoomRecord }[];
  /** Disposable session lookup, derived from the verified activity/tick pairs. */
  roomBindings?: Map<string, number>;
}
export interface ProjectPort {
  read(): Promise<ProjectState>;
  readAttachment(path: string, revision: number): Promise<string>;
  contribute(change: Collaboration): Promise<ProjectState>;
  inspect?(revision: Revision): ProjectTrace;
}

/** Read-only projection. No source text or backend locators cross this boundary. */
export interface ProjectTrace {
  readonly current: {
    readonly presentation: 'bijou' | 'native';
    readonly receipt: string;
    readonly file: Pick<ProjectFile, 'path' | 'revision' | 'author' | 'owner' | 'tick' | 'attachment'>;
    readonly content: CASKey;
    readonly bytes: number;
    readonly tick: Tick;
    readonly parent?: string;
    readonly child?: string;
  };
  step(direction: 'parent' | 'child' | 'flip'): void;
  close(): void;
}

export type ProjectLifecycleErrorCode =
  | 'NotReady'
  | 'Refused'
  | 'WriterHeadBusy'
  | 'InvalidInput'
  | 'InvalidAtom'
  | 'HostUnavailable'
  | 'HostIoError'
  | 'ProtocolError'
  | 'FootprintLawViolation'
  | 'BudgetExceeded'
  | 'UnreachableWarp'
  | 'echo.warp@1.AtomMissing'
  | 'echo.warp@1.AtomTypeMismatch'
  | 'echo.warp@1.AtomRequired'
  | 'echo.warp@1.AtomByteBoundExceeded'
  | 'echo.warp@1.EdgeSourceMissing'
  | 'echo.warp@1.EdgeBoundExceeded'
  | 'echo.warp@1.EdgeScanBoundExceeded'
  | 'echo.warp@1.ClosureStartMissing'
  | 'echo.warp@1.ClosureNodeBoundExceeded'
  | 'echo.warp@1.ClosureDepthBoundExceeded'
  | 'echo.warp@1.ClosureScanBoundExceeded'
  | 'echo.warp@1.ClosureWorkBoundExceeded'
  | 'echo.warp@1.ClosureSelectorInsufficient'
  | 'echo.warp@1.ClosureStorageMalformed'
  | 'echo.warp.atom@1.AtomMissing'
  | 'echo.warp.atom@1.AtomTypeMismatch'
  | 'echo.warp.atom@1.AtomRequired'
  | 'echo.warp.atom@1.AtomByteBoundExceeded'
  | 'InvalidQuery';

export interface ProjectLifecycleErrorInfo {
  readonly code: ProjectLifecycleErrorCode;
  readonly message: string;
}

export class ProjectLifecycleError extends Error {
  readonly code: ProjectLifecycleErrorCode;

  constructor(code: ProjectLifecycleErrorCode, message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = 'ProjectLifecycleError';
    this.code = code;
  }
}

export interface VerifiedEchoHead {
  readonly project: string;
  readonly warpId: string;
  readonly worldlineId: string;
  readonly rootNodeId: string;
  readonly worldlineTick: number;
  readonly stateRoot: string;
  readonly commitHash: string | null;
  readonly attachmentCount: number;
}

export type ProjectLifecycleState =
  | { readonly status: 'unopened' }
  | { readonly status: 'ready'; readonly head: VerifiedEchoHead }
  | { readonly status: 'refused'; readonly error: ProjectLifecycleErrorInfo };

export type WarpPayloadAtomKind = 'raw' | 'cbor';

export interface WarpAttachmentRequest {
  readonly path: string;
  readonly revision: number;
  readonly author: string;
  readonly mediaType: string;
  readonly payloadAtomKind?: WarpPayloadAtomKind;
  readonly payload: Uint8Array | string;
  readonly parentNodeId?: string | null;
}

export interface CommittedWarpAttachment {
  readonly revisionNodeId: string;
  readonly metaNodeId: string;
  readonly payloadNodeId: string;
  readonly worldlineTick: number;
  readonly stateRootBefore: string;
  readonly stateRootAfter: string;
  readonly commitHash: string;
  readonly patchDigest: string;
  readonly receiptContentDigest: string;
}

export type WarpAttachmentOrigin =
  | { readonly kind: 'agent_produced'; readonly author: string }
  | { readonly kind: 'read_only_disk_projection'; readonly sourceDigest: string };

export interface WarpAttachmentRecord {
  readonly revisionNodeId: string;
  readonly metaNodeId: string;
  readonly payloadNodeId: string;
  readonly path: string;
  readonly revision: number;
  readonly mediaType: string;
  readonly origin: WarpAttachmentOrigin;
  readonly payloadAtomType: string;
  readonly byteLength: number;
  readonly payloadDigest: string;
  readonly parentNodeId: string | null;
}

export interface WarpTickRecord {
  readonly worldlineTick: number;
  readonly commitHash: string;
  readonly stateRootBefore: string;
  readonly stateRootAfter: string;
  readonly patchDigest: string;
}

export interface WarpProjectProjection {
  readonly head: VerifiedEchoHead;
  readonly attachments: readonly WarpAttachmentRecord[];
  readonly ticks: readonly WarpTickRecord[];
}

export interface WarpReadScope {
  readonly allowedNodeIds: readonly string[];
  readonly allowedNodeTypes: readonly string[];
  readonly allowedEdgeTypes: readonly string[];
  readonly allowedAtomTypes: readonly string[];
}

export interface WarpAtomQuery {
  readonly warpId: string;
  readonly nodeId: string;
  readonly typeId: string;
}

export interface WarpEdgeQuery {
  readonly warpId: string;
  readonly nodeId: string;
  readonly edgeType: string;
}

export interface WarpEdgeRow {
  readonly edgeId: string;
  readonly toId: string;
}

export interface WarpClosureGuide {
  readonly a: number;
  readonly b: number;
  readonly followA: boolean;
  readonly followB: boolean;
  readonly reach: number;
}

export interface WarpClosureQuery {
  readonly warpId: string;
  readonly nodeId: string;
  readonly edgeTypes: readonly string[];
  readonly maxNodes: number;
  readonly maxDepth: number;
  readonly guide: WarpClosureGuide;
}

export interface WarpClosureNodeRow {
  readonly nodeId: string;
  readonly nodeType: string;
  readonly atomType: string;
  readonly atomBytesHex: string;
}

export interface WarpClosureEdgeRow {
  readonly from: number;
  readonly slot: number;
  readonly edgeId: string;
  readonly node: number;
}

export interface WarpClosureOccurrenceRow {
  readonly node: number;
  readonly depth: number;
}

export interface WarpClosureResult {
  readonly nodes: readonly WarpClosureNodeRow[];
  readonly edges: readonly WarpClosureEdgeRow[];
  readonly occurrences: readonly WarpClosureOccurrenceRow[];
}

/** Native snapshot API. The legacy numbered project transactions remain separate.
 * Await open before use and close in a finally block. Only recover can clear refusal.
 * Each IPC request is limited to 65,536 UTF-8 bytes excluding the line ending.
 */
export interface ProjectEchoLifecyclePort {
  lifecycleState(): ProjectLifecycleState;
  open(): Promise<VerifiedEchoHead>;
  verify(): Promise<VerifiedEchoHead>;
  recover(): Promise<VerifiedEchoHead>;
  close(): Promise<void>;
  /** Payloads are limited to 4096 bytes before hex encoding. */
  attachWarpRevision(request: WarpAttachmentRequest): Promise<CommittedWarpAttachment>;
  readWarpProjection(): Promise<WarpProjectProjection>;
  readWarpAtom(scope: WarpReadScope, query: WarpAtomQuery): Promise<Uint8Array>;
  readWarpOutgoingEdges(scope: WarpReadScope, query: WarpEdgeQuery): Promise<readonly WarpEdgeRow[]>;
  readWarpClosure(scope: WarpReadScope, query: WarpClosureQuery): Promise<WarpClosureResult>;
}
