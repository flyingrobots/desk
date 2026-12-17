import { mix, type BijouContext, type Surface } from '@flyingrobots/bijou';

const RINGS = 96;
const SIDES = 12;
const DOTS = [1, 8, 2, 16, 4, 32, 64, 128];
const DITHER = [0, 4, 2, 6, 1, 5, 3, 7];

export const knotMeshColors = ['success', 'accent', 'warning', 'error', 'primary'] as const;
export const knotLightColors = ['neutral', ...knotMeshColors] as const;

export interface KnotAppearance {
  readonly distance: number;
  readonly yaw: number;
  readonly pitch: number;
  readonly tilt: number;
  readonly meshColor: typeof knotMeshColors[number];
  readonly lightColor: typeof knotLightColors[number];
}

export const defaultKnotAppearance: KnotAppearance = {
  distance: 4.5, yaw: 20, pitch: 31, tilt: 0, meshColor: 'primary', lightColor: 'neutral',
};

const RADIANS = Math.PI / 180;
const SPAWN_DISTANCE = 50;
const SPRING_FREQUENCY = 7;
export const KNOT_ARRIVAL_SECONDS = 1.8;

export function arrivingKnotDistance(target: number, elapsed: number): number {
  if (elapsed >= KNOT_ARRIVAL_SECONDS) return target;
  const phase = SPRING_FREQUENCY * Math.max(0, elapsed);
  // Closed-form critical damping with zero initial velocity.
  return target + (SPAWN_DISTANCE - target) * (1 + phase) * Math.exp(-phase);
}

type Vec3 = readonly [number, number, number];
type Triangle = readonly [number, number, number];

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize([x, y, z]: Vec3): Vec3 {
  const length = Math.hypot(x, y, z);
  return [x / length, y / length, z / length];
}

export function createTorusKnot() {
  const vertices: { position: Vec3; normal: Vec3 }[] = [];
  const triangles: Triangle[] = [];
  for (let ring = 0; ring < RINGS; ring += 1) {
    const t = ring * 2 * Math.PI / RINGS;
    const [c, s] = [Math.cos(2 * t), Math.sin(2 * t)];
    const radius = 1.5 + 0.55 * Math.cos(3 * t);
    const dr = -1.65 * Math.sin(3 * t);
    const center: Vec3 = [radius * c, radius * s, 0.66 * Math.sin(3 * t)];
    const tangent = normalize([dr * c - 2 * radius * s, dr * s + 2 * radius * c, 1.98 * Math.cos(3 * t)]);
    const side = normalize(cross(tangent, [0, 0, 1]));
    const up = cross(tangent, side);
    for (let azimuth = 0; azimuth < SIDES; azimuth += 1) {
      const angle = azimuth * 2 * Math.PI / SIDES;
      const u = Math.cos(angle);
      const v = Math.sin(angle);
      const normal: Vec3 = [u * side[0] + v * up[0], u * side[1] + v * up[1], u * side[2] + v * up[2]];
      vertices.push({
        position: [center[0] + 0.29 * normal[0], center[1] + 0.29 * normal[1], center[2] + 0.29 * normal[2]],
        normal,
      });
      const a = ring * SIDES + azimuth;
      const b = ((ring + 1) % RINGS) * SIDES + azimuth;
      const c = ring * SIDES + (azimuth + 1) % SIDES;
      const d = ((ring + 1) % RINGS) * SIDES + (azimuth + 1) % SIDES;
      triangles.push([a, c, b], [c, d, b]);
    }
  }
  return { vertices, triangles };
}

const mesh = createTorusKnot();

interface Projected {
  readonly x: number;
  readonly y: number;
  readonly z: number;
  readonly light: number;
}

function rasterize(a: Projected, b: Projected, c: Projected, width: number, height: number, depth: Float32Array, light: Float32Array): void {
  const abx = b.x - a.x;
  const aby = b.y - a.y;
  const acx = c.x - a.x;
  const acy = c.y - a.y;
  const area = abx * acy - aby * acx;
  if (Math.abs(area) < 0.00001) return;
  const x0 = Math.max(0, Math.floor(Math.min(a.x, b.x, c.x)));
  const x1 = Math.min(width - 1, Math.ceil(Math.max(a.x, b.x, c.x)));
  const y0 = Math.max(0, Math.floor(Math.min(a.y, b.y, c.y)));
  const y1 = Math.min(height - 1, Math.ceil(Math.max(a.y, b.y, c.y)));
  for (let y = y0; y <= y1; y += 1) {
    for (let x = x0; x <= x1; x += 1) {
      const dx = x + 0.5 - a.x;
      const dy = y + 0.5 - a.y;
      const u = (dx * acy - dy * acx) / area;
      const v = (abx * dy - aby * dx) / area;
      const w = 1 - u - v;
      if (u < 0 || v < 0 || w < 0) continue;
      const z = w * a.z + u * b.z + v * c.z;
      const index = y * width + x;
      if (z <= (depth[index] ?? -Infinity)) continue;
      depth[index] = z;
      light[index] = w * a.light + u * b.light + v * c.light;
    }
  }
}

export function drawTorusKnot(ctx: BijouContext, screen: Surface, seconds: number, appearance = defaultKnotAppearance): void {
  const columns = Math.min(64, Math.floor(screen.width * 0.85));
  const rows = Math.min(32, Math.floor(screen.height * 0.78));
  if (columns < 12 || rows < 7) return;
  const width = columns * 2;
  const height = rows * 4;
  const yaw = appearance.yaw * RADIANS + seconds * 0.24;
  const pitch = appearance.pitch * RADIANS + 0.20 * Math.sin(seconds * 0.19);
  const tilt = appearance.tilt * RADIANS;
  const cy = Math.cos(yaw), sy = Math.sin(yaw);
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const ct = Math.cos(tilt), st = Math.sin(tilt);
  function rotate([x, y, z]: Vec3): Vec3 {
    const u = cy * x + sy * z;
    const w = -sy * x + cy * z;
    const v = cp * y - sp * w;
    return [ct * u - st * v, st * u + ct * v, sp * y + cp * w];
  }
  const projected = mesh.vertices.map(({ position, normal }) => {
    const [x, y, z] = rotate(position);
    const [nx, ny, nz] = rotate(normal);
    const light = Math.max(0, nx * -0.42 + ny * 0.53 + nz * 0.74);
    const scale = Math.min(width, height) / (appearance.distance - z * 0.45);
    return { x: width / 2 + x * scale, y: height / 2 - y * scale, z, light };
  });
  const depth = new Float32Array(width * height).fill(-Infinity);
  const light = new Float32Array(width * height);
  for (const [i, j, k] of mesh.triangles) {
    const a = projected[i], b = projected[j], c = projected[k];
    if (a && b && c) rasterize(a, b, c, width, height, depth, light);
  }

  const field = ctx.surface('primary');
  const meshColor = ctx.semantic(appearance.meshColor);
  const lightColor = appearance.lightColor === 'neutral' ? meshColor : ctx.semantic(appearance.lightColor);
  const shades = Array.from({ length: 8 }, (_, level) => {
    const intensity = level / 7;
    const litColor = mix(meshColor, lightColor, 0.75 * intensity);
    return mix({ hex: field.bg ?? field.hex }, litColor, 0.38 + 0.62 * intensity).hex;
  });
  const left = Math.floor((screen.width - columns) / 2);
  const top = Math.floor((screen.height - rows) / 2);
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < columns; col += 1) {
      let mask = 0;
      let hits = 0;
      let sum = 0;
      let brightestDot = 0;
      let brightest = -1;
      for (let dot = 0; dot < 8; dot += 1) {
        const index = (row * 4 + Math.floor(dot / 2)) * width + col * 2 + dot % 2;
        if (depth[index] === -Infinity) continue;
        const value = light[index] ?? 0;
        const bit = DOTS[dot] ?? 0;
        hits += 1;
        sum += value;
        if (value > brightest) {
          brightest = value;
          brightestDot = bit;
        }
        if ((DITHER[(dot + (col % 2) * 3) % 8] ?? 0) < 2 + value * 6) mask |= bit;
      }
      if (hits === 0) continue;
      const fg = shades[Math.min(7, Math.round((sum / hits) * 7))];
      screen.set(left + col, top + row, {
        char: String.fromCharCode(0x2800 + (mask || brightestDot)),
        fg,
        bg: field.bg,
      });
    }
  }
}
