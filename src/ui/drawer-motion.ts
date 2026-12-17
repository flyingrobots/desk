const SLIDE_SECONDS = 0.25;

export function drawerProgress(open: boolean, progress: number, dt: number): number {
  return open ? Math.min(1, progress + dt / SLIDE_SECONDS) : Math.max(0, progress - dt / SLIDE_SECONDS);
}

export function drawerVisibleWidth(width: number, progress: number): number {
  const eased = progress < 0.5 ? 4 * progress ** 3 : 1 - (-2 * progress + 2) ** 3 / 2;
  return Math.round(width * eased);
}
