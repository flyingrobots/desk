import { createHash, randomUUID } from 'node:crypto';
import { closeSync, constants, fstatSync, openSync, readSync } from 'node:fs';
import { appendFile, lstat, mkdir, open, readFile, realpath, rename, rm, writeFile } from 'node:fs/promises';
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';

const SHA256_HEX = /^[0-9a-f]{64}$/u;
const PROJECT_NAME_PATTERN = /^[a-z0-9][a-z0-9._-]{0,63}$/u;
const MEDIA_TYPE_PATTERN = /^[a-z0-9!#$&^_.+-]+\/[a-z0-9!#$&^_.+-]+(?:;[ \t]*[a-z0-9._-]+=[a-z0-9._-]+)*$/iu;
const CONTROL_CHARS = /[\u0000-\u001f\u007f]/u;
const DRIVE_PREFIX = /^[a-zA-Z]:/u;
const RESERVED_READONLY_ACTOR = 'host:readonly';
const DEFAULT_MAX_ATOM_BYTES = 1_048_576;
const HARD_MAX_ATOM_BYTES = 16_777_216;
const MAX_VIRTUAL_PATH_BYTES = 512;
const MAX_ACTOR_LENGTH = 128;
const MAX_MEDIA_TYPE_LENGTH = 128;

export const ECHO_WARP_LAWPACK_ID = 'echo.warp@1' as const;
export const ECHO_WARP_LAWPACK_MANIFEST_DIGEST =
  'sha256:ee9ac24b0389113a764e5eeba5b14ea0b798cad01c4410ff015113bfebfa3430' as const;

export interface ProjectWarpStoreOptions {
  readonly allowedHostRoots?: readonly string[];
  readonly maxAtomBytes?: number;
}

export interface ReadOnlyFileMapping {
  readonly virtualPath: string;
  readonly hostPath: string;
}

export interface WarpAttachmentInput {
  readonly actor: string;
  readonly path: string;
  readonly mediaType: string;
  readonly payload: string | Uint8Array;
  readonly parentCommitId?: string;
}

export interface WarpAttachmentRecord {
  readonly kind: 'attachment';
  readonly tick: number;
  readonly actor: string;
  readonly path: string;
  readonly revision: number;
  readonly mediaType: string;
  readonly byteLength: number;
  readonly digest: string;
  readonly nodeId: string;
  readonly commitId: string;
  readonly previousCommitId: string;
  readonly parentCommitId: string | null;
  readonly parentNodeId: string | null;
}

export interface WarpDiskSnapshotRecord {
  readonly kind: 'disk-snapshot';
  readonly tick: number;
  readonly virtualPath: string;
  readonly revision: number;
  readonly byteLength: number;
  readonly digest: string;
  readonly nodeId: string;
  readonly commitId: string;
  readonly previousCommitId: string;
  readonly parentCommitId: string | null;
  readonly parentNodeId: string | null;
}

export type WarpReceiptRecord = WarpAttachmentRecord | WarpDiskSnapshotRecord;

export interface ProjectWarpState {
  readonly projectName: string;
  readonly warpId: string;
  readonly rootNodeId: string;
  readonly headCommitId: string;
  readonly attachments: readonly WarpAttachmentRecord[];
  readonly readOnlyFiles: readonly WarpDiskSnapshotRecord[];
  readonly ticks: readonly WarpReceiptRecord[];
}

export interface LawpackNodeMeta {
  readonly nodeId: string;
  readonly virtualPath: string;
  readonly kind: 'attachment' | 'disk-snapshot';
  readonly readOnly: boolean;
  readonly digest: string;
  readonly byteLength: number;
  readonly revision: number;
  readonly tick: number;
  readonly commitId: string;
  readonly mediaType: string;
  readonly actor: string;
}

export interface LawpackEdge {
  readonly edgeId: string;
  readonly edgeKind: 'project-entry' | 'lineage-parent';
  readonly fromNodeId: string;
  readonly targetNodeId: string;
  readonly virtualPath: string;
  readonly readOnly: boolean;
}

export interface LawpackAtomResult {
  readonly nodeId: string;
  readonly warpId: string;
  readonly digest: string;
  readonly byteLength: number;
  readonly mediaType: string;
  readonly readOnly: boolean;
  readonly bytes: Buffer;
}

export interface LawpackClosureQuery {
  readonly startNodeId: string;
  readonly maxDepth?: number;
  readonly maxNodes?: number;
  readonly strictDepth?: boolean;
}

export interface LawpackClosureResult {
  readonly startNodeId: string;
  readonly nodes: readonly string[];
  readonly edges: readonly LawpackEdge[];
  readonly truncated: boolean;
}

export interface LawpackViewOptions {
  readonly tick?: number;
  readonly allowedNodeIds?: readonly string[];
  readonly maxReadBytes?: number;
}

export interface EchoWarpLawpackView {
  readonly lawpackId: typeof ECHO_WARP_LAWPACK_ID;
  readonly manifestDigest: typeof ECHO_WARP_LAWPACK_MANIFEST_DIGEST;
  readonly readOnly: true;
  readonly maxWrites: 0;
  readonly warpId: string;
  readonly rootNodeId: string;
  readonly basisCommitId: string;
  readonly basisTick: number;
  resolvePath(virtualPath: string): LawpackNodeMeta;
  readAtom(query: { readonly nodeId: string; readonly maxBytes?: number }): LawpackAtomResult;
  outgoingEdges(query: { readonly nodeId: string; readonly maxEdges?: number }): readonly LawpackEdge[];
  closure(query: LawpackClosureQuery): LawpackClosureResult;
}

interface InternalNodeEntry {
  readonly meta: LawpackNodeMeta;
  readonly parentNodeId: string | null;
}

interface ReplayIndex {
  ticks: WarpReceiptRecord[];
  attachments: WarpAttachmentRecord[];
  readOnlyLatest: Map<string, WarpDiskSnapshotRecord>;
  attachmentLatest: Map<string, WarpAttachmentRecord>;
  nodeIndex: Map<string, InternalNodeEntry>;
  pathIndex: Map<string, LawpackNodeMeta>;
  commitIndex: Map<string, WarpReceiptRecord>;
  pathKinds: Map<string, 'attachment' | 'disk-snapshot'>;
  revisionCounts: Map<string, number>;
}

function sha256Hex(data: string | Uint8Array): string {
  return createHash('sha256').update(data).digest('hex');
}

function compareCodeUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function assertNever(value: never): never {
  throw new Error(`Unexpected WARP receipt variant: ${String(value)}`);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isErrnoException(err: unknown): err is NodeJS.ErrnoException {
  return err instanceof Error && 'code' in err && typeof err.code === 'string';
}

function validateProjectName(name: string): string {
  if (typeof name !== 'string' || !PROJECT_NAME_PATTERN.test(name)) {
    throw new Error(`Invalid WARP project name: ${String(name)}`);
  }
  return name;
}

function validateStorageRoot(root: string): string {
  if (typeof root !== 'string' || root.length === 0 || root.includes('\0') || !root.isWellFormed()) {
    throw new Error('Invalid WARP storage root path.');
  }
  return root;
}

function validateActor(actor: string): string {
  if (
    typeof actor !== 'string'
    || actor.trim().length === 0
    || actor !== actor.trim()
    || actor.length > MAX_ACTOR_LENGTH
    || !actor.isWellFormed()
    || CONTROL_CHARS.test(actor)
  ) {
    throw new Error(`Invalid WARP attachment actor: ${String(actor)}`);
  }
  if (actor === RESERVED_READONLY_ACTOR) {
    throw new Error(`Actor identity "${RESERVED_READONLY_ACTOR}" is reserved for read-only disk snapshots.`);
  }
  return actor;
}

function validateMediaType(mediaType: string): string {
  if (
    typeof mediaType !== 'string'
    || mediaType.length === 0
    || mediaType.length > MAX_MEDIA_TYPE_LENGTH
    || !mediaType.isWellFormed()
    || CONTROL_CHARS.test(mediaType)
    || !MEDIA_TYPE_PATTERN.test(mediaType)
  ) {
    throw new Error(`Invalid WARP attachment mediaType: ${String(mediaType)}`);
  }
  return mediaType;
}

export function validateVirtualPath(raw: string): string {
  if (
    typeof raw !== 'string'
    || raw.length === 0
    || Buffer.byteLength(raw, 'utf8') > MAX_VIRTUAL_PATH_BYTES
    || !raw.isWellFormed()
    || CONTROL_CHARS.test(raw)
    || raw.startsWith('/')
    || raw.endsWith('/')
    || raw.includes('\\')
    || DRIVE_PREFIX.test(raw)
  ) {
    throw new Error(`Invalid virtual project path: ${String(raw)}`);
  }
  const segments = raw.split('/');
  if (segments.some((seg) => seg.length === 0 || seg === '.' || seg === '..')) {
    throw new Error(`Invalid virtual project path: ${raw}`);
  }
  return raw;
}

function validateRawHostPath(raw: string, label: string): string {
  if (
    typeof raw !== 'string'
    || raw.length === 0
    || !raw.isWellFormed()
    || CONTROL_CHARS.test(raw)
    || !isAbsolute(raw)
  ) {
    throw new Error(`Invalid ${label}: must be a well-formed absolute path.`);
  }
  const segments = raw.split(/[\\/]+/u);
  if (segments.some((seg) => seg === '..')) {
    throw new Error(`Invalid ${label}: parent directory traversal is forbidden.`);
  }
  return raw;
}

function isWithinDirectory(baseReal: string, candidateReal: string): boolean {
  const rel = relative(baseReal, candidateReal);
  return rel !== '' && !rel.startsWith('..') && !isAbsolute(rel);
}

async function readConfinedHostFile(
  hostPath: string,
  allowedHostRoots: readonly string[] | undefined,
  maxBytes: number,
): Promise<Buffer> {
  validateRawHostPath(hostPath, 'read-only host path');

  // Step 1: Reject symlink leaf and non-regular files before opening.
  const entryStat = await lstat(hostPath);
  if (entryStat.isSymbolicLink()) {
    throw new Error('Read-only disk projection refuses symbolic links.');
  }
  if (!entryStat.isFile()) {
    throw new Error('Read-only disk projection requires a regular file.');
  }

  // Step 2: If allowedHostRoots are configured, enforce realpath confinement and reject symlinked ancestor escapes.
  if (allowedHostRoots !== undefined && allowedHostRoots.length > 0) {
    const resolvedRoots = await Promise.all(
      allowedHostRoots.map(async (rawRoot) => ({
        rawRoot: resolve(rawRoot),
        realRoot: await realpath(rawRoot),
      })),
    );
    const resolvedHost = resolve(hostPath);
    const realParent = await realpath(dirname(resolvedHost));
    const realTarget = await realpath(resolvedHost);
    if (realTarget !== join(realParent, basename(resolvedHost))) {
      throw new Error('Read-only disk projection refuses symbolic links.');
    }
    const matchingRoot = resolvedRoots.find(({ realRoot }) => isWithinDirectory(realRoot, realTarget));
    if (matchingRoot === undefined) {
      throw new Error('Read-only disk projection host path escapes allowed host root.');
    }
    // Verify the lexical path itself stays inside the matched root and traverses no symbolic links below it.
    let baseCursor: string;
    let relFromBase: string;
    if (isWithinDirectory(matchingRoot.rawRoot, resolvedHost)) {
      baseCursor = matchingRoot.rawRoot;
      relFromBase = relative(matchingRoot.rawRoot, resolvedHost);
    } else if (isWithinDirectory(matchingRoot.realRoot, resolvedHost)) {
      baseCursor = matchingRoot.realRoot;
      relFromBase = relative(matchingRoot.realRoot, resolvedHost);
    } else {
      throw new Error('Read-only disk projection host path escapes allowed host root.');
    }
    const parts = relFromBase.split(sep);
    let cursor = baseCursor;
    for (const part of parts) {
      cursor = join(cursor, part);
      const partStat = await lstat(cursor);
      if (partStat.isSymbolicLink()) {
        throw new Error('Read-only disk projection refuses symbolic link traversal.');
      }
    }
  }

  // Step 3: Open with O_RDONLY | O_NOFOLLOW | O_NONBLOCK to close TOCTOU symlink/FIFO races.
  const handle = await open(hostPath, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const stat = await handle.stat();
    if (!stat.isFile()) {
      throw new Error('Read-only disk projection requires a regular file.');
    }
    if (stat.size > maxBytes) {
      throw new Error(`Read-only disk file exceeds maxAtomBytes (${maxBytes}).`);
    }
    const buf = Buffer.alloc(stat.size + 1);
    let totalRead = 0;
    while (totalRead < buf.length) {
      const { bytesRead } = await handle.read(buf, totalRead, buf.length - totalRead, totalRead);
      if (bytesRead === 0) break;
      totalRead += bytesRead;
    }
    if (totalRead !== stat.size) {
      throw new Error('Read-only disk file changed while snapshotting.');
    }
    return buf.subarray(0, totalRead);
  } finally {
    await handle.close();
  }
}

function readAtomSyncBounded(atomPath: string, expectedDigest: string, expectedByteLength: number): Buffer {
  const fd = openSync(atomPath, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const stat = fstatSync(fd);
    if (!stat.isFile()) {
      throw new Error(`Corrupted WARP atom is not a regular file for digest ${expectedDigest}.`);
    }
    if (stat.size !== expectedByteLength) {
      throw new Error(`Corrupted WARP atom length mismatch for digest ${expectedDigest}.`);
    }
    const buf = Buffer.alloc(stat.size + 1);
    let totalRead = 0;
    while (totalRead < buf.length) {
      const bytesRead = readSync(fd, buf, totalRead, buf.length - totalRead, totalRead);
      if (bytesRead === 0) break;
      totalRead += bytesRead;
    }
    if (totalRead !== expectedByteLength) {
      throw new Error(`Corrupted WARP atom changed while reading digest ${expectedDigest}.`);
    }
    const exact = Buffer.from(buf.subarray(0, totalRead));
    if (sha256Hex(exact) !== expectedDigest) {
      throw new Error(`Corrupted WARP atom digest mismatch for ${expectedDigest}.`);
    }
    return exact;
  } finally {
    closeSync(fd);
  }
}

function computeWarpId(projectName: string): string {
  return sha256Hex(JSON.stringify([ECHO_WARP_LAWPACK_ID, 'warp', projectName]));
}

function computeRootNodeId(projectName: string): string {
  return sha256Hex(JSON.stringify([ECHO_WARP_LAWPACK_ID, 'root', projectName]));
}

function computeNodeId(
  projectName: string,
  kind: 'attachment' | 'disk-snapshot',
  virtualPath: string,
  revision: number,
): string {
  return sha256Hex(JSON.stringify([ECHO_WARP_LAWPACK_ID, 'node', projectName, kind, virtualPath, revision]));
}

function computeEdgeId(
  edgeKind: 'project-entry' | 'lineage-parent',
  fromNodeId: string,
  targetNodeId: string,
  virtualPath: string,
): string {
  return sha256Hex(JSON.stringify([ECHO_WARP_LAWPACK_ID, 'edge', edgeKind, fromNodeId, targetNodeId, virtualPath]));
}

function computeCommitId(projectName: string, record: Omit<WarpAttachmentRecord, 'commitId'> | Omit<WarpDiskSnapshotRecord, 'commitId'>): string {
  switch (record.kind) {
    case 'attachment':
      return sha256Hex(JSON.stringify([
        ECHO_WARP_LAWPACK_ID,
        'commit',
        projectName,
        record.kind,
        record.tick,
        record.previousCommitId,
        record.actor,
        record.path,
        record.revision,
        record.mediaType,
        record.byteLength,
        record.digest,
        record.nodeId,
        record.parentCommitId,
        record.parentNodeId,
      ]));
    case 'disk-snapshot':
      return sha256Hex(JSON.stringify([
        ECHO_WARP_LAWPACK_ID,
        'commit',
        projectName,
        record.kind,
        record.tick,
        record.previousCommitId,
        record.virtualPath,
        record.revision,
        record.byteLength,
        record.digest,
        record.nodeId,
        record.parentCommitId,
        record.parentNodeId,
      ]));
    default:
      return assertNever(record);
  }
}

function expectPositiveSafeInt(value: unknown, field: string, lineNumber: number): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 1) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: invalid ${field}.`);
  }
  return value;
}

function expectNonNegativeSafeInt(value: unknown, field: string, lineNumber: number): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: invalid ${field}.`);
  }
  return value;
}

function expectSha256(value: unknown, field: string, lineNumber: number): string {
  if (typeof value !== 'string' || !SHA256_HEX.test(value)) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: invalid ${field} digest.`);
  }
  return value;
}

function expectNullableSha256(value: unknown, field: string, lineNumber: number): string | null {
  if (value === null) return null;
  return expectSha256(value, field, lineNumber);
}

function parseReceiptRecord(raw: unknown, lineNumber: number): WarpReceiptRecord {
  if (!isRecord(raw)) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: expected JSON object.`);
  }
  const kind = raw['kind'];
  const tick = expectPositiveSafeInt(raw['tick'], 'tick', lineNumber);
  const revision = expectPositiveSafeInt(raw['revision'], 'revision', lineNumber);
  const byteLength = expectNonNegativeSafeInt(raw['byteLength'], 'byteLength', lineNumber);
  const digest = expectSha256(raw['digest'], 'digest', lineNumber);
  const nodeId = expectSha256(raw['nodeId'], 'nodeId', lineNumber);
  const commitId = expectSha256(raw['commitId'], 'commitId', lineNumber);
  const previousCommitId = raw['previousCommitId'];
  if (typeof previousCommitId !== 'string' || (previousCommitId !== '' && !SHA256_HEX.test(previousCommitId))) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: invalid previousCommitId.`);
  }
  const parentCommitId = expectNullableSha256(raw['parentCommitId'], 'parentCommitId', lineNumber);
  const parentNodeId = expectNullableSha256(raw['parentNodeId'], 'parentNodeId', lineNumber);
  if ((parentCommitId === null) !== (parentNodeId === null)) {
    throw new Error(`Corrupted WARP receipt at line ${lineNumber}: mismatched parentCommitId/parentNodeId.`);
  }

  if (kind === 'attachment') {
    const allowedKeys = new Set([
      'kind', 'tick', 'actor', 'path', 'revision', 'mediaType', 'byteLength',
      'digest', 'nodeId', 'commitId', 'previousCommitId', 'parentCommitId', 'parentNodeId',
    ]);
    if (Object.keys(raw).some((k) => !allowedKeys.has(k))) {
      throw new Error(`Corrupted WARP receipt at line ${lineNumber}: unexpected attachment field.`);
    }
    const actorRaw = raw['actor'];
    const pathRaw = raw['path'];
    const mediaTypeRaw = raw['mediaType'];
    if (typeof actorRaw !== 'string' || typeof pathRaw !== 'string' || typeof mediaTypeRaw !== 'string') {
      throw new Error(`Corrupted WARP receipt at line ${lineNumber}: missing attachment metadata.`);
    }
    return {
      kind: 'attachment',
      tick,
      actor: validateActor(actorRaw),
      path: validateVirtualPath(pathRaw),
      revision,
      mediaType: validateMediaType(mediaTypeRaw),
      byteLength,
      digest,
      nodeId,
      commitId,
      previousCommitId,
      parentCommitId,
      parentNodeId,
    };
  }

  if (kind === 'disk-snapshot') {
    const allowedKeys = new Set([
      'kind', 'tick', 'virtualPath', 'revision', 'byteLength',
      'digest', 'nodeId', 'commitId', 'previousCommitId', 'parentCommitId', 'parentNodeId',
    ]);
    if (Object.keys(raw).some((k) => !allowedKeys.has(k))) {
      throw new Error(`Corrupted WARP receipt at line ${lineNumber}: unexpected disk-snapshot field.`);
    }
    const virtualPathRaw = raw['virtualPath'];
    if (typeof virtualPathRaw !== 'string') {
      throw new Error(`Corrupted WARP receipt at line ${lineNumber}: missing virtualPath.`);
    }
    return {
      kind: 'disk-snapshot',
      tick,
      virtualPath: validateVirtualPath(virtualPathRaw),
      revision,
      byteLength,
      digest,
      nodeId,
      commitId,
      previousCommitId,
      parentCommitId,
      parentNodeId,
    };
  }

  throw new Error(`Corrupted WARP receipt at line ${lineNumber}: unknown record kind.`);
}

function emptyIndex(): ReplayIndex {
  return {
    ticks: [],
    attachments: [],
    readOnlyLatest: new Map(),
    attachmentLatest: new Map(),
    nodeIndex: new Map(),
    pathIndex: new Map(),
    commitIndex: new Map(),
    pathKinds: new Map(),
    revisionCounts: new Map(),
  };
}

function recordVirtualPath(record: WarpReceiptRecord): string {
  switch (record.kind) {
    case 'attachment':
      return record.path;
    case 'disk-snapshot':
      return record.virtualPath;
    default:
      return assertNever(record);
  }
}

function applyRecordToIndex(index: ReplayIndex, record: WarpReceiptRecord): void {
  const virtualPath = recordVirtualPath(record);
  const meta: LawpackNodeMeta = Object.freeze({
    nodeId: record.nodeId,
    virtualPath,
    kind: record.kind,
    readOnly: record.kind === 'disk-snapshot',
    digest: record.digest,
    byteLength: record.byteLength,
    revision: record.revision,
    tick: record.tick,
    commitId: record.commitId,
    mediaType: record.kind === 'attachment' ? record.mediaType : 'application/octet-stream',
    actor: record.kind === 'attachment' ? record.actor : RESERVED_READONLY_ACTOR,
  });

  index.nodeIndex.set(record.nodeId, { meta, parentNodeId: record.parentNodeId });
  index.pathIndex.set(virtualPath, meta);
  index.commitIndex.set(record.commitId, record);
  index.pathKinds.set(virtualPath, record.kind);
  index.revisionCounts.set(virtualPath, record.revision);

  switch (record.kind) {
    case 'attachment':
      index.attachments.push(record);
      index.attachmentLatest.set(virtualPath, record);
      break;
    case 'disk-snapshot':
      index.readOnlyLatest.set(virtualPath, record);
      break;
    default:
      assertNever(record);
  }
  index.ticks.push(record);
}

export class ProjectWarpStore {
  private readonly projectName: string;
  private readonly receiptsPath: string;
  private readonly atomsDir: string;
  private readonly warpId: string;
  private readonly rootNodeId: string;
  private readonly allowedHostRoots: readonly string[] | undefined;
  private readonly maxAtomBytes: number;
  private readonly configuredReadOnly = new Map<string, string>();

  private index: ReplayIndex = emptyIndex();
  private loaded = false;
  private pending: Promise<void> = Promise.resolve();

  constructor(root: string, projectName = 'desk', options?: ProjectWarpStoreOptions) {
    const validRoot = validateStorageRoot(root);
    this.projectName = validateProjectName(projectName);
    this.receiptsPath = join(validRoot, 'warp-receipts.jsonl');
    this.atomsDir = join(validRoot, 'warp-atoms');
    this.warpId = computeWarpId(this.projectName);
    this.rootNodeId = computeRootNodeId(this.projectName);

    if (options?.maxAtomBytes !== undefined) {
      if (
        !Number.isSafeInteger(options.maxAtomBytes)
        || options.maxAtomBytes < 1
        || options.maxAtomBytes > HARD_MAX_ATOM_BYTES
      ) {
        throw new Error(`Invalid maxAtomBytes: must be an integer between 1 and ${HARD_MAX_ATOM_BYTES}.`);
      }
      this.maxAtomBytes = options.maxAtomBytes;
    } else {
      this.maxAtomBytes = DEFAULT_MAX_ATOM_BYTES;
    }

    if (options?.allowedHostRoots !== undefined) {
      this.allowedHostRoots = options.allowedHostRoots.map((entry) =>
        validateRawHostPath(entry, 'allowedHostRoots entry'),
      );
    } else {
      this.allowedHostRoots = undefined;
    }
  }

  private enqueue<T>(work: () => Promise<T>): Promise<T> {
    const result = this.pending.then(work);
    this.pending = result.then(
      () => undefined,
      () => undefined,
    );
    return result;
  }

  private async ensureStorage(): Promise<void> {
    await mkdir(this.atomsDir, { recursive: true, mode: 0o700 });
  }

  private async ensureHydrated(): Promise<void> {
    if (!this.loaded) {
      await this.replayFromDisk();
    }
  }

  private async writeAtom(bytes: Uint8Array): Promise<string> {
    if (bytes.byteLength > this.maxAtomBytes) {
      throw new Error(`WARP atom payload exceeds maxAtomBytes (${this.maxAtomBytes}).`);
    }
    await this.ensureStorage();
    const digest = sha256Hex(bytes);
    const finalPath = join(this.atomsDir, `${digest}.bin`);
    const stagePath = join(this.atomsDir, `.${digest}.${randomUUID()}.tmp`);

    await writeFile(stagePath, bytes, { flag: 'wx', mode: 0o600 });
    try {
      await rename(stagePath, finalPath);
    } catch (err) {
      await rm(stagePath, { force: true });
      throw err;
    }
    return digest;
  }

  private async verifyAtomOnDisk(digest: string, expectedByteLength: number): Promise<void> {
    const atomPath = join(this.atomsDir, `${digest}.bin`);
    let handle;
    try {
      handle = await open(atomPath, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
    } catch (err) {
      if (isErrnoException(err) && err.code === 'ENOENT') {
        throw new Error(`Missing WARP atom for digest ${digest}.`);
      }
      throw err;
    }
    try {
      const stat = await handle.stat();
      if (!stat.isFile()) {
        throw new Error(`Corrupted WARP atom is not a regular file for digest ${digest}.`);
      }
      if (stat.size !== expectedByteLength) {
        throw new Error(`Corrupted WARP atom length mismatch for digest ${digest}.`);
      }
      const buf = Buffer.alloc(stat.size + 1);
      let totalRead = 0;
      while (totalRead < buf.length) {
        const { bytesRead } = await handle.read(buf, totalRead, buf.length - totalRead, totalRead);
        if (bytesRead === 0) break;
        totalRead += bytesRead;
      }
      if (totalRead !== expectedByteLength) {
        throw new Error(`Corrupted WARP atom changed during verification for digest ${digest}.`);
      }
      const exact = buf.subarray(0, totalRead);
      if (sha256Hex(exact) !== digest) {
        throw new Error(`Corrupted WARP atom digest mismatch for ${digest}.`);
      }
    } finally {
      await handle.close();
    }
  }

  private snapshotState(): ProjectWarpState {
    const headCommitId = this.index.ticks.at(-1)?.commitId ?? '';
    const sortedReadOnly = [...this.index.readOnlyLatest.values()].sort((a, b) =>
      compareCodeUnits(a.virtualPath, b.virtualPath),
    );
    return {
      projectName: this.projectName,
      warpId: this.warpId,
      rootNodeId: this.rootNodeId,
      headCommitId,
      attachments: this.index.attachments.map((record) => ({ ...record })),
      readOnlyFiles: sortedReadOnly.map((record) => ({ ...record })),
      ticks: this.index.ticks.map((record) => ({ ...record })),
    };
  }

  private async replayFromDisk(): Promise<ProjectWarpState> {
    const nextIndex = emptyIndex();

    let raw: string;
    try {
      raw = await readFile(this.receiptsPath, 'utf8');
    } catch (err) {
      if (isErrnoException(err) && err.code === 'ENOENT') {
        this.index = nextIndex;
        this.loaded = true;
        return this.snapshotState();
      }
      throw err;
    }

    const rawLines = raw.endsWith('\n') ? raw.slice(0, -1).split('\n') : raw.split('\n');
    const lines = raw.length === 0 ? [] : rawLines;

    for (let i = 0; i < lines.length; i++) {
      const lineNumber = i + 1;
      const line = lines[i];
      if (line === undefined || line.trim().length === 0) {
        throw new Error(`Corrupted WARP receipt at line ${lineNumber}: unexpected empty line.`);
      }
      let parsedJson: unknown;
      try {
        parsedJson = JSON.parse(line);
      } catch {
        throw new Error(`Corrupted WARP receipt at line ${lineNumber}: invalid JSON.`);
      }

      const record = parseReceiptRecord(parsedJson, lineNumber);
      const expectedPrevious = nextIndex.ticks.at(-1)?.commitId ?? '';
      if (record.previousCommitId !== expectedPrevious || record.tick !== nextIndex.ticks.length + 1) {
        throw new Error(`WARP receipt causal chain mismatch at tick ${lineNumber}.`);
      }

      const virtualPath = recordVirtualPath(record);
      const existingKind = nextIndex.pathKinds.get(virtualPath);
      if (existingKind !== undefined && existingKind !== record.kind) {
        throw new Error(`WARP receipt kind conflict for path "${virtualPath}" at tick ${record.tick}.`);
      }

      const expectedRevision = (nextIndex.revisionCounts.get(virtualPath) ?? 0) + 1;
      if (record.revision !== expectedRevision) {
        throw new Error(`WARP receipt revision mismatch for path "${virtualPath}" at tick ${record.tick}.`);
      }

      const expectedNodeId = computeNodeId(this.projectName, record.kind, virtualPath, record.revision);
      if (record.nodeId !== expectedNodeId) {
        throw new Error(`WARP receipt nodeId mismatch at tick ${record.tick}.`);
      }

      // Verify revision lineage parent integrity.
      if (record.kind === 'disk-snapshot') {
        const prevSnapshot = nextIndex.readOnlyLatest.get(virtualPath);
        const expectedParentCommit = prevSnapshot?.commitId ?? null;
        const expectedParentNode = prevSnapshot?.nodeId ?? null;
        if (record.parentCommitId !== expectedParentCommit || record.parentNodeId !== expectedParentNode) {
          throw new Error(`WARP receipt lineage mismatch for disk snapshot "${virtualPath}" at tick ${record.tick}.`);
        }
      } else if (record.parentCommitId !== null) {
        const parentRecord = nextIndex.commitIndex.get(record.parentCommitId);
        if (
          parentRecord === undefined
          || parentRecord.kind !== 'attachment'
          || parentRecord.nodeId !== record.parentNodeId
        ) {
          throw new Error(`WARP receipt missing or invalid attachment parent at tick ${record.tick}.`);
        }
      } else if (record.revision > 1) {
        throw new Error(`WARP receipt revision ${record.revision} missing parent lineage at tick ${record.tick}.`);
      }

      const expectedCommit = computeCommitId(this.projectName, record);
      if (record.commitId !== expectedCommit) {
        throw new Error(`WARP receipt commit digest mismatch at tick ${record.tick}.`);
      }

      await this.verifyAtomOnDisk(record.digest, record.byteLength);
      applyRecordToIndex(nextIndex, record);
    }

    this.index = nextIndex;
    this.loaded = true;
    return this.snapshotState();
  }

  private async snapshotDiskFilesUnlocked(): Promise<ProjectWarpState> {
    await this.ensureHydrated();
    await this.ensureStorage();

    const sortedEntries = [...this.configuredReadOnly.entries()].sort(([a], [b]) => compareCodeUnits(a, b));
    for (const [virtualPath, hostPath] of sortedEntries) {
      if (this.index.pathKinds.get(virtualPath) === 'attachment') {
        throw new Error(`Read-only disk mapping conflicts with existing attachment path: ${virtualPath}`);
      }
      const bytes = await readConfinedHostFile(hostPath, this.allowedHostRoots, this.maxAtomBytes);
      const digest = sha256Hex(bytes);
      const prev = this.index.readOnlyLatest.get(virtualPath);
      if (prev !== undefined && prev.digest === digest) {
        continue;
      }

      await this.writeAtom(bytes);
      const previousCommitId = this.index.ticks.at(-1)?.commitId ?? '';
      const revision = (this.index.revisionCounts.get(virtualPath) ?? 0) + 1;
      const nodeId = computeNodeId(this.projectName, 'disk-snapshot', virtualPath, revision);
      const body: Omit<WarpDiskSnapshotRecord, 'commitId'> = {
        kind: 'disk-snapshot',
        tick: this.index.ticks.length + 1,
        virtualPath,
        revision,
        byteLength: bytes.byteLength,
        digest,
        nodeId,
        previousCommitId,
        parentCommitId: prev?.commitId ?? null,
        parentNodeId: prev?.nodeId ?? null,
      };
      const record: WarpDiskSnapshotRecord = {
        ...body,
        commitId: computeCommitId(this.projectName, body),
      };
      await appendFile(this.receiptsPath, `${JSON.stringify(record)}\n`, { mode: 0o600 });
      applyRecordToIndex(this.index, record);
    }

    return this.snapshotState();
  }

  async configureReadOnlyFiles(entries: readonly ReadOnlyFileMapping[]): Promise<void> {
    return this.enqueue(async () => {
      await this.ensureHydrated();

      const validated: Array<{ readonly virtualPath: string; readonly hostPath: string }> = [];
      const seenPaths = new Set<string>();
      for (const entry of entries) {
        const virtualPath = validateVirtualPath(entry.virtualPath);
        if (seenPaths.has(virtualPath)) {
          throw new Error(`Duplicate read-only virtual path mapping: ${virtualPath}`);
        }
        seenPaths.add(virtualPath);
        if (this.index.pathKinds.get(virtualPath) === 'attachment') {
          throw new Error(`Cannot shadow existing agent attachment with read-only file: ${virtualPath}`);
        }
        // Validate confinement and readability before mutating configuredReadOnly.
        await readConfinedHostFile(entry.hostPath, this.allowedHostRoots, this.maxAtomBytes);
        validated.push({ virtualPath, hostPath: entry.hostPath });
      }

      for (const entry of validated) {
        this.configuredReadOnly.set(entry.virtualPath, entry.hostPath);
      }

      await this.snapshotDiskFilesUnlocked();
    });
  }

  async snapshotDiskFiles(): Promise<ProjectWarpState> {
    return this.enqueue(() => this.snapshotDiskFilesUnlocked());
  }

  async recordAttachment(input: WarpAttachmentInput): Promise<WarpAttachmentRecord> {
    return this.enqueue(async () => {
      await this.ensureHydrated();

      const actor = validateActor(input.actor);
      const virtualPath = validateVirtualPath(input.path);
      const mediaType = validateMediaType(input.mediaType);

      if (this.configuredReadOnly.has(virtualPath) || this.index.pathKinds.get(virtualPath) === 'disk-snapshot') {
        throw new Error(`Cannot write to read-only projected file: ${virtualPath}`);
      }

      let bytes: Buffer;
      if (typeof input.payload === 'string') {
        if (!input.payload.isWellFormed()) {
          throw new Error('WARP attachment text payload contains ill-formed UTF-16 surrogates.');
        }
        bytes = Buffer.from(input.payload, 'utf8');
      } else if (input.payload instanceof Uint8Array) {
        bytes = Buffer.from(input.payload);
      } else {
        throw new Error('WARP attachment payload must be a string or Uint8Array.');
      }

      let parentCommitId: string | null = null;
      let parentNodeId: string | null = null;
      if (input.parentCommitId !== undefined) {
        if (!SHA256_HEX.test(input.parentCommitId)) {
          throw new Error(`Invalid parentCommitId: ${input.parentCommitId}`);
        }
        const parentRecord = this.index.commitIndex.get(input.parentCommitId);
        if (parentRecord === undefined || parentRecord.kind !== 'attachment') {
          throw new Error(`Unknown parent attachment commit: ${input.parentCommitId}`);
        }
        parentCommitId = parentRecord.commitId;
        parentNodeId = parentRecord.nodeId;
      } else {
        const prev = this.index.attachmentLatest.get(virtualPath);
        if (prev !== undefined) {
          parentCommitId = prev.commitId;
          parentNodeId = prev.nodeId;
        }
      }

      const digest = await this.writeAtom(bytes);
      const previousCommitId = this.index.ticks.at(-1)?.commitId ?? '';
      const revision = (this.index.revisionCounts.get(virtualPath) ?? 0) + 1;
      const nodeId = computeNodeId(this.projectName, 'attachment', virtualPath, revision);
      const body: Omit<WarpAttachmentRecord, 'commitId'> = {
        kind: 'attachment',
        tick: this.index.ticks.length + 1,
        actor,
        path: virtualPath,
        revision,
        mediaType,
        byteLength: bytes.byteLength,
        digest,
        nodeId,
        previousCommitId,
        parentCommitId,
        parentNodeId,
      };
      const record: WarpAttachmentRecord = {
        ...body,
        commitId: computeCommitId(this.projectName, body),
      };

      await appendFile(this.receiptsPath, `${JSON.stringify(record)}\n`, { mode: 0o600 });
      applyRecordToIndex(this.index, record);
      return { ...record };
    });
  }

  async open(): Promise<ProjectWarpState> {
    return this.enqueue(() => this.replayFromDisk());
  }

  lawpackView(options?: LawpackViewOptions): EchoWarpLawpackView {
    const requestedTick = options?.tick ?? this.index.ticks.length;
    if (!Number.isSafeInteger(requestedTick) || requestedTick < 0 || requestedTick > this.index.ticks.length) {
      throw new Error(`Invalid lawpackView tick: ${String(requestedTick)} (head is ${this.index.ticks.length}).`);
    }

    const viewMaxReadBytes = options?.maxReadBytes;
    if (viewMaxReadBytes !== undefined && (!Number.isSafeInteger(viewMaxReadBytes) || viewMaxReadBytes < 0)) {
      throw new Error('Invalid maxReadBytes: must be a non-negative integer.');
    }

    let allowedScope: ReadonlySet<string> | undefined;
    if (options?.allowedNodeIds !== undefined) {
      for (const nodeId of options.allowedNodeIds) {
        if (typeof nodeId !== 'string' || !SHA256_HEX.test(nodeId)) {
          throw new Error(`Invalid allowedNodeIds entry: ${String(nodeId)}`);
        }
      }
      allowedScope = new Set(options.allowedNodeIds);
    }

    // Build an immutable point-in-time snapshot up to requestedTick so future commits cannot mutate this view.
    const snapshotIndex = emptyIndex();
    for (let i = 0; i < requestedTick; i++) {
      const record = this.index.ticks[i];
      if (record !== undefined) {
        applyRecordToIndex(snapshotIndex, record);
      }
    }

    const basisTick = requestedTick;
    const basisCommitId = snapshotIndex.ticks.at(-1)?.commitId ?? '';
    const rootNodeId = this.rootNodeId;
    const warpId = this.warpId;
    const atomsDir = this.atomsDir;

    const assertNodeInScope = (nodeId: string): void => {
      if (allowedScope !== undefined && nodeId !== rootNodeId && !allowedScope.has(nodeId)) {
        throw new Error(`FootprintLawViolation: node ${nodeId} is outside the declared read scope.`);
      }
    };

    const listEdgesFor = (nodeId: string): readonly LawpackEdge[] => {
      assertNodeInScope(nodeId);
      const edges: LawpackEdge[] = [];
      if (nodeId === rootNodeId) {
        const sortedPaths = [...snapshotIndex.pathIndex.entries()].sort(([a], [b]) => compareCodeUnits(a, b));
        for (const [virtualPath, meta] of sortedPaths) {
          if (allowedScope !== undefined && !allowedScope.has(meta.nodeId)) {
            continue;
          }
          edges.push(Object.freeze({
            edgeId: computeEdgeId('project-entry', rootNodeId, meta.nodeId, virtualPath),
            edgeKind: 'project-entry',
            fromNodeId: rootNodeId,
            targetNodeId: meta.nodeId,
            virtualPath,
            readOnly: meta.readOnly,
          }));
        }
        return Object.freeze(edges);
      }

      const entry = snapshotIndex.nodeIndex.get(nodeId);
      if (entry === undefined || entry.parentNodeId === null) {
        return Object.freeze([]);
      }
      if (allowedScope !== undefined && !allowedScope.has(entry.parentNodeId)) {
        return Object.freeze([]);
      }
      edges.push(Object.freeze({
        edgeId: computeEdgeId('lineage-parent', nodeId, entry.parentNodeId, entry.meta.virtualPath),
        edgeKind: 'lineage-parent',
        fromNodeId: nodeId,
        targetNodeId: entry.parentNodeId,
        virtualPath: entry.meta.virtualPath,
        readOnly: entry.meta.readOnly,
      }));
      return Object.freeze(edges);
    };

    const view: EchoWarpLawpackView = {
      lawpackId: ECHO_WARP_LAWPACK_ID,
      manifestDigest: ECHO_WARP_LAWPACK_MANIFEST_DIGEST,
      readOnly: true,
      maxWrites: 0,
      warpId,
      rootNodeId,
      basisCommitId,
      basisTick,

      resolvePath(virtualPath: string): LawpackNodeMeta {
        const normalized = validateVirtualPath(virtualPath);
        const found = snapshotIndex.pathIndex.get(normalized);
        if (found === undefined) {
          throw new Error(`Missing WARP node for path: ${normalized}`);
        }
        assertNodeInScope(found.nodeId);
        return found;
      },

      readAtom(query: { readonly nodeId: string; readonly maxBytes?: number }): LawpackAtomResult {
        if (!SHA256_HEX.test(query.nodeId)) {
          throw new Error(`Invalid WARP nodeId: ${String(query.nodeId)}`);
        }
        assertNodeInScope(query.nodeId);
        const entry = snapshotIndex.nodeIndex.get(query.nodeId);
        if (entry === undefined) {
          throw new Error(`Missing WARP atom for node: ${query.nodeId}`);
        }
        if (query.maxBytes !== undefined && (!Number.isSafeInteger(query.maxBytes) || query.maxBytes < 0)) {
          throw new Error('Invalid readAtom maxBytes: must be a non-negative integer.');
        }
        const effectiveLimit =
          viewMaxReadBytes !== undefined && query.maxBytes !== undefined
            ? Math.min(viewMaxReadBytes, query.maxBytes)
            : (query.maxBytes ?? viewMaxReadBytes);
        if (effectiveLimit !== undefined && entry.meta.byteLength > effectiveLimit) {
          throw new Error(
            `AtomByteBoundExceeded: node ${query.nodeId} has ${entry.meta.byteLength} bytes (limit ${effectiveLimit}).`,
          );
        }

        const bytes = readAtomSyncBounded(
          join(atomsDir, `${entry.meta.digest}.bin`),
          entry.meta.digest,
          entry.meta.byteLength,
        );
        return Object.freeze({
          nodeId: query.nodeId,
          warpId,
          digest: entry.meta.digest,
          byteLength: entry.meta.byteLength,
          mediaType: entry.meta.mediaType,
          readOnly: entry.meta.readOnly,
          bytes,
        });
      },

      outgoingEdges(query: { readonly nodeId: string; readonly maxEdges?: number }): readonly LawpackEdge[] {
        if (!SHA256_HEX.test(query.nodeId)) {
          throw new Error(`Invalid WARP nodeId: ${String(query.nodeId)}`);
        }
        if (query.maxEdges !== undefined && (!Number.isSafeInteger(query.maxEdges) || query.maxEdges < 0)) {
          throw new Error('Invalid outgoingEdges maxEdges: must be a non-negative integer.');
        }
        const edges = listEdgesFor(query.nodeId);
        if (query.maxEdges !== undefined && edges.length > query.maxEdges) {
          throw new Error(
            `EdgeBoundExceeded: node ${query.nodeId} has ${edges.length} outgoing edges (limit ${query.maxEdges}).`,
          );
        }
        return edges;
      },

      closure(query: LawpackClosureQuery): LawpackClosureResult {
        if (!SHA256_HEX.test(query.startNodeId)) {
          throw new Error(`Invalid closure startNodeId: ${String(query.startNodeId)}`);
        }
        assertNodeInScope(query.startNodeId);
        if (query.startNodeId !== rootNodeId && !snapshotIndex.nodeIndex.has(query.startNodeId)) {
          throw new Error(`ClosureStartMissing: unknown WARP node ${query.startNodeId}.`);
        }
        const maxDepth = query.maxDepth ?? 8;
        const maxNodes = query.maxNodes ?? 64;
        if (!Number.isSafeInteger(maxDepth) || maxDepth < 0) {
          throw new Error('Invalid closure maxDepth: must be a non-negative integer.');
        }
        if (!Number.isSafeInteger(maxNodes) || maxNodes < 1) {
          throw new Error('Invalid closure maxNodes: must be a positive integer.');
        }

        const visited = new Set<string>([query.startNodeId]);
        const orderedNodes: string[] = [query.startNodeId];
        const collectedEdges: LawpackEdge[] = [];
        const queue: Array<{ readonly nodeId: string; readonly depth: number }> = [
          { nodeId: query.startNodeId, depth: 0 },
        ];
        let truncated = false;

        while (queue.length > 0) {
          const current = queue.shift();
          if (current === undefined) break;
          const edges = listEdgesFor(current.nodeId);
          for (const edge of edges) {
            if (current.depth >= maxDepth) {
              if (!visited.has(edge.targetNodeId)) {
                truncated = true;
                if (query.strictDepth === true) {
                  throw new Error(`ClosureDepthBoundExceeded: reached maxDepth ${maxDepth}.`);
                }
              }
              continue;
            }
            collectedEdges.push(edge);
            if (!visited.has(edge.targetNodeId)) {
              if (visited.size >= maxNodes) {
                throw new Error(`ClosureNodeBoundExceeded: exceeded maxNodes ${maxNodes}.`);
              }
              visited.add(edge.targetNodeId);
              orderedNodes.push(edge.targetNodeId);
              queue.push({ nodeId: edge.targetNodeId, depth: current.depth + 1 });
            }
          }
        }

        return Object.freeze({
          startNodeId: query.startNodeId,
          nodes: Object.freeze(orderedNodes),
          edges: Object.freeze(collectedEdges),
          truncated,
        });
      },
    };

    return Object.freeze(view);
  }
}
