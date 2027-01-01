import { createSurface, defineBlock, type BlockScale, type Surface } from '@flyingrobots/bijou';
import type { KeyMsg, MouseMsg } from '@flyingrobots/bijou-tui';

// Coordinates are in local Bijou cells. A native renderer can choose its own
// point size and typography. Only graphics and embedded foreign content use art.
export type Rect = readonly [x: number, y: number, width: number, height: number];
export type Role = 'group' | 'panel' | 'card' | 'shade' | 'heading' | 'text' | 'subtitle' | 'button'
  | 'input' | 'swatch' | 'meter' | 'wave' | 'art' | 'brand' | 'contours' | 'title-art' | 'mesh' | 'stars' | 'portrait' | 'dial';
export type Tone = 'normal' | 'muted' | 'accent' | 'success' | 'warning' | 'error';
export interface Appearance {
  readonly role?: Role;
  readonly box?: Rect;
  readonly label?: string;
  readonly tone?: Tone;
  readonly active?: boolean;
  readonly color?: string;
  readonly palette?: readonly string[];
  readonly value?: number;
  readonly samples?: readonly number[];
  readonly points?: readonly (readonly [number, number, number, number, number])[];
  readonly faces?: readonly (readonly [number, number, number])[];
  readonly command?: string;
  readonly image?: Surface;
  readonly light?: boolean;
  readonly identity?: string;
}
export interface ViewNode extends Appearance {
  readonly name: string;
  readonly children: ViewNode[];
}
export type Input = KeyMsg | MouseMsg;
export type Bindings = Map<string, readonly Input[]>;

export function key(key: string, ctrl = false): KeyMsg {
  return { type: 'key', key, ctrl, alt: false, shift: false };
}
export function click(col: number, row: number): MouseMsg {
  return { type: 'mouse', col, row, action: 'press', button: 'left', ctrl: false, alt: false, shift: false };
}
export function moveBy(delta: number): KeyMsg[] {
  return Array.from({ length: Math.abs(delta) }, () => key(delta > 0 ? 'down' : 'up'));
}

/** Local to a single synchronous view. A terminal mount performs no projection. */
export class Mount {
  constructor(readonly node?: ViewNode, readonly bindings?: Bindings) {}

  child(name: string): Mount {
    if (!this.node) return this;
    const child: ViewNode = { name, children: [] };
    this.node.children.push(child);
    return new Mount(child, this.bindings);
  }

  describe(data: Appearance): void {
    if (this.node) Object.assign(this.node, data);
  }

  // A modal covers earlier controls, including any modal underneath it.
  shield(): void {
    this.bindings?.clear();
  }

  bind(command: string, events: readonly Input[]): void {
    if (!this.bindings) return;
    if (!events.length || this.bindings.has(command)) throw new Error('Invalid block action ' + command);
    this.bindings.set(command, events);
  }

  image(surface: Surface, box?: Rect): void {
    if (!this.node) return;
    const image = createSurface(surface.width, surface.height);
    image.blit(surface, 0, 0);
    this.describe({ role: 'art', image, ...(box ? { box } : {}) });
  }
}

export const terminal = new Mount();

export function capture(columns: number, rows: number, light: boolean) {
  const root: ViewNode = { name: 'Desk', light, box: [0, 0, columns, rows], children: [] };
  const bindings: Bindings = new Map();
  return { root, bindings, mount: new Mount(root, bindings) };
}

/** The same Bijou definition renders either mount. Its typed config stays in
 * the app. Only explicitly projected values can cross the native boundary. */
export function component<Args extends unknown[], Output>(
  name: string, scale: BlockScale, summary: string,
  paint: (scope: Mount, ...args: Args) => Output,
) {
  const block = defineBlock<{ args: Args }, Output>({
    metadata: {
      packageName: 'desk', blockName: name, family: 'desk', scale,
      modes: ['interactive'], docs: { summary },
      slots: [{ id: 'mount', required: true, description: 'Parent slot in the current Desk presentation.' }],
    },
    render({ config, slots }) {
      const parent = slots?.['mount'];
      if (!config || !(parent instanceof Mount)) throw new Error(name + ' requires a mount and bound inputs.');
      return { output: paint(parent.child(name), ...config.args) };
    },
  });
  const render = (parent: Mount, ...args: Args) => block.render({ config: { args }, slots: { mount: parent } }).output;
  return Object.assign(render, { block });
}

export const label = component('Label', 'inline', 'Display a semantic line of text.',
  (m, box: Rect, text: string, tone: Tone = 'normal', heading: boolean = false) =>
    m.describe({ role: heading ? 'heading' : 'text', box, label: text, tone }));

export const button = component('Button', 'control', 'Invoke a bound Desk intent.',
  (m, box: Rect, text: string, command: string, events: Input | readonly Input[], active: boolean = false) => {
    const inputs = 'type' in events ? [events] : events;
    if (inputs.length) m.bind(command, inputs);
    m.describe({ role: 'button', box, label: text, active, ...(inputs.length ? { command } : {}) });
  });

export const input = component('Input', 'control', 'Present the focused text and insertion point.',
  (m, box: Rect, text: string, active: boolean) => {
    m.describe({ role: 'input', box, active });
    label(m, [1, 0, box[2] - 2, box[3]], text);
  });

export function tui<A extends unknown[], R>(view: (m: Mount, ...args: A) => R) {
  return (...args: A): R => view(terminal, ...args);
}
