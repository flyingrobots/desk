import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const checkout = resolve(process.env['PARLEY_VOUS_ROOT'] ?? join(homedir(), 'git/parley-vous'));
const writer = join(checkout, 'packages/parley-vous/src/write/index.ts');
const secretShapes = join(checkout, 'shared/secret-shapes/src');
const outdir = fileURLToPath(new URL('../target/desk-parley/', import.meta.url));
const result = await Bun.build({
  entrypoints: [writer],
  outdir,
  naming: 'writer.mjs',
  target: 'node',
  plugins: [{
    name: 'parley-vous-workspace',
    setup(build) {
      build.onResolve({ filter: /^@flyingrobots\/secret-shapes$/ }, () => ({
        path: join(secretShapes, 'index.ts'),
      }));
      build.onResolve({ filter: /^@flyingrobots\/secret-shapes\/matcher$/ }, () => ({
        path: join(secretShapes, 'matcher.ts'),
      }));
    },
  }],
});
if (!result.success) throw new AggregateError(result.logs, 'Could not build the Parley-vous writer');
