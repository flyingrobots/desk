import { execFile } from 'node:child_process';
import { join } from 'node:path';
import { promisify } from 'node:util';
import type { ProjectFile, ProjectState, Tick, WarpAttachmentRequest } from './project.js';
import { object, RELEASE_HASH, TOOL_NAME } from './pure-tool-protocol.js';

export function warpAttachmentRequestForFile(
  file: Pick<ProjectFile, 'path' | 'revision' | 'author' | 'source'>,
  mediaType = 'text/plain',
  parentNodeId: string | null = null,
): WarpAttachmentRequest {
  return {
    path: file.path,
    revision: file.revision,
    author: file.author,
    mediaType,
    payloadAtomKind: 'raw',
    payload: file.source,
    parentNodeId,
  };
}

export interface FileArtifact {
  executable: string;
  report: string;
  packageId: string;
}

export interface Transaction {
  action: 'files';
  name: 'std-files';
  operations: unknown[];
  delegated: string[];
  attachments?: unknown[];
}

export type ReplacementGrant = (actor: string, path: string, owner: string, invocation: string) => boolean;

export function transaction(actor: string, operations: unknown, invocation: string, state: ProjectState, grant?: ReplacementGrant): Transaction {
  if (!Array.isArray(operations) || operations.length < 1 || operations.length > 16) throw new Error('Invalid file transaction size.');
  const delegated: string[] = [];
  for (const operation of operations) {
    const call = object(operation);
    if (!call || Object.keys(call).some(key => !['op', 'path', 'text', 'destination', 'revision'].includes(key))
      || Object.values(call).some(v => typeof v === 'string' && !v.isWellFormed())) throw new Error('Invalid file operation.');
    const path = call['path'];
    if (grant && call['op'] === 'replace' && typeof path === 'string') {
      const current = state.files.find(f => f.path === path);
      if (current && grant(actor, path, current.owner, invocation)) delegated.push(path);
    }
  }
  return { action: 'files', name: 'std-files', operations, delegated };
}

function nameFor(path: string) {
  const stem = path.slice(0, -7);
  return path.endsWith('.ambyte') && TOOL_NAME.test(stem) ? stem : '/' + path;
}

function decodeResult(value: unknown) {
  const row = object(value);
  const path = row?.['path'];
  const source = row?.['text'];
  const revision = row?.['revision'];
  const patch = row?.['patch'];
  if (!row || typeof path !== 'string' || typeof source !== 'string' || typeof revision !== 'number'
    || !Number.isSafeInteger(revision) || revision < 1 || typeof patch !== 'string' || !RELEASE_HASH.test(patch)) {
    throw new Error('Invalid Echo attachment result.');
  }
  return { path, source, revision, patch, row };
}

export async function evaluateFiles(kit: string | undefined, state: ProjectState, change: Transaction, actor: string, invocation: string, artifact?: FileArtifact) {
  if (!kit) throw new Error('Project files require std.files.');
  const history = state.history.map(f => {
    const parent = f.parent && state.history.find(other => other.name === f.parent?.name && other.revision === f.parent.revision);
    return { path: f.path, revision: f.revision, text: f.source, owner: f.owner, creator: f.creator,
      ...(parent && { parent: { path: parent.path, revision: parent.revision } }) };
  });
  const request = JSON.stringify({ project: state.name, actor, invocation, basis: state.ticks.at(-1)?.commitId ?? '',
    history, artifact, operations: change.operations, delegated: change.delegated });
  if (Buffer.byteLength(request) > 8_388_608) throw new Error('Project exceeds the file transaction limit.');
  const child = promisify(execFile)(join(kit, 'files', 'std-files'), [], { timeout: 8000, maxBuffer: 8_388_608, env: {} });
  child.child.stdin?.on('error', () => { /* A failed child cannot return a valid transaction. */ });
  child.child.stdin?.end(request);
  const raw: unknown = JSON.parse((await child).stdout);
  if (!Array.isArray(raw) || raw.length !== change.operations.length) throw new Error('Incomplete Echo file transaction.');
  return filePublication(state, raw, actor);
}

export function filePublication(state: ProjectState, raw: unknown[], actor: string) {
  const results = raw.map(decodeResult);
  return {
    rows: raw,
    references() {
      return results.map(({ row, path, revision }) => {
        const file = state.history.find(f => f.path === path && f.revision === revision);
        if (!file) throw new Error('Missing committed file reference.');
        return { ...row, project: state.name, node: file.attachment?.node,
          commit: file.attachment?.commit ?? state.ticks[file.tick - 1]?.commitId };
      });
    },
    publish(tick: Tick) {
      for (const { path, source, revision, patch, row } of results) {
        if (row['op'] === 'read') continue;
        const node = row['node'];
        const creator = row['creator'];
        const owner = row['owner'];
        if (typeof node !== 'string' || !RELEASE_HASH.test(node) || typeof creator !== 'string'
          || typeof owner !== 'string' || row['author'] !== actor) throw new Error('Invalid Echo revision.');
        const basis = object(row['parent']);
        const parent = basis && state.history.find(f => f.path === basis['path'] && f.revision === basis['revision']);
        if (basis && !parent) throw new Error('Missing attachment parent.');
        const file: ProjectFile = { name: nameFor(path), path, source, revision, author: actor, creator, owner,
          comments: [], tick: state.ticks.length + 1,
          attachment: { patch, node, commit: tick.commitId, parent: parent?.attachment?.commit ?? (parent ? state.ticks[parent.tick - 1]?.commitId : null) ?? null, parentNode: parent?.attachment?.node ?? null },
          ...(parent ? { parent: { name: parent.name, revision: parent.revision } } : {}) };
        const index = state.files.findIndex(f => f.path === path);
        if (index < 0) state.files.push(file);
        else state.files[index] = file;
        state.history.push(file);
      }
    },
  };
}
