import { colorHex, graphemeClusterWidth, rgbToHex } from '@flyingrobots/bijou';

const color = (rgb, ref) => rgb ? rgbToHex(rgb) : colorHex(ref);
// Copy every visible cell before present() returns. Bijou immediately reuses
// its buffers. Positions are columns, including gaps after wide graphemes.
export function packSurface(surface) {
  const rows = [];
  for (let y = 0; y < surface.height; y++) {
    const glyphs = [];
    const fills = [];
    for (const [x, cell] of surface.getRow(y).entries()) {
      const bg = color(cell.bgRGB, cell.bg);
      if (bg) {
        const last = fills.at(-1);
        if (last && last[2] === bg && last[1] === x) last[1]++;
        else fills.push([x, x + 1, bg]);
      }
      if (cell.char && cell.char !== ' ') {
        glyphs.push([x, graphemeClusterWidth(cell.char), cell.char,
          color(cell.fgRGB, cell.fg) ?? '#e5e7eb', !!cell.modifiers?.includes('bold')]);
      }
    }
    rows.push({ glyphs, fills });
  }
  return { columns: surface.width, rows };
}

/** Only presentation values cross the bridge. Keep input bindings and live
 * surfaces in the application. A modal can revoke covered controls. */
export function packBlock(node, bindings) {
  const { image, command, children, ...data } = node;
  return {
    ...data,
    ...(image ? { image: packSurface(image) } : {}),
    ...(command && bindings.has(command) ? { command } : {}),
    children: children.map(child => packBlock(child, bindings)),
  };
}


/** Resolve native labels and controls against the terminal source map. */
export function lowerRuneElements({ scene, enabled }, { surface, cellSourceMap }) {
  return scene.nodes.filter(n => n.kind === 'text').map(n => {
    const run = cellSourceMap.find(r => r.nodeId === n.id);
    if (!run) throw new Error('Missing cell source map.');
    const action = scene.actions.find(a => a.targetNodeId === n.id);
    return {
      label: n.text.kind === 'literal' ? n.text.value : n.text.fallback,
      role: n.style?.fg?.token.split('.').at(-1) ?? 'body',
      color: colorHex(surface.get(run.x, run.y).fg) ?? '#e5e7eb',
      action: action && {
        command: action.command, key: action.keybindings[0], enabled: enabled.has(action.command),
        x: run.x, y: run.y, width: run.width,
      },
    };
  });
}

/** Bijou interactive host. Only complete frames are replaceable under
 * backpressure. Snapshot the semantic view and the cells in the same call. */
export function createRunePresenter(output, semanticView) {
  let pending;
  let busy = false;
  function flush() {
    if (busy || !pending) return;
    const next = pending;
    pending = undefined;
    if (!output.write(JSON.stringify(next) + '\n')) {
      busy = true;
      output.once('drain', () => { busy = false; flush(); });
    }
  }
  return {
    present(_previous, target) {
      pending = { ...packSurface(target), ...semanticView?.() };
      flush();
    },
  };
}
