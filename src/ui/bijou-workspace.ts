import {
  createSurface,
  segmentGraphemes,
  validateUiSceneIr,
  type BijouContext,
  type UiSceneIr,
  type Surface,
} from '@flyingrobots/bijou';
import { textEntryBlock, type TextEntryDraft } from '../blocks/text-entry.js';
import { defaultCursor, type CursorAppearance } from './cursor-appearance.js';
import { workspaceScene } from './workspace.scene.js';

export function createWorkspaceSurface(ctx: BijouContext, columns: number, rows: number) {
  const screen = createSurface(columns, rows);
  const token = ctx.surface('primary');
  screen.fill({ char: ' ', fg: token.hex, bg: token.bg });
  return screen;
}

export function splitDraft(text: string, cursor: number): TextEntryDraft {
  return {
    before: segmentGraphemes(text.slice(0, cursor)),
    after: segmentGraphemes(text.slice(cursor)),
  };
}

export function lowerWorkspace(scene: UiSceneIr = workspaceScene) {
  const result = validateUiSceneIr(scene);
  if (!result.ok) throw new Error('Invalid Desk workspace scene.');
  const root = scene.nodes.find(({ id }) => id === scene.rootNodeId);
  if (root?.component !== textEntryBlock.metadata.blockName) {
    throw new Error('The Desk workspace requires a TextEntry root.');
  }

  const draftBinding = scene.bindings.find((binding) =>
    binding.source.kind === 'state' && binding.source.path === 'draft' &&
    binding.targetProperty === 'text' && root.children?.includes(binding.targetNodeId)
  );
  if (draftBinding === undefined) throw new Error('The TextEntry root requires a draft binding.');

  const draftPath = draftBinding.source.path;
  return (ctx: BijouContext, columns: number, rows: number, state: Readonly<Record<string, string>>, cursor: number, backdrop?: Surface, appearance: CursorAppearance = defaultCursor, cursorTime = 0, focused = true, progress = 1) => {
    const draft = state[draftPath];
    if (draft === undefined) throw new Error('The workspace state is missing its bound draft.');
    const screen = backdrop ?? createWorkspaceSurface(ctx, columns, rows);
    const { output: entry } = textEntryBlock.render({
      config: { ctx, columns, rows, cursor: appearance, cursorTime, focused },
      slots: { draft: splitDraft(draft, cursor) },
    });
    // The composer enters slowly, then reverses the same curve when dismissed.
    const visible = Math.round(entry.height * progress ** 2);
    if (visible > 0) screen.blit(entry, 0, rows - visible, 0, 0, entry.width, visible);
    return screen;
  };
}
