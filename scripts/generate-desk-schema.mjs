import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const schema = join(root, 'schemas/desk.application.graphql');
const generated = join(root, 'src/generated');
const jsonSchemas = join(root, 'schemas/generated');
const cliOut = join(root, 'src/generated/cli');
const echoTickWireSchemaPath = join(root, 'schemas/desk.echo.tick.v1.json');
const engineStatusWireSchemaPath = join(root, 'schemas/desk.engine.status.v1.json');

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

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function indentBlock(text, spaces) {
  const prefix = ' '.repeat(spaces);
  return text.split('\n').map((line) => (line.length === 0 ? line : `${prefix}${line}`)).join('\n');
}

function postProcessCliOutputs() {
  const tickWireSchema = JSON.parse(readFileSync(echoTickWireSchemaPath, 'utf8'));
  const statusWireSchema = JSON.parse(readFileSync(engineStatusWireSchemaPath, 'utf8'));

  // Keep generated TypeScript imports compatible with NodeNext ESM output.
  for (const name of readdirSync(cliOut)) {
    if (!name.endsWith('.ts')) continue;
    const path = join(cliOut, name);
    writeFileSync(path, readFileSync(path, 'utf8').replaceAll('.ts"', '.js"'));
  }

  // Sync generated Parley wire result schemas with schemas/desk.*.v1.json so
  // checked-in result validators accept real emitted Parley-vous wire records.
  writeFileSync(join(jsonSchemas, 'DeskEchoTick.schema.json'), `${JSON.stringify(tickWireSchema, null, 2)}\n`);
  writeFileSync(join(jsonSchemas, 'DeskEngineStatus.schema.json'), `${JSON.stringify(statusWireSchema, null, 2)}\n`);

  const cliSchemasPath = join(cliOut, 'cli.schemas.ts');
  const cliSchemasText = readFileSync(cliSchemasPath, 'utf8');
  const resultSchemasStart = cliSchemasText.indexOf('export const resultSchemas: readonly ResultSchemaEntry[] = [');
  if (resultSchemasStart === -1) {
    throw new Error('Expected resultSchemas export in src/generated/cli/cli.schemas.ts');
  }
  const updatedResultSchemas = [
    'export const resultSchemas: readonly ResultSchemaEntry[] = [',
    '  {',
    '    id: "desk.echo.tick",',
    '    version: "1.0.0",',
    '    rootType: "DeskEchoTick",',
    `    schema: ${indentBlock(JSON.stringify(tickWireSchema, null, 2), 4).trimStart()},`,
    '  },',
    '  {',
    '    id: "desk.engine.status",',
    '    version: "1.0.0",',
    '    rootType: "DeskEngineStatus",',
    `    schema: ${indentBlock(JSON.stringify(statusWireSchema, null, 2), 4).trimStart()},`,
    '  },',
    '];\n',
  ].join('\n');
  writeFileSync(cliSchemasPath, `${cliSchemasText.slice(0, resultSchemasStart)}${updatedResultSchemas}`);

  const cliZodPath = join(cliOut, 'cli.zod.ts');
  const cliZodText = readFileSync(cliZodPath, 'utf8');
  const existingZodHelperStart = cliZodText.indexOf('const parleyRunIdSchema =');
  const zodStart = existingZodHelperStart !== -1
    ? existingZodHelperStart
    : cliZodText.indexOf('export const DeskEchoTickSchema =');
  const zodEnd = cliZodText.indexOf('export const commandArgSchemas =');
  if (zodStart === -1 || zodEnd === -1 || zodEnd <= zodStart) {
    throw new Error('Expected DeskEchoTickSchema..commandArgSchemas block in src/generated/cli/cli.zod.ts');
  }
  const wireZodBlock = `const parleyRunIdSchema = z.string().regex(/^[0-9A-HJKMNP-TV-Z]{26}$/);
const hex64Schema = z.string().regex(/^[0-9a-f]{64}$/);
const uint64StringSchema = z.string().regex(/^(0|[1-9][0-9]{0,19})$/);
const nonNegativeIntSchema = z.number().int().min(0);
const nonEmptyStringSchema = z.string().min(1);
const parleyProducerSchema = z.strictObject({
  tool: nonEmptyStringSchema,
  v: nonEmptyStringSchema,
  hostname: nonEmptyStringSchema,
  pid: z.number().int().min(0).max(Number.MAX_SAFE_INTEGER).exactOptional(),
  instance: nonEmptyStringSchema.exactOptional(),
});

export const DeskEchoTickSchema = z.strictObject({
  event: z.literal("result"),
  posture: z.literal("committed"),
  commitId: hex64Schema,
  stateRootBefore: hex64Schema,
  stateRootAfter: hex64Schema,
  worldlineTickAfter: uint64StringSchema,
  basisDigestBefore: hex64Schema,
  basisDigestAfter: hex64Schema,
  basisTickBefore: uint64StringSchema,
  startByte: nonNegativeIntSchema,
  endByte: nonNegativeIntSchema,
  insertedBytes: nonNegativeIntSchema,
  _schema: z.strictObject({
    id: z.literal("desk.echo.tick"),
    version: z.literal("1.0.0"),
  }),
  t: nonNegativeIntSchema,
  seq: nonNegativeIntSchema,
  run: parleyRunIdSchema,
  session: nonEmptyStringSchema.exactOptional(),
  producer: parleyProducerSchema,
});

export const DeskEngineStatusSchema = z.strictObject({
  event: z.literal("result"),
  engine: z.enum(["rust-wasm", "echo-wasm"]),
  _schema: z.strictObject({
    id: z.literal("desk.engine.status"),
    version: z.literal("1.0.0"),
  }),
  t: nonNegativeIntSchema,
  seq: nonNegativeIntSchema,
  run: parleyRunIdSchema,
  session: nonEmptyStringSchema.exactOptional(),
  producer: parleyProducerSchema,
});

`;
  writeFileSync(cliZodPath, `${cliZodText.slice(0, zodStart)}${wireZodBlock}${cliZodText.slice(zodEnd)}`);

  const cliTypesPath = join(cliOut, 'cli.types.ts');
  const cliTypesText = readFileSync(cliTypesPath, 'utf8');
  const typesStart = cliTypesText.indexOf('export interface DeskEchoTick {');
  const typesEnd = cliTypesText.indexOf('export type CliArgs =');
  if (typesStart === -1 || typesEnd === -1 || typesEnd <= typesStart) {
    throw new Error('Expected DeskEchoTick..CliArgs block in src/generated/cli/cli.types.ts');
  }
  const wireTypesBlock = `export interface DeskEchoTick {
  readonly event: "result";
  readonly posture: "committed";
  readonly commitId: string;
  readonly stateRootBefore: string;
  readonly stateRootAfter: string;
  readonly worldlineTickAfter: string;
  readonly basisDigestBefore: string;
  readonly basisDigestAfter: string;
  readonly basisTickBefore: string;
  readonly startByte: number;
  readonly endByte: number;
  readonly insertedBytes: number;
  readonly _schema: {
    readonly id: "desk.echo.tick";
    readonly version: "1.0.0";
  };
  readonly t: number;
  readonly seq: number;
  readonly run: string;
  readonly session?: string;
  readonly producer: {
    readonly tool: string;
    readonly v: string;
    readonly hostname: string;
    readonly pid?: number;
    readonly instance?: string;
  };
}

export interface DeskEngineStatus {
  readonly event: "result";
  readonly engine: "rust-wasm" | "echo-wasm";
  readonly _schema: {
    readonly id: "desk.engine.status";
    readonly version: "1.0.0";
  };
  readonly t: number;
  readonly seq: number;
  readonly run: string;
  readonly session?: string;
  readonly producer: {
    readonly tool: string;
    readonly v: string;
    readonly hostname: string;
    readonly pid?: number;
    readonly instance?: string;
  };
}

`;
  writeFileSync(cliTypesPath, `${cliTypesText.slice(0, typesStart)}${wireTypesBlock}${cliTypesText.slice(typesEnd)}`);

  // Recompute cli.provenance.json digests and byte counts against the committed outputs.
  const provenancePath = join(cliOut, 'cli.provenance.json');
  const provenance = JSON.parse(readFileSync(provenancePath, 'utf8'));
  provenance.sourceDigest = sha256(readFileSync(schema));
  provenance.outputs = provenance.outputs.map((entry) => {
    const fileBytes = readFileSync(join(cliOut, entry.path));
    return {
      ...entry,
      sha256: sha256(fileBytes),
      bytes: fileBytes.length,
    };
  });
  writeFileSync(provenancePath, `${JSON.stringify(provenance, null, 2)}\n`);
}

if (!process.argv.includes('--sync-postprocess')) {
  mkdirSync(generated, { recursive: true });
  mkdirSync(jsonSchemas, { recursive: true });
  mkdirSync(cliOut, { recursive: true });

  run('wesley', ['emit', 'typescript', '--schema', schema, '--out', join(generated, 'desk-application.d.ts')]);
  const ir = run('wesley', ['schema', 'lower', '--schema', schema, '--json', '--human']);
  run('wesley-json-schema', ['emit', '--id-base', 'https://flyingrobots.dev/desk/schemas/', '--out', jsonSchemas], ir);
  run('wesley-cli', ['generate', schema, '--target', 'typescript', '--zod', '--out-dir', cliOut, '--human']);
}

postProcessCliOutputs();
