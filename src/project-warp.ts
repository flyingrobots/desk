import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { appendFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

export interface ReadOnlyFileMapping {
  readonly virtualPath: string;
  readonly hostPath: string;
}

export interface WarpAttachmentInput {
  readonly actor: string;
  readonly path: string;
  readonly mediaType: string;
  readonly payload: string | Uint8Array;
}

export interface WarpAttachmentRecord {
  readonly kind: 'attachment';
  readonly tick: number;
  readonly actor: string;
  readonly path: string;
  readonly mediaType: string;
  readonly digest: string;
  readonly nodeId: string;
  readonly commitId: string;
  readonly previousCommitId: string;
}

export interface WarpDiskSnapshotRecord {
  readonly kind: 'disk-snapshot';
  readonly tick: number;
  readonly virtualPath: string;
  readonly digest: string;
  readonly nodeId: string;
  readonly commitId: string;
  readonly previousCommitId: string;
}

export type WarpReceiptRecord = WarpAttachmentRecord | WarpDiskSnapshotRecord;

export interface ProjectWarpState {
  readonly projectName: string;
  readonly attachments: readonly WarpAttachmentRecord[];
  readonly readOnlyFiles: readonly WarpDiskSnapshotRecord[];
  readonly ticks: readonly WarpReceiptRecord[];
}

export interface LawpackEdge {
  readonly edgeId: string;
  readonly fromNodeId: string;
  readonly targetNodeId: string;
  readonly virtualPath: string;
  readonly readOnly: boolean;
}

const sha256Hex = (data: string | Uint8Array): string =>
  createHash('sha256').update(data).digest('hex');

function normalizeVirtualPath(raw: string): string {
  const trimmed = raw.replace(/^\/+/u, '').replace(/\\/gu, '/');
  if (!trimmed || trimmed.split('/').some((seg) => seg === '' || seg === '.' || seg === '..')) {
    throw new Error(`Invalid virtual project path: ${raw}`);
  }
  return trimmed;
}

export class ProjectWarpStore {
  private readonly configuredReadOnly = new Map<string, string>();
  private readonly receiptsPath: string;
  private readonly atomsDir: string;
  private readonly rootNodeId: string;
  private ticks: WarpReceiptRecord[] = [];
  private attachments: WarpAttachmentRecord[] = [];
  private readOnlyLatest = new Map<string, WarpDiskSnapshotRecord>();
  private nodeIndex = new Map<string, { virtualPath: string; digest: string; readOnly: boolean }>();
  private pathIndex = new Map<string, { nodeId: string; readOnly: boolean; digest: string }>();

  constructor(
    root: string,
    private readonly projectName = 'desk',
  ) {
    this.receiptsPath = join(root, 'warp-receipts.jsonl');
    this.atomsDir = join(root, 'warp-atoms');
    this.rootNodeId = sha256Hex(`echo.warp@1:root:${projectName}`);
  }

  private nodeIdFor(kind: 'attachment' | 'readonly', virtualPath: string): string {
    return sha256Hex(`echo.warp@1:node:${this.projectName}:${kind}:${virtualPath}`);
  }

  private commitIdFor(
    previousCommitId: string,
    kind: string,
    virtualPath: string,
    digest: string,
    actor: string,
  ): string {
    return sha256Hex(`${previousCommitId}|${kind}|${virtualPath}|${digest}|${actor}`);
  }

  private async ensureStorage(): Promise<void> {
    await mkdir(this.atomsDir, { recursive: true, mode: 0o700 });
  }

  private async writeAtom(bytes: Uint8Array): Promise<string> {
    await this.ensureStorage();
    const digest = sha256Hex(bytes);
    await writeFile(join(this.atomsDir, `${digest}.bin`), bytes, { mode: 0o600 });
    return digest;
  }

  private async readAtomBytes(digest: string): Promise<Buffer> {
    const bytes = await readFile(join(this.atomsDir, `${digest}.bin`));
    if (sha256Hex(bytes) !== digest) {
      throw new Error(`Corrupted WARP atom digest for ${digest}`);
    }
    return bytes;
  }

  private indexRecord(record: WarpReceiptRecord): void {
    const isReadOnly = record.kind === 'disk-snapshot';
    const virtualPath = isReadOnly ? record.virtualPath : record.path;
    this.nodeIndex.set(record.nodeId, { virtualPath, digest: record.digest, readOnly: isReadOnly });
    this.pathIndex.set(virtualPath, { nodeId: record.nodeId, readOnly: isReadOnly, digest: record.digest });
    if (isReadOnly) {
      this.readOnlyLatest.set(virtualPath, record);
    } else {
      this.attachments.push(record);
    }
    this.ticks.push(record);
  }

  private state(): ProjectWarpState {
    return {
      projectName: this.projectName,
      attachments: [...this.attachments],
      readOnlyFiles: [...this.readOnlyLatest.values()],
      ticks: [...this.ticks],
    };
  }

  async configureReadOnlyFiles(entries: readonly ReadOnlyFileMapping[]): Promise<void> {
    for (const entry of entries) {
      const virtualPath = normalizeVirtualPath(entry.virtualPath);
      this.configuredReadOnly.set(virtualPath, entry.hostPath);
    }
    await this.snapshotDiskFiles();
  }

  async snapshotDiskFiles(): Promise<ProjectWarpState> {
    await this.ensureStorage();
    for (const [virtualPath, hostPath] of this.configuredReadOnly.entries()) {
      const bytes = await readFile(hostPath);
      const digest = sha256Hex(bytes);
      const prev = this.readOnlyLatest.get(virtualPath);
      if (prev && prev.digest === digest) continue;
      await this.writeAtom(bytes);
      const previousCommitId = this.ticks.at(-1)?.commitId ?? '';
      const nodeId = this.nodeIdFor('readonly', virtualPath);
      const commitId = this.commitIdFor(previousCommitId, 'disk-snapshot', virtualPath, digest, 'host:readonly');
      const record: WarpDiskSnapshotRecord = {
        kind: 'disk-snapshot',
        tick: this.ticks.length + 1,
        virtualPath,
        digest,
        nodeId,
        commitId,
        previousCommitId,
      };
      await appendFile(this.receiptsPath, `${JSON.stringify(record)}\n`, { mode: 0o600 });
      this.indexRecord(record);
    }
    return this.state();
  }

  async recordAttachment(input: WarpAttachmentInput): Promise<WarpAttachmentRecord> {
    const virtualPath = normalizeVirtualPath(input.path);
    if (this.configuredReadOnly.has(virtualPath) || this.readOnlyLatest.has(virtualPath)) {
      throw new Error(`Cannot write to read-only projected file: ${virtualPath}`);
    }
    const bytes = typeof input.payload === 'string' ? Buffer.from(input.payload, 'utf8') : Buffer.from(input.payload);
    const digest = await this.writeAtom(bytes);
    const previousCommitId = this.ticks.at(-1)?.commitId ?? '';
    const nodeId = this.nodeIdFor('attachment', virtualPath);
    const commitId = this.commitIdFor(previousCommitId, 'attachment', virtualPath, digest, input.actor);
    const record: WarpAttachmentRecord = {
      kind: 'attachment',
      tick: this.ticks.length + 1,
      actor: input.actor,
      path: virtualPath,
      mediaType: input.mediaType,
      digest,
      nodeId,
      commitId,
      previousCommitId,
    };
    await appendFile(this.receiptsPath, `${JSON.stringify(record)}\n`, { mode: 0o600 });
    this.indexRecord(record);
    return record;
  }

  async open(): Promise<ProjectWarpState> {
    this.ticks = [];
    this.attachments = [];
    this.readOnlyLatest.clear();
    this.nodeIndex.clear();
    this.pathIndex.clear();

    let raw: string;
    try {
      raw = await readFile(this.receiptsPath, 'utf8');
    } catch (err) {
      if ((err as NodeJS.ErrnoException).code === 'ENOENT') {
        return this.state();
      }
      throw err;
    }

    const lines = raw.split('\n').filter((line) => line.trim().length > 0);
    for (const line of lines) {
      const record = JSON.parse(line) as WarpReceiptRecord;
      const previousCommitId = this.ticks.at(-1)?.commitId ?? '';
      if (record.previousCommitId !== previousCommitId || record.tick !== this.ticks.length + 1) {
        throw new Error('WARP receipt causal chain mismatch.');
      }
      const virtualPath = record.kind === 'disk-snapshot' ? record.virtualPath : record.path;
      const actor = record.kind === 'disk-snapshot' ? 'host:readonly' : record.actor;
      const expectedCommit = this.commitIdFor(previousCommitId, record.kind, virtualPath, record.digest, actor);
      if (record.commitId !== expectedCommit) {
        throw new Error(`WARP receipt commit digest mismatch at tick ${record.tick}.`);
      }
      await this.readAtomBytes(record.digest);
      this.indexRecord(record);
    }
    return this.state();
  }

  lawpackView() {
    const self = this;
    return {
      rootNodeId: self.rootNodeId,
      resolvePath(virtualPath: string) {
        const normalized = normalizeVirtualPath(virtualPath);
        const found = self.pathIndex.get(normalized);
        if (!found) {
          throw new Error(`Missing WARP node for path: ${normalized}`);
        }
        return found;
      },
      readAtom(query: { readonly nodeId: string }) {
        const entry = self.nodeIndex.get(query.nodeId);
        if (!entry) {
          throw new Error(`Missing WARP atom for node: ${query.nodeId}`);
        }
        return {
          nodeId: query.nodeId,
          bytes: readFileSync(join(self.atomsDir, `${entry.digest}.bin`)),
        };
      },
      outgoingEdges(query: { readonly nodeId: string }): readonly LawpackEdge[] {
        if (query.nodeId !== self.rootNodeId) return [];
        return [...self.pathIndex.entries()].map(([virtualPath, meta]) => ({
          edgeId: sha256Hex(`echo.warp@1:edge:${self.rootNodeId}:${meta.nodeId}`),
          fromNodeId: self.rootNodeId,
          targetNodeId: meta.nodeId,
          virtualPath,
          readOnly: meta.readOnly,
        }));
      },
    };
  }
}
