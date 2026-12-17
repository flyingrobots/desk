import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const wuiRoot = process.env.WUI_ROOT;
const bijouRoot = process.env.BIJOU_ROOT;
if (!wuiRoot || !bijouRoot) {
  throw new Error('Set WUI_ROOT and BIJOU_ROOT to local compiler checkouts.');
}

const deskRoot = fileURLToPath(new URL('..', import.meta.url));
const sourceName = 'src/ui/workspace.graphql';
const output = resolve(deskRoot, 'target/wui');
execFileSync('npm', [
  'run', 'wui-compile', '--',
  '--sdl', resolve(deskRoot, sourceName),
  '--source-name', sourceName,
  '--bijou-root', resolve(bijouRoot),
  '--out', output,
], { cwd: resolve(wuiRoot), stdio: 'inherit' });

const scene = readFileSync(resolve(output, 'workspace.ui-scene-ir.json'), 'utf8').trim();
writeFileSync(resolve(deskRoot, 'src/ui/workspace.scene.ts'), [
  '// Generated from workspace.graphql by npm run compile:ui.',
  "import type { UiSceneIr } from '@flyingrobots/bijou';",
  '',
  `export const workspaceScene = ${scene} satisfies UiSceneIr;`,
  '',
].join('\n'));
