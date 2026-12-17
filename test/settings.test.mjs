import assert from 'node:assert/strict';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { parseKey } from '@flyingrobots/bijou-tui';
import { createSettingsView } from '../dist/ui/settings.js';

test('opens Bijou settings with F2 and dismisses it with Escape', () => {
  const settings = createSettingsView(initDefaultContext(), () => {});
  const [initial] = settings.init();
  assert.equal(initial.settingsOpen, false);
  const [opened] = settings.update(parseKey('\x1bOQ'), initial);
  assert.equal(opened.settingsOpen, true);
  const [closed] = settings.update(parseKey('\x1b'), opened);
  assert.equal(closed.settingsOpen, false);
});
