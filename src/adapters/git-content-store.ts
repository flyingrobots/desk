import { execFile } from 'node:child_process';
import { lstat, mkdir, mkdtemp, readFile, realpath, rename, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import GitCAS, { PageHandle } from '@git-stunts/git-cas';
import { CASKey, type ContentStore } from '../ports/content-store.js';

const git = promisify(execFile);
const marker = 'desk-content-store-v1\n';
const gitOptions = { env: { PATH: process.env['PATH'] }, timeout: 10_000 };
const exists = async (path: string) => {
  try { return await lstat(path); }
  catch (error) {
    if (error instanceof Error && 'code' in error && error.code === 'ENOENT') return undefined;
    throw error;
  }
};

// Install a complete, empty bare repository atomically. Never initialize an
// existing directory, discover a parent repository or inherit GIT_DIR.
async function initialize(root: string, path: string): Promise<void> {
  await mkdir(root, { recursive: true, mode: 0o700 });
  const stage = await mkdtemp(join(root, '.desk-cas-'));
  try {
    await git('git', ['init', '--quiet', '--bare', stage], gitOptions);
    await writeFile(join(stage, 'desk-format'), marker, { flag: 'wx', mode: 0o600 });
    try { await rename(stage, path); }
    catch (error) {
      // Another process may have installed its sidecar first. Validate it below.
      if (!(error instanceof Error && 'code' in error &&
        (error.code === 'EEXIST' || error.code === 'ENOTEMPTY'))) throw error;
    }
  } finally { await rm(stage, { recursive: true, force: true }); }
}

async function sidecar(root: string, create: boolean): Promise<string> {
  const path = join(root, 'content.git');
  if (create && !await exists(path)) await initialize(root, path);
  if (!(await exists(path))?.isDirectory() ||
    !(await exists(join(path, 'desk-format')))?.isFile() ||
    await readFile(join(path, 'desk-format'), 'utf8') !== marker ||
    !(await exists(join(path, 'objects')))?.isDirectory() ||
    !(await exists(join(path, 'refs')))?.isDirectory() ||
    await exists(join(path, '.git')) || await exists(join(path, 'commondir')) ||
    await exists(join(path, 'objects', 'info', 'alternates'))) {
    throw new Error('Missing or invalid Desk CAS sidecar.');
  }
  const cwd = await realpath(path);
  const { stdout } = await git('git', ['--git-dir', cwd, 'rev-parse', '--is-bare-repository'], gitOptions);
  if (stdout.trim() !== 'true') throw new Error('Desk CAS requires a bare sidecar.');
  return cwd;
}

// One small root set per key avoids scanning unrelated files on every read.
const refFor = (key: CASKey) => 'refs/cas/rootsets/desk/' + key.encode();

async function readPinned(cas: GitCAS, key: CASKey): Promise<Uint8Array> {
  const roots = await cas.rootSets.open({ ref: refFor(key) });
  const entry = (await roots.list()).find(row => row.name === 'content');
  if (entry?.type !== 'blob' || entry.retention !== 'pinned') throw new Error('Missing pinned CAS content.');
  const bytes = await cas.pages.get({ handle: new PageHandle({ oid: entry.oid }) });
  key.verify(bytes);
  return bytes;
}

export class GitContentStore implements ContentStore {
  constructor(private readonly root: string) {}

  async put(bytes: Uint8Array): Promise<CASKey> {
    const source = Uint8Array.from(bytes);
    const key = CASKey.fromBytes(source);
    const cas = await GitCAS.open({ cwd: await sidecar(this.root, true) });
    try {
      const ref = refFor(key);
      const roots = await cas.rootSets.open({ ref });
      if (!await roots.contains('content')) {
        const { handle } = await cas.pages.put({ source });
        await cas.retention.retain({ handle, root: { ref, name: 'content' }, policy: 'pinned' });
      }
      await readPinned(cas, key);
      return key;
    } finally { await cas.close(); }
  }

  async get(key: CASKey): Promise<Uint8Array> {
    const cas = await GitCAS.open({ cwd: await sidecar(this.root, false) });
    try { return await readPinned(cas, key); }
    finally { await cas.close(); }
  }
}
