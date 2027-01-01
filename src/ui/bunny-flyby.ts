import { component, tui } from '../blocks/view.js';
import type { BijouContext, Surface } from '@flyingrobots/bijou';
import { defaultKnotAppearance, drawBrailleMeshBlock, knotPairInset, type BrailleMesh } from './torus-knot.js';

const FIRST_PASS_SECONDS = 3;
const PASS_SECONDS = 16;
const INTERVAL_SECONDS = 54;

export const drawMeshFlybyBlock = component('MeshFlyby', 'item', 'Animate the mesh crossing the workspace.',
  (m, ctx: BijouContext, screen: Surface, seconds: number, meshes: readonly BrailleMesh[], seed: number = 0): void => {
    if (seconds < FIRST_PASS_SECONDS || meshes.length === 0) return;
    const flight = Math.floor((seconds - FIRST_PASS_SECONDS) / INTERVAL_SECONDS);
    const phase = ((seconds - FIRST_PASS_SECONDS) % INTERVAL_SECONDS) / PASS_SECONDS;
    if (phase >= 1) return;
    const direction = flight % 2 === 0 ? 1 : -1;
    const angle = phase * Math.PI;
    const offset = -Math.cos(angle) * (screen.width / 2 + 16) * direction;
    const variation = (Math.imul(seed ^ (flight + 1), 0x9e3779b1) >>> 0) / 0x100000000;
    const height = knotPairInset(screen.height);
    const index = Math.floor(variation * meshes.length);
    const mesh = meshes[index];
    if (mesh === undefined) return;
    const companion = variation < 0.24 && meshes.length > 1 ? meshes[(index + 1) % meshes.length] : undefined;
    const pose = {
      ...defaultKnotAppearance,
      distance: 8 + 3 * variation - 3.4 * Math.sin(angle),
      yaw: -55,
      pitch: 10,
      tilt: -7 * direction,
    };
    if (companion !== undefined) {
      drawBrailleMeshBlock(m, ctx, screen, phase * PASS_SECONDS * 0.75, { ...pose, distance: pose.distance + 2.4 },
        companion, { left: 0, top: 0, width: screen.width, height }, offset - direction * screen.width * 0.2);
    }
    drawBrailleMeshBlock(m, ctx, screen, phase * PASS_SECONDS, pose,
      mesh, { left: 0, top: 0, width: screen.width, height }, offset);
  });
export const drawMeshFlyby = tui(drawMeshFlybyBlock);
