import type { BijouContext, Surface } from '@flyingrobots/bijou';
import { defaultKnotAppearance, drawBrailleMesh, type BrailleMesh } from './torus-knot.js';

const FIRST_PASS_SECONDS = 3;
const PASS_SECONDS = 16;
const INTERVAL_SECONDS = 54;

export function drawBunnyFlyby(ctx: BijouContext, screen: Surface, seconds: number, mesh: BrailleMesh): void {
  if (seconds < FIRST_PASS_SECONDS) return;
  const flight = Math.floor((seconds - FIRST_PASS_SECONDS) / INTERVAL_SECONDS);
  const phase = ((seconds - FIRST_PASS_SECONDS) % INTERVAL_SECONDS) / PASS_SECONDS;
  if (phase >= 1) return;
  const direction = flight % 2 === 0 ? 1 : -1;
  const offset = (phase * 2 - 1) * (screen.width / 2 + 10) * direction;
  drawBrailleMesh(ctx, screen, phase * PASS_SECONDS, {
    ...defaultKnotAppearance,
    distance: 6.5 - 2.8 * Math.sin(Math.PI * phase),
    yaw: -55,
    pitch: 10,
    tilt: -7 * direction,
  }, mesh, 44, 21, offset, -Math.floor(screen.height / 5));
}
