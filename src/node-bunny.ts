import { readFileSync } from 'node:fs';
import { readFile as readFileAsync } from 'node:fs/promises';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { parseGltfDocument, parseMeshBuffer, parsePlyMesh } from './mesh-loader.js';
import type { BrailleMesh } from './ui/torus-knot.js';

// Stanford Bunny, Stanford Computer Graphics Laboratory, Stanford 3D Scanning Repository.
// https://graphics.stanford.edu/data/3Dscanrep/
export { parsePlyMesh as parseBunnyMesh };

function decodeDataUri(uri: string): Uint8Array {
  const comma = uri.indexOf(',');
  if (comma === -1) throw new Error('Invalid data URI in glTF buffer.');
  const header = uri.slice(0, comma);
  const payload = uri.slice(comma + 1);
  return header.includes(';base64')
    ? Buffer.from(payload, 'base64')
    : Buffer.from(decodeURIComponent(payload), 'utf8');
}

export async function openMeshFile(path: string): Promise<BrailleMesh> {
  const buffer = await readFileAsync(path);
  if (path.toLowerCase().endsWith('.gltf')) {
    const gltf: unknown = JSON.parse(buffer.toString('utf8'));
    const baseDir = dirname(path);
    const cache = new Map<number, Uint8Array>();
    const buffers = (typeof gltf === 'object' && gltf !== null && 'buffers' in gltf && Array.isArray(gltf.buffers))
      ? gltf.buffers
      : [];
    return parseGltfDocument(gltf, (index) => {
      const cached = cache.get(index);
      if (cached !== undefined) return cached;
      const entry = buffers[index];
      const uri = (typeof entry === 'object' && entry !== null && 'uri' in entry && typeof entry.uri === 'string')
        ? entry.uri
        : undefined;
      if (uri === undefined) {
        throw new Error(`Missing URI for glTF buffer at index ${index}.`);
      }
      const loaded = uri.startsWith('data:')
        ? decodeDataUri(uri)
        : readFileSync(resolve(baseDir, uri));
      cache.set(index, loaded);
      return loaded;
    });
  }
  return parseMeshBuffer(buffer, path);
}

export async function openBunnyMesh(): Promise<BrailleMesh | undefined> {
  const source = process.env['DESK_BUNNY_MESH'];
  const paths = source === undefined ? [
    join(homedir(), 'git/lumen/assets/stanford-bunny/bun_zipper_res3.ply'),
    join(homedir(), 'git/geordi/fixtures/render-everywhere/assets/stanford-bunny/bun_zipper_res3.ply'),
    resolve('assets/buddies/utah-teapot/teapot.ply'),
    resolve('assets/buddies/bennu-asteroid/bennu.glb'),
  ] : [source];
  for (const path of paths) {
    try {
      return await openMeshFile(path);
    } catch (error) {
      if (source !== undefined) throw error;
    }
  }
  return undefined;
}
