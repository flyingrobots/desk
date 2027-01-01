// One disposable Echo session for the example history and one for its cursor.
// No project files, model calls or std.files evaluator are needed.
import { createRequire } from 'node:module';
import { lowerRuneElements, packSurface } from '@flyingrobots/bijou-rune';
import { openEchoDraftEngine } from '../../dist/echo-draft-engine.js';
import { bindInspector, lowerInspector } from '../../dist/ui/inspector.js';

export function sampleProject() {
  const ticks = [];
  const bindings = createRequire(import.meta.url)('../../target/desk-echo/index.cjs');
  const echo = openEchoDraftEngine(bindings, 'normal', tick => ticks.push(tick));
  let reading;
  echo.subscribeToDraft(next => { reading = next; });
  const name = 'aurora';
  try {
    const history = ['violet', 'seafoam', 'midnight'].map((theme, i) => {
      const source = 'theme = "' + theme + '"\n';
      const revision = i + 1;
      echo.dispatch({ type: 'draft.replace', basis: reading.basis, text: source });
      if (reading.text !== source || !reading.commitId || reading.commitId !== ticks[i]?.commitId) {
        throw new Error('Example commit failed.');
      }
      return {
        name, revision, path: 'studio/aurora.ambyte', source, tick: revision,
        author: 'Ada', owner: 'Ada', creator: 'Ada', comments: [],
        ...(i && { parent: { name, revision: i } }),
      };
    });
    return { name: 'Sample', files: [history.at(-1)], history, ticks, activity: [] };
  } finally { echo.dispose(); }
}

// This is the experiment's adapter boundary. Pass resolved cells and source
// rectangles directly. Never turn a surface into ANSI or parse it back.
export function frame(current) {
  const bound = bindInspector(current);
  const { surface, cellSourceMap } = lowerInspector(bound);
  const elements = lowerRuneElements(bound, { surface, cellSourceMap });
  return {
    presentation: current.presentation, receipt: current.receipt, commit: current.tick.commitId,
    elements, ...packSurface(surface),
  };
}
