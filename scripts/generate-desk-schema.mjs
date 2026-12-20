import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const schema = join(root, 'schemas/desk.application.graphql');
const generated = join(root, 'src/generated');
const jsonSchemas = join(root, 'schemas/generated');
const cliOut = join(root, 'src/generated/cli');

function run(command, args, input) {
  const result = spawnSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    input,
    env: process.env,
  });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} failed:\n${result.stderr || result.stdout}`);
  }
  return result.stdout;
}

mkdirSync(generated, { recursive: true });
mkdirSync(jsonSchemas, { recursive: true });
mkdirSync(cliOut, { recursive: true });

run('wesley', ['emit', 'typescript', '--schema', schema, '--out', join(generated, 'desk-application.d.ts')]);
const ir = run('wesley', ['schema', 'lower', '--schema', schema, '--json', '--human']);
run('wesley-json-schema', ['emit', '--id-base', 'https://flyingrobots.dev/desk/schemas/', '--out', jsonSchemas], ir);
run('wesley-cli', ['generate', schema, '--target', 'typescript', '--zod', '--out-dir', cliOut, '--human']);

for (const name of readdirSync(cliOut)) {
  if (!name.endsWith('.ts')) continue;
  const path = join(cliOut, name);
  writeFileSync(path, readFileSync(path, 'utf8').replaceAll('.ts"', '.js"'));
}
