import { clipToWidth, lowerUiSceneToSurface, sanitizePlainTerminalText, type UiSceneIr } from '@flyingrobots/bijou';
import type { ProjectTrace } from '../project.js';
import { inspectorScene } from './inspector.scene.js';

const template: UiSceneIr = inspectorScene;
export const inspectorActions = template.actions;
const colors = {
  'semantic.inspector.accent': '#7ce7c4',
  'semantic.inspector.title': '#f4f7ff',
  'semantic.inspector.muted': '#a2b1ca',
  'semantic.inspector.body': '#c9d6ee',
  'semantic.inspector.button': '#bcb3ff',
};

/** Bind metadata once. Both backends consume this same compiled block. */
export function bindInspector(current: ProjectTrace['current']) {
  const { file, tick, bytes, content, child, parent } = current;
  const data = new Map([
    ['path', file.path],
    ['detail', 'Revision ' + file.revision + '   ·   ' + file.author + '   ·   ' + bytes + ' bytes'],
    ['commit', 'Commit    ' + tick.commitId.slice(0, 24) + '   ·   Tick ' + file.tick],
    ['content', 'Content   ' + content.encode().slice(0, 24) + '   ·   SHA-256'],
    ['lineage', parent ? 'Parent    ' + parent : 'Origin    First revision'],
  ]);
  const labels = new Map(template.bindings.map(binding => {
    const value = data.get(binding.source.path);
    if (value === undefined) throw new Error('Unknown inspector binding.');
    return [binding.targetNodeId, clipToWidth(sanitizePlainTerminalText(value), 60)];
  }));
  const scene: UiSceneIr = {
    ...template,
    nodes: template.nodes.map(node => {
      const value = labels.get(node.id);
      return value === undefined ? node : { ...node, text: { kind: 'literal', value } };
    }),
  };
  const enabled = new Set<string>();
  if (parent) enabled.add('inspect.parent');
  if (child) enabled.add('inspect.child');
  return { scene, enabled };
}

/** Add terminal key hints without changing native button labels. */
export function lowerInspector({ scene, enabled }: ReturnType<typeof bindInspector>) {
  const nodes = scene.nodes.map(node => {
    const action = scene.actions.find(candidate => candidate.targetNodeId === node.id);
    if (!action || node.text?.kind !== 'i18n') return node;
    const active = enabled.has(action.command);
    const hint = active ? action.keybindings?.[0] : '·';
    return {
      ...node, text: { ...node.text, fallback: hint + ' ' + node.text.fallback },
      style: active ? node.style : { fg: { token: 'semantic.inspector.muted' } },
    };
  });
  return lowerUiSceneToSurface({ ...scene, nodes }, { tokenColors: colors });
}
