import { cross, type BrailleMesh, type Triangle, type Vec3 } from './ui/torus-knot.js';

const TARGET_SPAN = 3.2;

export function buildBrailleMesh(
  positions: readonly Vec3[],
  triangles: readonly Triangle[],
  providedNormals?: readonly Vec3[],
): BrailleMesh {
  if (positions.length === 0 || triangles.length === 0) {
    throw new Error('Expected a non-empty mesh with at least one vertex and triangle.');
  }
  const axes = ([0, 1, 2] as const).map((axis) => {
    let low = Infinity;
    let high = -Infinity;
    for (const point of positions) {
      const value = point[axis];
      if (value < low) low = value;
      if (value > high) high = value;
    }
    return { midpoint: (low + high) / 2, span: high - low };
  });
  const maxSpan = Math.max(...axes.map(({ span }) => span));
  const scale = maxSpan > 0 ? TARGET_SPAN / maxSpan : 1;

  const computedNormals = providedNormals
    ? undefined
    : positions.map(() => ({ x: 0, y: 0, z: 0 }));

  if (computedNormals !== undefined) {
    for (const [i, j, k] of triangles) {
      const a = positions[i];
      const b = positions[j];
      const c = positions[k];
      if (!a || !b || !c) {
        throw new Error('Expected a triangle with three valid indices.');
      }
      const [nx, ny, nz] = cross(
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
      );
      for (const index of [i, j, k]) {
        const normal = computedNormals[index];
        if (normal === undefined) continue;
        normal.x += nx;
        normal.y += ny;
        normal.z += nz;
      }
    }
  }

  const midX = axes[0]?.midpoint ?? 0;
  const midY = axes[1]?.midpoint ?? 0;
  const midZ = axes[2]?.midpoint ?? 0;

  const vertices = positions.map(([x, y, z], index): BrailleMesh['vertices'][number] => {
    const rawNormal = providedNormals?.[index];
    const accNormal = computedNormals?.[index];
    const nx = rawNormal ? rawNormal[0] : (accNormal?.x ?? 0);
    const ny = rawNormal ? rawNormal[1] : (accNormal?.y ?? 0);
    const nz = rawNormal ? rawNormal[2] : (accNormal?.z ?? 0);
    const length = Math.hypot(nx, ny, nz) || 1;
    return {
      position: [(x - midX) * scale, (y - midY) * scale, (z - midZ) * scale],
      normal: [nx / length, ny / length, nz / length],
    };
  });

  return { vertices, triangles };
}

export function parsePlyMesh(ply: string): BrailleMesh {
  const lines = ply.trim().split(/\r?\n/u);
  const vertexCount = Number(/^element vertex (\d+)$/mu.exec(ply)?.[1]);
  const faceCount = Number(/^element face (\d+)$/mu.exec(ply)?.[1]);
  const data = lines.indexOf('end_header') + 1;
  if (
    lines[0] !== 'ply'
    || lines[1] !== 'format ascii 1.0'
    || data === 0
    || !(vertexCount > 0)
    || !(faceCount > 0)
    || lines.length !== data + vertexCount + faceCount
  ) {
    throw new Error('Expected an ASCII PLY mesh.');
  }

  const positions = lines.slice(data, data + vertexCount).map((line): Vec3 => {
    const [x, y, z] = line.trim().split(/\s+/u).map(Number);
    if (x === undefined || y === undefined || z === undefined || ![x, y, z].every(Number.isFinite)) {
      throw new Error('Expected a finite vertex position.');
    }
    return [x, y, z];
  });

  const triangles = lines.slice(data + vertexCount).map((line): Triangle => {
    const [count, i, j, k] = line.trim().split(/\s+/u).map(Number);
    const a = positions[i ?? -1];
    const b = positions[j ?? -1];
    const c = positions[k ?? -1];
    if (count !== 3 || i === undefined || j === undefined || k === undefined || !a || !b || !c) {
      throw new Error('Expected a triangle with three valid indices.');
    }
    return [i, j, k];
  });

  return buildBrailleMesh(positions, triangles);
}

export function parseObjMesh(obj: string): BrailleMesh {
  const positions: Vec3[] = [];
  const rawNormals: Vec3[] = [];
  const vertexNormals: ({ x: number; y: number; z: number } | undefined)[] = [];
  const triangles: Triangle[] = [];

  for (const rawLine of obj.split(/\r?\n/u)) {
    const line = rawLine.trim();
    if (line === '' || line.startsWith('#')) continue;
    const parts = line.split(/\s+/u);
    const keyword = parts[0];

    if (keyword === 'v') {
      const x = Number(parts[1]);
      const y = Number(parts[2]);
      const z = Number(parts[3]);
      if (![x, y, z].every(Number.isFinite)) {
        throw new Error('Expected a finite OBJ vertex position.');
      }
      positions.push([x, y, z]);
      vertexNormals.push(undefined);
    } else if (keyword === 'vn') {
      const x = Number(parts[1]);
      const y = Number(parts[2]);
      const z = Number(parts[3]);
      if (![x, y, z].every(Number.isFinite)) {
        throw new Error('Expected a finite OBJ vertex normal.');
      }
      rawNormals.push([x, y, z]);
    } else if (keyword === 'f') {
      const faceIndices: number[] = [];
      for (const token of parts.slice(1)) {
        const [vStr, , vnStr] = token.split('/');
        const vRaw = Number(vStr);
        if (!Number.isInteger(vRaw) || vRaw === 0) {
          throw new Error(`Invalid OBJ face vertex index: ${token}`);
        }
        const vIndex = vRaw > 0 ? vRaw - 1 : positions.length + vRaw;
        if (vIndex < 0 || vIndex >= positions.length) {
          throw new Error(`OBJ vertex index out of range: ${token}`);
        }
        if (vnStr !== undefined && vnStr !== '') {
          const vnRaw = Number(vnStr);
          if (Number.isInteger(vnRaw) && vnRaw !== 0) {
            const vnIndex = vnRaw > 0 ? vnRaw - 1 : rawNormals.length + vnRaw;
            const vn = rawNormals[vnIndex];
            if (vn !== undefined) {
              const current = vertexNormals[vIndex] ?? { x: 0, y: 0, z: 0 };
              current.x += vn[0];
              current.y += vn[1];
              current.z += vn[2];
              vertexNormals[vIndex] = current;
            }
          }
        }
        faceIndices.push(vIndex);
      }
      for (let i = 1; i + 1 < faceIndices.length; i += 1) {
        const a = faceIndices[0];
        const b = faceIndices[i];
        const c = faceIndices[i + 1];
        if (a !== undefined && b !== undefined && c !== undefined) {
          triangles.push([a, b, c]);
        }
      }
    }
  }

  const hasNormals = vertexNormals.some((n) => n !== undefined);
  const providedNormals = hasNormals
    ? vertexNormals.map((n): Vec3 => (n ? [n.x, n.y, n.z] : [0, 0, 1]))
    : undefined;

  return buildBrailleMesh(positions, triangles, providedNormals);
}

function isAsciiStl(buffer: Uint8Array): boolean {
  const head = Buffer.from(buffer.subarray(0, Math.min(256, buffer.length))).toString('utf8').trimStart();
  if (!head.startsWith('solid')) return false;
  if (buffer.byteLength >= 84) {
    const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
    const count = view.getUint32(80, true);
    if (84 + count * 50 === buffer.byteLength) return false;
  }
  return head.includes('facet') || head.includes('endsolid');
}

export function parseStlMesh(buffer: Uint8Array): BrailleMesh {
  const positions: Vec3[] = [];
  const triangles: Triangle[] = [];

  if (isAsciiStl(buffer)) {
    const text = Buffer.from(buffer).toString('utf8');
    const vertexRe = /^\s*vertex\s+(\S+)\s+(\S+)\s+(\S+)/gmu;
    let current: Vec3[] = [];
    for (const match of text.matchAll(vertexRe)) {
      const x = Number(match[1]);
      const y = Number(match[2]);
      const z = Number(match[3]);
      if (![x, y, z].every(Number.isFinite)) {
        throw new Error('Expected a finite ASCII STL vertex.');
      }
      current.push([x, y, z]);
      if (current.length === 3) {
        const base = positions.length;
        positions.push(current[0]!, current[1]!, current[2]!);
        triangles.push([base, base + 1, base + 2]);
        current = [];
      }
    }
    return buildBrailleMesh(positions, triangles);
  }

  if (buffer.byteLength < 84) {
    throw new Error('Expected a valid binary STL mesh.');
  }
  const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
  const triangleCount = view.getUint32(80, true);
  if (buffer.byteLength < 84 + triangleCount * 50) {
    throw new Error('Truncated binary STL mesh.');
  }
  for (let i = 0; i < triangleCount; i += 1) {
    const baseOffset = 84 + i * 50;
    const baseIndex = positions.length;
    for (let v = 0; v < 3; v += 1) {
      const offset = baseOffset + 12 + v * 12;
      positions.push([
        view.getFloat32(offset, true),
        view.getFloat32(offset + 4, true),
        view.getFloat32(offset + 8, true),
      ]);
    }
    triangles.push([baseIndex, baseIndex + 1, baseIndex + 2]);
  }
  return buildBrailleMesh(positions, triangles);
}

type Mat4 = readonly [
  number, number, number, number,
  number, number, number, number,
  number, number, number, number,
  number, number, number, number,
];

const IDENTITY_MAT4: Mat4 = [
  1, 0, 0, 0,
  0, 1, 0, 0,
  0, 0, 1, 0,
  0, 0, 0, 1,
];

function multiplyMat4(a: Mat4, b: Mat4): Mat4 {
  const out = new Array<number>(16).fill(0);
  for (let col = 0; col < 4; col += 1) {
    for (let row = 0; row < 4; row += 1) {
      let sum = 0;
      for (let k = 0; k < 4; k += 1) {
        sum += (a[k * 4 + row] ?? 0) * (b[col * 4 + k] ?? 0);
      }
      out[col * 4 + row] = sum;
    }
  }
  return [
    out[0]!, out[1]!, out[2]!, out[3]!,
    out[4]!, out[5]!, out[6]!, out[7]!,
    out[8]!, out[9]!, out[10]!, out[11]!,
    out[12]!, out[13]!, out[14]!, out[15]!,
  ];
}

function trsToMat4(
  t: readonly number[] | undefined,
  r: readonly number[] | undefined,
  s: readonly number[] | undefined,
): Mat4 {
  const tx = t?.[0] ?? 0;
  const ty = t?.[1] ?? 0;
  const tz = t?.[2] ?? 0;
  const qx = r?.[0] ?? 0;
  const qy = r?.[1] ?? 0;
  const qz = r?.[2] ?? 0;
  const qw = r?.[3] ?? 1;
  const sx = s?.[0] ?? 1;
  const sy = s?.[1] ?? 1;
  const sz = s?.[2] ?? 1;

  const x2 = qx + qx;
  const y2 = qy + qy;
  const z2 = qz + qz;
  const xx = qx * x2;
  const xy = qx * y2;
  const xz = qx * z2;
  const yy = qy * y2;
  const yz = qy * z2;
  const zz = qz * z2;
  const wx = qw * x2;
  const wy = qw * y2;
  const wz = qw * z2;

  return [
    (1 - (yy + zz)) * sx, (xy + wz) * sx, (xz - wy) * sx, 0,
    (xy - wz) * sy, (1 - (xx + zz)) * sy, (yz + wx) * sy, 0,
    (xz + wy) * sz, (yz - wx) * sz, (1 - (xx + yy)) * sz, 0,
    tx, ty, tz, 1,
  ];
}

function transformPoint(m: Mat4, [x, y, z]: Vec3): Vec3 {
  return [
    m[0] * x + m[4] * y + m[8] * z + m[12],
    m[1] * x + m[5] * y + m[9] * z + m[13],
    m[2] * x + m[6] * y + m[10] * z + m[14],
  ];
}

function transformNormal(m: Mat4, [x, y, z]: Vec3): Vec3 {
  const c00 = m[5] * m[10] - m[9] * m[6];
  const c01 = m[9] * m[2] - m[1] * m[10];
  const c02 = m[1] * m[6] - m[5] * m[2];
  const c10 = m[8] * m[6] - m[4] * m[10];
  const c11 = m[0] * m[10] - m[8] * m[2];
  const c12 = m[4] * m[2] - m[0] * m[6];
  const c20 = m[4] * m[9] - m[8] * m[5];
  const c21 = m[8] * m[1] - m[0] * m[9];
  const c22 = m[0] * m[5] - m[4] * m[1];
  const nx = c00 * x + c10 * y + c20 * z;
  const ny = c01 * x + c11 * y + c21 * z;
  const nz = c02 * x + c12 * y + c22 * z;
  const len = Math.hypot(nx, ny, nz) || 1;
  return [nx / len, ny / len, nz / len];
}

interface GltfAccessor {
  readonly bufferView?: number;
  readonly byteOffset?: number;
  readonly componentType: number;
  readonly count: number;
  readonly type: string;
  readonly normalized?: boolean;
}

interface GltfBufferView {
  readonly buffer: number;
  readonly byteOffset?: number;
  readonly byteLength: number;
  readonly byteStride?: number;
}

interface GltfPrimitive {
  readonly attributes: Readonly<Record<string, number>>;
  readonly indices?: number;
  readonly mode?: number;
}

interface GltfMesh {
  readonly primitives: readonly GltfPrimitive[];
}

interface GltfNode {
  readonly mesh?: number;
  readonly children?: readonly number[];
  readonly matrix?: readonly number[];
  readonly translation?: readonly number[];
  readonly rotation?: readonly number[];
  readonly scale?: readonly number[];
}

interface GltfDocument {
  readonly extensionsRequired?: readonly string[];
  readonly scene?: number;
  readonly scenes?: readonly { readonly nodes?: readonly number[] }[];
  readonly nodes?: readonly GltfNode[];
  readonly meshes?: readonly GltfMesh[];
  readonly accessors?: readonly GltfAccessor[];
  readonly bufferViews?: readonly GltfBufferView[];
  readonly buffers?: readonly { readonly uri?: string; readonly byteLength: number }[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function readGltfComponent(view: DataView, offset: number, componentType: number, normalized: boolean): number {
  switch (componentType) {
    case 5120: {
      const v = view.getInt8(offset);
      return normalized ? Math.max(v / 127, -1) : v;
    }
    case 5121: {
      const v = view.getUint8(offset);
      return normalized ? v / 255 : v;
    }
    case 5122: {
      const v = view.getInt16(offset, true);
      return normalized ? Math.max(v / 32767, -1) : v;
    }
    case 5123: {
      const v = view.getUint16(offset, true);
      return normalized ? v / 65535 : v;
    }
    case 5125:
      return view.getUint32(offset, true);
    case 5126:
      return view.getFloat32(offset, true);
    default:
      throw new Error(`Unsupported glTF componentType: ${componentType}`);
  }
}

function componentByteSize(componentType: number): number {
  switch (componentType) {
    case 5120:
    case 5121:
      return 1;
    case 5122:
    case 5123:
      return 2;
    case 5125:
    case 5126:
      return 4;
    default:
      throw new Error(`Unsupported glTF componentType: ${componentType}`);
  }
}

function accessorElementCount(type: string): number {
  switch (type) {
    case 'SCALAR':
      return 1;
    case 'VEC2':
      return 2;
    case 'VEC3':
      return 3;
    case 'VEC4':
      return 4;
    default:
      throw new Error(`Unsupported glTF accessor type: ${type}`);
  }
}

function readAccessorNumbers(
  gltf: GltfDocument,
  accessorIndex: number,
  getBuffer: (bufferIndex: number) => Uint8Array,
): number[] {
  const accessor = gltf.accessors?.[accessorIndex];
  if (!accessor || accessor.bufferView === undefined) {
    throw new Error(`Missing glTF accessor or bufferView at index ${accessorIndex}.`);
  }
  const bufferView = gltf.bufferViews?.[accessor.bufferView];
  if (!bufferView) {
    throw new Error(`Missing glTF bufferView at index ${accessor.bufferView}.`);
  }
  const buffer = getBuffer(bufferView.buffer);
  const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
  const compCount = accessorElementCount(accessor.type);
  const compSize = componentByteSize(accessor.componentType);
  const stride = bufferView.byteStride ?? compCount * compSize;
  const baseOffset = (bufferView.byteOffset ?? 0) + (accessor.byteOffset ?? 0);
  const normalized = accessor.normalized ?? false;

  const out: number[] = [];
  for (let i = 0; i < accessor.count; i += 1) {
    const elemOffset = baseOffset + i * stride;
    for (let c = 0; c < compCount; c += 1) {
      out.push(readGltfComponent(view, elemOffset + c * compSize, accessor.componentType, normalized));
    }
  }
  return out;
}

export function parseGltfDocument(
  rawJson: unknown,
  getBuffer: (bufferIndex: number) => Uint8Array,
): BrailleMesh {
  if (!isRecord(rawJson)) {
    throw new Error('Expected a glTF JSON object.');
  }
  const gltf = rawJson as unknown as GltfDocument;
  if (gltf.extensionsRequired && gltf.extensionsRequired.length > 0) {
    throw new Error(`Unsupported glTF extension: ${gltf.extensionsRequired.join(', ')}`);
  }

  const positions: Vec3[] = [];
  const providedNormals: Vec3[] = [];
  const triangles: Triangle[] = [];
  let allHaveNormals = true;

  function appendPrimitive(primitive: GltfPrimitive, worldMatrix: Mat4): void {
    const posIndex = primitive.attributes['POSITION'];
    if (posIndex === undefined) return;
    const rawPos = readAccessorNumbers(gltf, posIndex, getBuffer);
    const vertexCount = rawPos.length / 3;
    const baseVertex = positions.length;

    for (let i = 0; i < vertexCount; i += 1) {
      const p: Vec3 = [rawPos[i * 3]!, rawPos[i * 3 + 1]!, rawPos[i * 3 + 2]!];
      positions.push(transformPoint(worldMatrix, p));
    }

    const nrmIndex = primitive.attributes['NORMAL'];
    if (nrmIndex !== undefined) {
      const rawNrm = readAccessorNumbers(gltf, nrmIndex, getBuffer);
      for (let i = 0; i < vertexCount; i += 1) {
        const n: Vec3 = [rawNrm[i * 3]!, rawNrm[i * 3 + 1]!, rawNrm[i * 3 + 2]!];
        providedNormals.push(transformNormal(worldMatrix, n));
      }
    } else {
      allHaveNormals = false;
    }

    const indices = primitive.indices !== undefined
      ? readAccessorNumbers(gltf, primitive.indices, getBuffer)
      : Array.from({ length: vertexCount }, (_, i) => i);

    const mode = primitive.mode ?? 4;
    if (mode === 4) {
      for (let i = 0; i + 2 < indices.length; i += 3) {
        triangles.push([
          baseVertex + indices[i]!,
          baseVertex + indices[i + 1]!,
          baseVertex + indices[i + 2]!,
        ]);
      }
    } else if (mode === 5) {
      for (let i = 0; i + 2 < indices.length; i += 1) {
        const a = indices[i]!;
        const b = indices[i + 1]!;
        const c = indices[i + 2]!;
        triangles.push(
          i % 2 === 0
            ? [baseVertex + a, baseVertex + b, baseVertex + c]
            : [baseVertex + b, baseVertex + a, baseVertex + c],
        );
      }
    } else if (mode === 6) {
      for (let i = 1; i + 1 < indices.length; i += 1) {
        triangles.push([
          baseVertex + indices[0]!,
          baseVertex + indices[i]!,
          baseVertex + indices[i + 1]!,
        ]);
      }
    }
  }

  function visitNode(nodeIndex: number, parentMatrix: Mat4): void {
    const node = gltf.nodes?.[nodeIndex];
    if (!node) return;
    const localMatrix: Mat4 = node.matrix && node.matrix.length === 16
      ? [
          node.matrix[0]!, node.matrix[1]!, node.matrix[2]!, node.matrix[3]!,
          node.matrix[4]!, node.matrix[5]!, node.matrix[6]!, node.matrix[7]!,
          node.matrix[8]!, node.matrix[9]!, node.matrix[10]!, node.matrix[11]!,
          node.matrix[12]!, node.matrix[13]!, node.matrix[14]!, node.matrix[15]!,
        ]
      : trsToMat4(node.translation, node.rotation, node.scale);
    const worldMatrix = multiplyMat4(parentMatrix, localMatrix);

    if (node.mesh !== undefined) {
      const mesh = gltf.meshes?.[node.mesh];
      if (mesh) {
        for (const primitive of mesh.primitives) {
          appendPrimitive(primitive, worldMatrix);
        }
      }
    }
    for (const child of node.children ?? []) {
      visitNode(child, worldMatrix);
    }
  }

  const scene = gltf.scenes?.[gltf.scene ?? 0];
  if (scene?.nodes && scene.nodes.length > 0) {
    for (const nodeIndex of scene.nodes) {
      visitNode(nodeIndex, IDENTITY_MAT4);
    }
  } else {
    for (const mesh of gltf.meshes ?? []) {
      for (const primitive of mesh.primitives) {
        appendPrimitive(primitive, IDENTITY_MAT4);
      }
    }
  }

  return buildBrailleMesh(positions, triangles, allHaveNormals ? providedNormals : undefined);
}

export function parseGlbMesh(buffer: Uint8Array): BrailleMesh {
  if (buffer.byteLength < 20) {
    throw new Error('Expected a valid GLB file.');
  }
  const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
  const magic = view.getUint32(0, true);
  const version = view.getUint32(4, true);
  if (magic !== 0x46546c67 || version !== 2) {
    throw new Error('Expected a glTF 2.0 binary (GLB) file.');
  }

  let offset = 12;
  let jsonText: string | undefined;
  let binChunk: Uint8Array | undefined;

  while (offset + 8 <= buffer.byteLength) {
    const chunkLength = view.getUint32(offset, true);
    const chunkType = view.getUint32(offset + 4, true);
    const chunkStart = offset + 8;
    const chunkEnd = chunkStart + chunkLength;
    if (chunkEnd > buffer.byteLength) {
      throw new Error('Truncated GLB chunk.');
    }
    if (chunkType === 0x4e4f534a && jsonText === undefined) {
      jsonText = Buffer.from(buffer.subarray(chunkStart, chunkEnd)).toString('utf8');
    } else if (chunkType === 0x004e4942 && binChunk === undefined) {
      binChunk = buffer.subarray(chunkStart, chunkEnd);
    }
    offset = chunkEnd;
  }

  if (jsonText === undefined) {
    throw new Error('GLB file is missing its JSON chunk.');
  }
  const parsed: unknown = JSON.parse(jsonText);
  return parseGltfDocument(parsed, (bufferIndex) => {
    if (bufferIndex === 0 && binChunk !== undefined) return binChunk;
    throw new Error(`Missing GLB binary buffer at index ${bufferIndex}.`);
  });
}

export function parseMeshBuffer(buffer: Uint8Array, filename?: string): BrailleMesh {
  const lower = filename?.toLowerCase() ?? '';
  if (lower.endsWith('.glb')) return parseGlbMesh(buffer);
  if (lower.endsWith('.ply')) return parsePlyMesh(Buffer.from(buffer).toString('utf8'));
  if (lower.endsWith('.obj')) return parseObjMesh(Buffer.from(buffer).toString('utf8'));
  if (lower.endsWith('.stl')) return parseStlMesh(buffer);

  if (buffer.byteLength >= 4) {
    const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
    if (view.getUint32(0, true) === 0x46546c67) return parseGlbMesh(buffer);
  }
  const prefix = Buffer.from(buffer.subarray(0, Math.min(32, buffer.length))).toString('utf8').trimStart();
  if (prefix.startsWith('ply')) return parsePlyMesh(Buffer.from(buffer).toString('utf8'));
  if (prefix.startsWith('solid')) return parseStlMesh(buffer);
  return parseObjMesh(Buffer.from(buffer).toString('utf8'));
}
