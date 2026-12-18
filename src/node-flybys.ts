import { fileURLToPath } from 'node:url';
import * as meshFiles from './node-bunny.js';
import type { BrailleMesh } from './ui/torus-knot.js';

export async function openFlybyMeshes(configured: readonly string[] = []): Promise<BrailleMesh[]> {
  const bunny = await meshFiles.openBunnyMesh();
  const meshes = bunny === undefined ? [] : [bunny];
  if (!('openMeshFile' in meshFiles)
    || typeof meshFiles.openMeshFile !== 'function') return meshes;

  const assets = process.env['DESK_BUNNY_MESH'] !== undefined ? [] : ['utah-teapot/teapot.ply', 'bennu-asteroid/bennu.glb', 'voyager-probe/voyager.glb'];
  const loadMesh = meshFiles.openMeshFile;
  const open = (path: string): Promise<BrailleMesh> => loadMesh(path);
  const loaded = await Promise.allSettled([...configured.map(open), ...assets.map((asset) => open(fileURLToPath(
    new URL(`../assets/buddies/${asset}`, import.meta.url),
  )))]);
  for (const result of loaded) {
    if (result.status === 'fulfilled') meshes.push(result.value);
  }
  return meshes;
}
