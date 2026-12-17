import { colorRgb, type GradientStop, type Theme } from '@flyingrobots/bijou';

interface Palette {
  background: string;
  panel: string;
  raised: string;
  mutedSurface: string;
  text: string;
  mutedText: string;
  outline: string;
  quietOutline: string;
  accent: string;
  success: string;
  warning: string;
  danger: string;
}

// Theme Book 0.6.0, Design Book 0.26.0.
// Surfaces: shadcn corporate preset with apricot #ff9f6e and charcoal #242424.
// Status colors: semantic muted preset with the same apricot seed.
const charcoal: Palette = {
  background: '#242424',
  panel: '#2a2a2a',
  raised: '#303030',
  mutedSurface: '#383838',
  text: '#d9d3d0',
  mutedText: '#a9a3a0',
  outline: '#ed9c73',
  quietOutline: '#454545',
  accent: '#ed9c73',
  success: '#65b87e',
  warning: '#cc9941',
  danger: '#ee7d77',
};

const porcelain: Palette = {
  background: '#fcf5f2',
  panel: '#f7f0ed',
  raised: '#fffdfc',
  mutedSurface: '#ede6e3',
  text: '#332c29',
  mutedText: '#645c58',
  outline: '#cf7343',
  quietOutline: '#dcd4d0',
  accent: '#8a3a00',
  success: '#21793d',
  warning: '#845500',
  danger: '#a73e3b',
};

function gradient(start: string, finish: string): GradientStop[] {
  const first = colorRgb(start);
  const last = colorRgb(finish);
  if (first === undefined || last === undefined) throw new Error('Invalid Desk theme color.');
  return [{ pos: 0, color: [...first] }, { pos: 1, color: [...last] }];
}

function createDeskTheme(name: string, palette: Palette): Theme {
  const ink = { hex: palette.text };
  const accent = { hex: palette.accent };
  const outline = { hex: palette.outline };
  const quietOutline = { hex: palette.quietOutline };
  const muted = { hex: palette.mutedText };
  const success = { hex: palette.success };
  const warning = { hex: palette.warning };
  const error = { hex: palette.danger };

  return {
    name,
    semantic: { primary: ink, accent, muted, info: accent, success, warning, error },
    status: { active: accent, info: accent, pending: muted, muted, success, warning, error },
    border: { primary: outline, secondary: accent, muted: quietOutline, success, warning, error },
    ui: {
      cursor: accent,
      focusGutter: { ...accent, bg: palette.raised },
      scrollThumb: accent,
      scrollTrack: quietOutline,
      sectionHeader: { ...accent, modifiers: ['bold'] },
      logo: accent,
      tableHeader: ink,
      trackEmpty: quietOutline,
    },
    surface: {
      primary: { ...ink, bg: palette.background },
      secondary: { ...ink, bg: palette.panel },
      elevated: { ...ink, bg: palette.raised },
      overlay: { ...ink, bg: palette.raised },
      muted: { ...muted, bg: palette.mutedSurface },
    },
    gradient: {
      brand: gradient(palette.accent, palette.text),
      progress: gradient(palette.accent, palette.success),
    },
  };
}

export const DESK_CHARCOAL = createDeskTheme('desk-charcoal', charcoal);
export const DESK_PORCELAIN = createDeskTheme('desk-porcelain', porcelain);
