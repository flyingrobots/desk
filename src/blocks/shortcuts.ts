import type { UiSceneIr } from '@flyingrobots/bijou';
import { launchpadScene } from '../ui/launchpad.scene.js';
import { welcomeScene } from '../ui/welcome.scene.js';

// A compiled Wesley action supplies the keyboard route, native control and
// visible shortcut. Resolve by command so reordering a template stays safe.
function shortcut(scene: UiSceneIr, command: string) {
  const action = scene.actions.find(item => item.command === command);
  const binding = action?.keybindings?.[0];
  const text = scene.nodes.find(node => node.id === action?.targetNodeId)?.text;
  const label = text?.kind === 'literal' ? text.value : text?.fallback;
  if (!label || !binding || !/^[a-z0-9]+$/u.test(binding)) {
    throw new Error('Expected a label and a plain key for ' + command);
  }
  const hint = /^f\d+$/u.test(binding) ? binding.toUpperCase()
    : binding.slice(0, 1).toUpperCase() + binding.slice(1);
  return { command, label, key: binding, hint };
}

export const enterDesk = shortcut(welcomeScene, 'welcome.enter');
export const workspaceShortcuts = {
  compose: shortcut(launchpadScene, 'launchpad.compose'),
  files: shortcut(launchpadScene, 'launchpad.files'),
  studio: shortcut(launchpadScene, 'launchpad.studio'),
  settings: shortcut(launchpadScene, 'launchpad.settings'),
};
