import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { parseGlbMesh, parseMeshBuffer, parseObjMesh, parseStlMesh } from '../dist/mesh-loader.js';
import { openBunnyMesh, openMeshFile, parseBunnyMesh } from '../dist/node-bunny.js';

function createMinimalGlb({ positions, indices, normals, requiredExtensions } = {}) {
  const pos = new Float32Array(positions);
  const idx = indices ? new Uint16Array(indices) : undefined;
  const nrm = normals ? new Float32Array(normals) : undefined;

  const chunks = [Buffer.from(pos.buffer)];
  const bufferViews = [{ buffer: 0, byteOffset: 0, byteLength: pos.byteLength }];
  const accessors = [{
    bufferView: 0,
    componentType: 5126,
    count: positions.length / 3,
    type: 'VEC3',
  }];
  const attributes = { POSITION: 0 };

  let offset = pos.byteLength;
  if (nrm) {
    chunks.push(Buffer.from(nrm.buffer));
    bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: nrm.byteLength });
    accessors.push({
      bufferView: bufferViews.length - 1,
      componentType: 5126,
      count: normals.length / 3,
      type: 'VEC3',
    });
    attributes.NORMAL = accessors.length - 1;
    offset += nrm.byteLength;
  }

  let indicesAccessor;
  if (idx) {
    chunks.push(Buffer.from(idx.buffer));
    bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: idx.byteLength });
    accessors.push({
      bufferView: bufferViews.length - 1,
      componentType: 5123,
      count: indices.length,
      type: 'SCALAR',
    });
    indicesAccessor = accessors.length - 1;
    offset += idx.byteLength;
  }

  const binRaw = Buffer.concat(chunks);
  const binPad = (4 - (binRaw.length % 4)) % 4;
  const binChunk = Buffer.concat([binRaw, Buffer.alloc(binPad)]);

  const gltf = {
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{
      primitives: [{
        attributes,
        ...(indicesAccessor !== undefined ? { indices: indicesAccessor } : {}),
      }],
    }],
    buffers: [{ byteLength: binRaw.length }],
    bufferViews,
    accessors,
    ...(requiredExtensions ? { extensionsRequired: requiredExtensions } : {}),
  };

  const jsonRaw = Buffer.from(JSON.stringify(gltf), 'utf8');
  const jsonPad = (4 - (jsonRaw.length % 4)) % 4;
  const jsonChunk = Buffer.concat([jsonRaw, Buffer.alloc(jsonPad, 0x20)]);

  const totalLength = 12 + 8 + jsonChunk.length + 8 + binChunk.length;
  const out = Buffer.alloc(totalLength);
  out.write('glTF', 0, 'ascii');
  out.writeUInt32LE(2, 4);
  out.writeUInt32LE(totalLength, 8);
  out.writeUInt32LE(jsonChunk.length, 12);
  out.writeUInt32LE(0x4e4f534a, 16);
  jsonChunk.copy(out, 20);
  const binHeader = 20 + jsonChunk.length;
  out.writeUInt32LE(binChunk.length, binHeader);
  out.writeUInt32LE(0x004e4942, binHeader + 4);
  binChunk.copy(out, binHeader + 8);
  return out;
}

function assertNormalizedBounds(mesh) {
  const xs = mesh.vertices.map((v) => v.position[0]);
  const ys = mesh.vertices.map((v) => v.position[1]);
  const zs = mesh.vertices.map((v) => v.position[2]);
  const spans = [
    Math.max(...xs) - Math.min(...xs),
    Math.max(...ys) - Math.min(...ys),
    Math.max(...zs) - Math.min(...zs),
  ];
  assert.ok(Math.abs(Math.max(...spans) - 3.2) < 1e-4);
  for (const v of mesh.vertices) {
    const len = Math.hypot(...v.normal);
    assert.ok(Math.abs(len - 1) < 1e-4 || len === 0);
  }
}

test('parseGlbMesh decodes indexed GLB meshes and normalizes bounds', () => {
  const glb = createMinimalGlb({
    positions: [
      0, 0, 0,
      2, 0, 0,
      2, 4, 0,
      0, 4, 0,
    ],
    indices: [0, 1, 2, 0, 2, 3],
  });
  const mesh = parseGlbMesh(glb);
  assert.equal(mesh.vertices.length, 4);
  assert.equal(mesh.triangles.length, 2);
  assertNormalizedBounds(mesh);
});

test('parseGlbMesh rejects unsupported required extensions with a clear message', () => {
  const glb = createMinimalGlb({
    positions: [0, 0, 0, 1, 0, 0, 0, 1, 0],
    requiredExtensions: ['KHR_draco_mesh_compression'],
  });
  assert.throws(() => parseGlbMesh(glb), /KHR_draco_mesh_compression/u);
});

test('openMeshFile loads the Bennu GLB asset and Utah teapot PLY asset', async () => {
  const bennu = await openMeshFile('assets/buddies/bennu-asteroid/bennu.glb');
  assert.equal(bennu.vertices.length, 9122);
  assert.equal(bennu.triangles.length, 18240);
  assertNormalizedBounds(bennu);

  const teapot = await openMeshFile('assets/buddies/utah-teapot/teapot.ply');
  assert.equal(teapot.vertices.length, 1177);
  assert.equal(teapot.triangles.length, 2256);
  assertNormalizedBounds(teapot);
});

test('parseObjMesh parses vertices, quads, and negative face indices', () => {
  const obj = [
    '# simple quad',
    'v -1 -1 0',
    'v 1 -1 0',
    'v 1 1 0',
    'v -1 1 0',
    'vn 0 0 1',
    'f -4//1 -3//1 -2//1 -1//1',
  ].join('\n');
  const mesh = parseObjMesh(obj);
  assert.equal(mesh.vertices.length, 4);
  assert.equal(mesh.triangles.length, 2);
  assert.deepEqual(mesh.triangles, [[0, 1, 2], [0, 2, 3]]);
  assertNormalizedBounds(mesh);
});

test('parseStlMesh parses both ASCII and binary STL meshes', () => {
  const asciiStl = [
    'solid tri',
    '  facet normal 0 0 1',
    '    outer loop',
    '      vertex 0 0 0',
    '      vertex 2 0 0',
    '      vertex 0 2 0',
    '    endloop',
    '  endfacet',
    'endsolid tri',
  ].join('\n');
  const asciiMesh = parseStlMesh(Buffer.from(asciiStl, 'utf8'));
  assert.equal(asciiMesh.vertices.length, 3);
  assert.equal(asciiMesh.triangles.length, 1);
  assertNormalizedBounds(asciiMesh);

  const binaryStl = Buffer.alloc(84 + 50);
  binaryStl.write('binary test', 0, 'ascii');
  binaryStl.writeUInt32LE(1, 80);
  // normal (0, 0, 1)
  binaryStl.writeFloatLE(0, 84);
  binaryStl.writeFloatLE(0, 88);
  binaryStl.writeFloatLE(1, 92);
  // v0 (0, 0, 0)
  binaryStl.writeFloatLE(0, 96);
  binaryStl.writeFloatLE(0, 100);
  binaryStl.writeFloatLE(0, 104);
  // v1 (4, 0, 0)
  binaryStl.writeFloatLE(4, 108);
  binaryStl.writeFloatLE(0, 112);
  binaryStl.writeFloatLE(0, 116);
  // v2 (0, 2, 0)
  binaryStl.writeFloatLE(0, 120);
  binaryStl.writeFloatLE(2, 124);
  binaryStl.writeFloatLE(0, 128);

  const binaryMesh = parseStlMesh(binaryStl);
  assert.equal(binaryMesh.vertices.length, 3);
  assert.equal(binaryMesh.triangles.length, 1);
  assertNormalizedBounds(binaryMesh);
});

test('openBunnyMesh dispatches DESK_BUNNY_MESH across supported formats', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'desk-mesh-'));
  const prev = process.env['DESK_BUNNY_MESH'];
  try {
    const objPath = join(dir, 'tetra.obj');
    writeFileSync(objPath, [
      'v 0 0 0',
      'v 1 0 0',
      'v 0 1 0',
      'v 0 0 1',
      'f 1 2 3',
      'f 1 2 4',
      'f 2 3 4',
      'f 3 1 4',
    ].join('\n'));
    process.env['DESK_BUNNY_MESH'] = objPath;
    const mesh = await openBunnyMesh();
    assert.ok(mesh);
    assert.equal(mesh.triangles.length, 4);
  } finally {
    if (prev === undefined) delete process.env['DESK_BUNNY_MESH'];
    else process.env['DESK_BUNNY_MESH'] = prev;
    rmSync(dir, { recursive: true, force: true });
  }
});

test('parseMeshBuffer detects PLY and GLB from magic bytes even without extension', () => {
  const ply = [
    'ply',
    'format ascii 1.0',
    'element vertex 3',
    'element face 1',
    'end_header',
    '0 0 0',
    '1 0 0',
    '0 1 0',
    '3 0 1 2',
  ].join('\n');
  assert.equal(parseBunnyMesh(ply).triangles.length, 1);
  assert.equal(parseMeshBuffer(Buffer.from(ply, 'utf8')).triangles.length, 1);

  const glb = createMinimalGlb({
    positions: [0, 0, 0, 1, 0, 0, 0, 1, 0],
    indices: [0, 1, 2],
  });
  assert.equal(parseMeshBuffer(glb).triangles.length, 1);
});
