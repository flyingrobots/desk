import { component, tui } from '../blocks/view.js';
import { agentColor } from './agent-colors.js';
import { agentFaceBlock } from './agent-faces.js';
import type { AgentProfile } from '../agents.js';
import { defaultKittenColor, defaultKittenShape } from '../kittens.js';
import { graphemeWidth, mix, stringToSurface, type BijouContext, type Surface } from '@flyingrobots/bijou';

const RINGS = 96;
const SIDES = 12;
const DOTS = [1, 8, 2, 16, 4, 32, 64, 128];
const DITHER = [0, 4, 2, 6, 1, 5, 3, 7];
const HALO_NEIGHBORS = [
  [-1, 0, 0.95], [1, 0, 0.95], [0, -1, 0.7], [0, 1, 0.7],
  [-1, -1, 0.52], [1, -1, 0.52], [-1, 1, 0.52], [1, 1, 0.52],
  [-2, 0, 0.42], [2, 0, 0.42], [-3, 0, 0.20], [3, 0, 0.20],
] as const;
const BREATH_SECONDS = 4.8;

export function knotGlowIntensity(seconds: number): number {
  return 0.7 + 0.3 * Math.sin(2 * Math.PI * seconds / BREATH_SECONDS);
}

export const knotMeshColors = ['success', 'accent', 'warning', 'error', 'primary'] as const;
export const knotLightColors = ['neutral', ...knotMeshColors] as const;

export interface KnotAppearance {
  readonly distance: number;
  readonly yaw: number;
  readonly pitch: number;
  readonly tilt: number;
  readonly meshColor: typeof knotMeshColors[number];
  readonly lightColor: typeof knotLightColors[number];
  readonly glowColor: typeof knotMeshColors[number];
}

export const defaultKnotAppearance: KnotAppearance = {
  distance: 4.5, yaw: 20, pitch: 31, tilt: 0, meshColor: 'primary', lightColor: 'neutral', glowColor: 'accent',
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

export type Vec3 = readonly [number, number, number];
export type Triangle = readonly [number, number, number];

export function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize([x, y, z]: Vec3): Vec3 {
  const length = Math.hypot(x, y, z);
  return [x / length, y / length, z / length];
}

export function createTorusKnot(lobes = 3) {
  const vertices: { position: Vec3; normal: Vec3 }[] = [];
  const triangles: Triangle[] = [];
  for (let ring = 0; ring < RINGS; ring += 1) {
    const t = ring * 2 * Math.PI / RINGS;
    const [c, s] = [Math.cos(2 * t), Math.sin(2 * t)];
    const radius = 1.5 + 0.55 * Math.cos(lobes * t);
    const dr = -0.55 * lobes * Math.sin(lobes * t);
    const center: Vec3 = [radius * c, radius * s, 0.66 * Math.sin(lobes * t)];
    const tangent = normalize([dr * c - 2 * radius * s, dr * s + 2 * radius * c, 0.66 * lobes * Math.cos(lobes * t)]);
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

export interface BrailleMesh {
  readonly vertices: readonly { position: Vec3; normal: Vec3 }[];
  readonly triangles: readonly Triangle[];
}

const knotMesh = createTorusKnot();
const cinquefoil = createTorusKnot(5);
const figure8Mesh = createTorusKnot(7);

export interface MeshViewport {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

interface Projected {
  readonly x: number;
  readonly y: number;
  readonly z: number;
  readonly light: number;
  readonly rim: number;
}

function rasterize(a: Projected, b: Projected, c: Projected, width: number, height: number, depth: Float32Array, light: Float32Array, rim: Float32Array): void {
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
      rim[index] = w * a.rim + u * b.rim + v * c.rim;
    }
  }
}

export const drawTorusKnotBlock = component('TorusKnot', 'section', 'Display the default torus mesh.',
  (m, ctx: BijouContext, screen: Surface, seconds: number, appearance: KnotAppearance = defaultKnotAppearance): void => {
    drawBrailleMeshBlock(m, ctx, screen, seconds, appearance, knotMesh);
  });
export const drawTorusKnot = tui(drawTorusKnotBlock);

export const drawBrailleMeshBlock = component('BrailleMesh', 'section', 'Project a mesh into a stage viewport.',
  (m,
    ctx: BijouContext, screen: Surface, seconds: number, appearance: KnotAppearance,
    mesh: BrailleMesh, viewport: MeshViewport = { left: 0, top: 0, width: screen.width, height: screen.height },
    horizontalOffset: number = 0, speechLevel: number = 0,
  ): void => {
    m.describe({ box: [viewport.left, viewport.top, viewport.width, viewport.height], value: speechLevel });
    const columns = Math.min(64, Math.floor(viewport.width * 0.85));
    const rows = Math.min(32, Math.floor(viewport.height * 0.85));
    if (columns < 8 || rows < 4) return;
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
    let extentX = 0;
    let extentY = 0;
    const projected = mesh.vertices.map(({ position, normal }) => {
      const [x, y, z] = rotate(position);
      const [nx, ny, nz] = rotate(normal);
      const light = Math.max(0, nx * -0.42 + ny * 0.53 + nz * 0.74);
      const rim = (1 - Math.abs(nz)) ** 2 * (0.28 + 0.72 * Math.max(0, nx * 0.48 + ny * 0.78 - nz * 0.4));
      const scale = Math.min(width, height) / (appearance.distance - z * 0.45);
      extentX = Math.max(extentX, Math.abs(x * scale));
      extentY = Math.max(extentY, Math.abs(y * scale));
      return { x: x * scale, y: -y * scale, z, light, rim };
    });
    const fit = Math.min(1, (width / 2 - 3) / extentX, (height / 2 - 2) / extentY);
    for (const point of projected) {
      point.x = width / 2 + point.x * fit;
      point.y = height / 2 + point.y * fit;
    }
    const depth = new Float32Array(width * height).fill(-Infinity);
    const light = new Float32Array(width * height);
    const rim = new Float32Array(width * height);
    for (const [i, j, k] of mesh.triangles) {
      const a = projected[i], b = projected[j], c = projected[k];
      if (a && b && c) rasterize(a, b, c, width, height, depth, light, rim);
    }

    const field = ctx.surface('primary');
    const meshColor = ctx.semantic(appearance.meshColor);
    const lightColor = appearance.lightColor === 'neutral' ? meshColor : ctx.semantic(appearance.lightColor);
    const glowColor = ctx.semantic(appearance.glowColor);
    const breath = knotGlowIntensity(seconds) + speechLevel * 0.9;
    const background = { hex: field.bg ?? field.hex };
    const shades = Array.from({ length: 8 }, (_, level) => {
      const intensity = level / 7;
      const litColor = mix(meshColor, lightColor, 0.75 * intensity);
      const surfaceColor = mix(background, litColor, 0.38 + 0.62 * intensity);
      return Array.from({ length: 8 }, (_, rimLevel) => mix(surfaceColor, glowColor, Math.min(1, rimLevel / 7 * 0.82 * breath)).hex);
    });
    const haloShades = Array.from({ length: 8 }, (_, level) => mix(background, glowColor, level / 7 * 0.53).hex);
    const occupied = new Uint8Array(columns * rows);
    const halo = new Float32Array(columns * rows);
    const left = viewport.left + Math.floor((viewport.width - columns) / 2 + horizontalOffset);
    const top = viewport.top + Math.floor((viewport.height - rows) / 2);
    if (m.node) {
      // Both faces consume the same fitted vertices, pose, light and speech
      // envelope. Normalized coordinates keep the native mesh resolution-free.
      m.describe({
        role: 'mesh', value: breath, palette: [background.hex, meshColor.hex, lightColor.hex, glowColor.hex],
        faces: mesh.triangles,
        points: projected.map(p => [
          (left - viewport.left + p.x / 2) / viewport.width,
          (top - viewport.top + p.y / 4) / viewport.height,
          p.z, p.light, p.rim,
        ]),
      });
    }
    const right = viewport.left + viewport.width;
    for (let row = 0; row < rows; row += 1) {
      for (let col = 0; col < columns; col += 1) {
        let mask = 0;
        let hits = 0;
        let sum = 0;
        let rimPeak = 0;
        let brightestDot = 0;
        let brightest = -1;
        for (let dot = 0; dot < 8; dot += 1) {
          const index = (row * 4 + Math.floor(dot / 2)) * width + col * 2 + dot % 2;
          if (depth[index] === -Infinity) continue;
          const value = light[index] ?? 0;
          const bit = DOTS[dot] ?? 0;
          hits += 1;
          sum += value;
          rimPeak = Math.max(rimPeak, rim[index] ?? 0);
          if (value > brightest) {
            brightest = value;
            brightestDot = bit;
          }
          if ((DITHER[(dot + (col % 2) * 3) % 8] ?? 0) < 2 + value * 6) mask |= bit;
        }
        if (hits === 0) continue;
        occupied[row * columns + col] = 1;
        if (rimPeak > 0.22) {
          for (const [dx, dy, weight] of HALO_NEIGHBORS) {
            const x = col + dx;
            const y = row + dy;
            if (x < 0 || x >= columns || y < 0 || y >= rows) continue;
            const index = y * columns + x;
            halo[index] = Math.max(halo[index] ?? 0, rimPeak * weight * breath);
          }
        }
        const fg = shades[Math.min(7, Math.round((sum / hits) * 7))]?.[Math.round(rimPeak * 7)];
        if (left + col < viewport.left || left + col >= right) continue;
        screen.set(left + col, top + row, {
          char: String.fromCharCode(0x2800 + (mask || brightestDot)),
          fg,
          bg: field.bg,
        });
      }
    }
    for (const [index, strength] of halo.entries()) {
      if (strength < 0.075 || occupied[index] !== 0) continue;
      const x = left + index % columns;
      if (x < viewport.left || x >= right) continue;
      const y = top + Math.floor(index / columns);
      let mask = 0;
      const dotCount = Math.min(5, Math.ceil(strength * 6));
      for (let dot = 0; dot < dotCount; dot += 1) mask |= DOTS[DITHER[(dot + (x + y) % 8) % 8] ?? 0] ?? 0;
      const star = screen.get(x, y).char.codePointAt(0) ?? 0;
      if (star >= 0x2800 && star <= 0x28ff) mask |= star - 0x2800;
      screen.set(x, y, {
        char: String.fromCharCode(0x2800 + mask),
        fg: haloShades[Math.min(7, Math.max(1, Math.round(strength * 7)))],
        bg: field.bg,
      });
    }
  });
export const drawBrailleMesh = tui(drawBrailleMeshBlock);

export function knotPairInset(height: number): number {
  return Math.floor(height * 0.27);
}

const SPEAKER_SPINNER = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

interface KnotSpeakerStatus {
  readonly replying?: string | undefined;
  readonly turn: number;
  readonly reactionAge?: number | undefined;
  readonly preparing?: string | undefined;
  readonly speaking?: string | undefined;
  readonly typing?: string | undefined;
  readonly working?: string | undefined;
  readonly queued?: string | undefined;
  readonly level: number;
}

function speakerKnot(id: string | undefined): 0 | 1 | undefined {
  return id === undefined ? undefined : id === 'agy' ? 1 : 0;
}

export function stageSlots(screenWidth: number, screenHeight: number, count: number): MeshViewport[] {
  const clamped = Math.max(1, Math.min(3, count));
  const top = knotPairInset(screenHeight);
  const height = Math.max(4, screenHeight - 2 * top);
  if (clamped === 1) {
    const width = Math.min(64, Math.max(8, screenWidth - 4));
    const left = Math.max(0, Math.floor((screenWidth - width) / 2));
    return [{ left, top, width, height }];
  }
  if (clamped === 2) {
    const gap = screenWidth >= 24 ? 2 : 0;
    const width = Math.min(56, Math.floor((screenWidth - gap) / 2));
    const left = Math.max(0, Math.floor((screenWidth - 2 * width - gap) / 2));
    return [
      { left, top, width, height },
      { left: left + width + gap, top, width, height },
    ];
  }
  const gap = screenWidth >= 36 ? 2 : 0;
  const width = Math.min(44, Math.floor((screenWidth - 2 * gap) / 3));
  const left = Math.max(0, Math.floor((screenWidth - 3 * width - 2 * gap) / 2));
  return [
    { left, top, width, height },
    { left: left + width + gap, top, width, height },
    { left: left + 2 * (width + gap), top, width, height },
  ];
}

function meshForShape(shape: AgentProfile['shape'], index: number): BrailleMesh {
  if (shape === 'trefoil') return knotMesh;
  if (shape === 'cinquefoil') return cinquefoil;
  if (shape === 'figure8') return figure8Mesh;
  return index === 0 ? knotMesh : index === 1 ? cinquefoil : figure8Mesh;
}

export function hitTestKittenSlot(
  screenWidth: number,
  screenHeight: number,
  profiles: readonly AgentProfile[],
  col: number,
  row: number,
): string | undefined {
  const active = profiles.slice(0, 3);
  if (active.length === 0) return undefined;
  const slots = stageSlots(screenWidth, screenHeight, active.length);
  for (let index = 0; index < active.length; index += 1) {
    const slot = slots[index];
    const profile = active[index];
    if (slot === undefined || profile === undefined) continue;
    if (col >= slot.left && col < slot.left + slot.width && row >= Math.max(0, slot.top - 1) && row <= slot.top + slot.height) {
      return profile.id;
    }
  }
  return undefined;
}

export const drawKittenStageBlock = component('KittenStage', 'section', 'Animate participating Kittens.',
  (m,
    ctx: BijouContext,
    screen: Surface,
    seconds: number,
    appearance: KnotAppearance,
    speechRotation: readonly [number, number],
    status: KnotSpeakerStatus,
    profiles: readonly AgentProfile[],
  ): void => {
    const active = profiles.slice(0, 3);
    if (active.length === 0) {
      drawKnotPairBlock(m, ctx, screen, seconds, appearance, speechRotation, status);
      return;
    }
    const slots = stageSlots(screen.width, screen.height, active.length);
    const primary = ctx.surface('primary');
    const spinner = SPEAKER_SPINNER[Math.floor(seconds * 10) % SPEAKER_SPINNER.length] ?? '⠋';

    for (let index = 0; index < active.length; index += 1) {
      const profile = active[index];
      const slot = slots[index];
      if (profile === undefined || slot === undefined) continue;
      const speaking = status.speaking === profile.id;
      const color = profile.color ?? defaultKittenColor(profile.id);
      const accent = ctx.semantic(color).hex;
      const phase = speechRotation[index === 1 ? 1 : 0];
      const sign = index % 2 === 0 ? 1 : -1;
      const time = sign * (seconds * (index === 0 ? 1 : index === 1 ? 0.78 : 0.88) + phase);
      const pose: KnotAppearance = {
        ...appearance,
        yaw: index % 2 === 0 ? appearance.yaw : -appearance.yaw,
        pitch: (index === 0 ? appearance.pitch : appearance.pitch * 0.75) + 18 * Math.sin(phase * 0.28 + index),
        tilt: appearance.tilt + 24 * Math.sin(phase * 0.44 + index),
        meshColor: index === 0 && appearance.meshColor !== 'primary' ? appearance.meshColor : color,
        lightColor: index === 0 ? appearance.lightColor : 'neutral',
      };
      const mesh = meshForShape(profile.shape ?? defaultKittenShape(profile.id), index);
      drawBrailleMeshBlock(m, ctx, screen, time, pose, mesh, slot, 0, speaking ? 0.25 + 0.75 * status.level : 0);
      if (slot.top === 0 || slot.width < 8) continue;
      if (status.typing === profile.id || status.working === profile.id) {
        const dots = '.'.repeat(1 + Math.floor(seconds * 4) % 3);
        const text = `${status.typing === profile.id ? 'Typing' : 'Working'}${dots}`;
        const line = stringToSurface(text, text.length, 1);
        line.fill({ char: ' ', fg: accent, bg: primary.bg }, 0, 0, text.length, 1, { fg: true, bg: true });
        if (m.node) m.child('AgentActivity').describe({ role: 'text', label: text, color: accent,
          box: [slot.left + (slot.width - text.length) / 2, slot.top + slot.height, text.length + 2, 1] });
        screen.blit(line, slot.left + Math.max(0, Math.floor((slot.width - text.length) / 2)), slot.top + slot.height);
      }
      const label = status.preparing === profile.id ? spinner
        : status.queued === profile.id ? '💬'
          : status.replying === profile.id
            ? agentFaceBlock(m, status.queued === undefined ? 'replying' : 'handoff', status.turn, profile.id, status.reactionAge)
            : `@${profile.id}`;
      if (!label || graphemeWidth(label) > slot.width) continue;
      const cells = graphemeWidth(label);
      const badge = stringToSurface(label, cells, 1);
      badge.fill({ char: ' ', fg: accent, bg: primary.bg }, 0, 0, cells, 1, { fg: true, bg: true });
      if (m.node) m.child('AgentBadge').describe({ role: 'text', label, color: accent,
        box: [slot.left + (slot.width - cells) / 2, slot.top - 1, cells + 2, 1] });
      screen.blit(badge, slot.left + Math.floor((slot.width - cells) / 2), slot.top - 1);
    }
  });
export const drawKittenStage = tui(drawKittenStageBlock);

export const drawKnotPairBlock = component('KnotPair', 'section', 'Display the default speakers.',
  (m,
    ctx: BijouContext, screen: Surface, seconds: number, appearance: KnotAppearance,
    speechRotation: readonly [number, number], status: KnotSpeakerStatus,
  ): void => {
    const top = knotPairInset(screen.height);
    const height = screen.height - 2 * top;
    const gap = screen.width >= 24 ? 2 : 0;
    const width = Math.min(56, Math.floor((screen.width - gap) / 2));
    const left = Math.floor((screen.width - 2 * width - gap) / 2);

    const preparing = speakerKnot(status.preparing);
    const speakingKnot = speakerKnot(status.speaking);
    const queued = speakerKnot(status.queued);
    const typing = speakerKnot(status.typing);
    const working = speakerKnot(status.working);
    const primary = ctx.surface('primary');

    function draw(index: 0 | 1): void {
      const speaking = index === speakingKnot;
      const color = agentColor(index === 0 ? 'codex' : 'agy') ?? 'primary';
      const accent = ctx.semantic(color).hex;
      const phase = speechRotation[index];
      const time = index === 0 ? seconds + phase : -seconds * 0.78 - phase;
      const pose: KnotAppearance = {
        ...appearance,
        yaw: index === 0 ? appearance.yaw : -appearance.yaw,
        pitch: (index === 0 ? appearance.pitch : appearance.pitch * 0.75) + 18 * Math.sin(phase * 0.28),
        tilt: appearance.tilt + 24 * Math.sin(phase * 0.44),
        meshColor: index === 0 && appearance.meshColor !== 'primary' ? appearance.meshColor : color,
        lightColor: index === 0 ? appearance.lightColor : 'neutral',
      };
      drawBrailleMeshBlock(m, ctx, screen, time, pose, index === 0 ? knotMesh : cinquefoil,
        { left: left + index * (width + gap), top, width, height }, 0, speaking ? 0.25 + 0.75 * status.level : 0);
      if (top === 0 || width < 8) return;
      if (index === typing || index === working) {
        const dots = '.'.repeat(1 + Math.floor(seconds * 4) % 3);
        const text = `${index === typing ? 'Typing' : 'Working'}${dots}`;
        const line = stringToSurface(text, text.length, 1);
        line.fill({ char: ' ', fg: accent, bg: primary.bg }, 0, 0, text.length, 1, { fg: true, bg: true });
        if (m.node) m.child('AgentActivity').describe({ role: 'text', label: text, color: accent,
          box: [left + index * (width + gap) + (width - text.length) / 2, top + height, text.length + 2, 1] });
        screen.blit(line, left + index * (width + gap) + Math.max(0, Math.floor((width - text.length) / 2)), top + height);
      }
      const spinner = SPEAKER_SPINNER[Math.floor(seconds * 10) % SPEAKER_SPINNER.length] ?? '⠋';
      const label = index === preparing ? spinner : index === queued ? '💬'
        : index === speakerKnot(status.replying)
          ? agentFaceBlock(m, queued === undefined ? 'replying' : 'handoff', status.turn, status.replying ?? '', status.reactionAge)
          : '';
      if (!label || graphemeWidth(label) > width) return;
      const cells = graphemeWidth(label);
      const badge = stringToSurface(label, cells, 1);
      badge.fill({ char: ' ', fg: accent, bg: primary.bg }, 0, 0, cells, 1, { fg: true, bg: true });
      if (m.node) m.child('AgentBadge').describe({ role: 'text', label, color: accent,
        box: [left + index * (width + gap) + (width - cells) / 2, top - 1, cells + 2, 1] });
      screen.blit(badge, left + index * (width + gap) + Math.floor((width - cells) / 2), top - 1);
    }
    draw(0);
    draw(1);
  });
export const drawKnotPair = tui(drawKnotPairBlock);
