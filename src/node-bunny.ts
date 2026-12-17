import { readFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { cross, type BrailleMesh, type Triangle, type Vec3 } from './ui/torus-knot.js';

// Stanford Bunny, Stanford Computer Graphics Laboratory, Stanford 3D Scanning Repository.
// https://graphics.stanford.edu/data/3Dscanrep/
export function parseBunnyMesh(ply: string): BrailleMesh {
  const lines = ply.trim().split(/\r?\n/u);
  const vertexCount = Number(/^element vertex (\d+)$/mu.exec(ply)?.[1]);
  const faceCount = Number(/^element face (\d+)$/mu.exec(ply)?.[1]);
  const data = lines.indexOf('end_header') + 1;
  if (lines[0] !== 'ply' || lines[1] !== 'format ascii 1.0' || data === 0
    || !(vertexCount > 0) || !(faceCount > 0) || lines.length !== data + vertexCount + faceCount) {
    throw new Error('Expected an ASCII PLY mesh.');
  }

  const positions = lines.slice(data, data + vertexCount).map((line): Vec3 => {
    const [x, y, z] = line.trim().split(/\s+/u).map(Number);
    if (x === undefined || y === undefined || z === undefined || ![x, y, z].every(Number.isFinite)) {
      throw new Error('Expected a finite vertex position.');
    }
    return [x, y, z];
  });
  const axes = ([0, 1, 2] as const).map((axis) => {
    const values = positions.map((point) => point[axis]);
    const low = Math.min(...values);
    const high = Math.max(...values);
    return { midpoint: (low + high) / 2, span: high - low };
  });
  const scale = 3.2 / Math.max(...axes.map(({ span }) => span));
  const normals = positions.map(() => ({ x: 0, y: 0, z: 0 }));
  const triangles = lines.slice(data + vertexCount).map((line): Triangle => {
    const [count, i, j, k] = line.trim().split(/\s+/u).map(Number);
    const a = positions[i ?? -1], b = positions[j ?? -1], c = positions[k ?? -1];
    if (count !== 3 || i === undefined || j === undefined || k === undefined || !a || !b || !c) {
      throw new Error('Expected a triangle with three valid indices.');
    }
    const [nx, ny, nz] = cross([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    for (const index of [i, j, k]) {
      const normal = normals[index];
      if (normal === undefined) continue;
      normal.x += nx;
      normal.y += ny;
      normal.z += nz;
    }
    return [i, j, k];
  });
  const vertices = positions.map(([x, y, z], index): BrailleMesh['vertices'][number] => {
    const normal = normals[index] ?? { x: 0, y: 0, z: 0 };
    const length = Math.hypot(normal.x, normal.y, normal.z) || 1;
    return {
      position: [(x - (axes[0]?.midpoint ?? 0)) * scale, (y - (axes[1]?.midpoint ?? 0)) * scale,
        (z - (axes[2]?.midpoint ?? 0)) * scale],
      normal: [normal.x / length, normal.y / length, normal.z / length],
    };
  });
  return { vertices, triangles };
}

export async function openBunnyMesh(): Promise<BrailleMesh | undefined> {
  const source = process.env['DESK_BUNNY_MESH'];
  const paths = source === undefined ? [
    join(homedir(), 'git/lumen/assets/stanford-bunny/bun_zipper_res3.ply'),
    join(homedir(), 'git/geordi/fixtures/render-everywhere/assets/stanford-bunny/bun_zipper_res3.ply'),
  ] : [source];
  for (const path of paths) {
    try {
      return parseBunnyMesh(await readFile(path, 'utf8'));
    } catch (error) {
      if (source !== undefined) throw error;
    }
  }
  return undefined;
}
