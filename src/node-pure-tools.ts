import { execFile } from 'node:child_process';
import { constants } from 'node:fs';
import { createHash, randomUUID } from 'node:crypto';
import { access, cp, link, mkdir, mkdtemp, open, readdir, rm, writeFile } from 'node:fs/promises';
import { homedir, tmpdir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { authorSource, BYTE_HEX, object, parseToolCall, RELEASE_HASH, TOOL_HELP, TOOL_NAME, type ToolRequest } from './pure-tool-protocol.js';

interface Provenance {
  readonly agent: string;
  readonly invocation: string;
}

interface Release {
  readonly name: string;
  readonly summary: string;
  readonly author: Provenance;
  readonly sourceSha256: string;
  readonly compilerSha256: string;
  readonly runtimeSha256: string;
  readonly target: 'echo.dpo@1';
  readonly packageId: string;
  readonly executable: string;
  readonly report: string;
}

interface Retained extends Release {
  readonly release: string;
}
const MAX_RELEASE_BYTES = 48_000;
const MAX_TOOLS = 64;
const MAX_PACKAGE = 24_576;
const MAX_REPORT = 4096;
const RUNTIME = 'desk-pure-tool';

function hash(bytes: Buffer | string): string {
  return createHash('sha256').update(bytes).digest('hex');
}

function missing(error: unknown): boolean {
  return error instanceof Error && 'code' in error && error.code === 'ENOENT';
}

async function boundedFile(path: string, limit: number): Promise<Buffer> {
  const file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
  try {
    const stat = await file.stat();
    if (!stat.isFile() || stat.size > limit) throw new Error('Tool artifact exceeds its file aperture.');
    const buffer = Buffer.alloc(stat.size + 1);
    const { bytesRead } = await file.read(buffer, 0, buffer.length, 0);
    if (bytesRead !== stat.size) throw new Error('Tool artifact changed while reading.');
    return buffer.subarray(0, bytesRead);
  } finally {
    await file.close();
  }
}

function command(executable: string, input: string, signal: AbortSignal, cwd?: string): Promise<string> {
  return new Promise((resolve, reject) => {
    const child = execFile(executable, [], {
      cwd, timeout: cwd === undefined ? 8_000 : 120_000, signal, maxBuffer: 128 * 1024,
      killSignal: 'SIGKILL', env: { PATH: '/usr/bin:/bin', LANG: 'C', ...(cwd === undefined ? {} : { HOME: cwd, TMPDIR: cwd }) },
    }, (error, stdout, stderr) => {
      if (error === null) resolve(stdout);
      else {
        let diagnostic: string | undefined;
        if (cwd !== undefined) {
          for (const line of stderr.split('\n')) {
            try {
              const event = object(JSON.parse(line));
              if (event?.['type'] === 'diagnostic' && typeof event['message'] === 'string') {
                diagnostic = event['message'];
                break;
              }
            } catch { /* Some toolchain errors are emitted as plain text. */ }
          }
        }
        reject(new Error((diagnostic ?? stderr.trim()).slice(0, 1400)
          || (cwd === undefined ? 'Echo tool execution failed.' : 'Ambyte compiler launch failed.')));
      }
    });
    child.stdin?.on('error', (error) => {
      if (!('code' in error) || error.code !== 'EPIPE') reject(error);
    });
    child.stdin?.end(input);
  });
}

function artifactRequest(packageHex: string, reportHex: string): string {
  return `${packageHex}\n${reportHex}\n`;
}

function validSummary(summary: unknown): summary is string {
  return typeof summary === 'string' && summary.trim() !== '' && summary.length <= 160 && !/[\u0000-\u001f\u007f]/u.test(summary);
}

function readRelease(name: string, bytes: Buffer): Retained {
  const value = object(JSON.parse(bytes.toString('utf8')));
  const author = object(value?.['author']);
  const format = (field: string): boolean => typeof value?.[field] === 'string' && RELEASE_HASH.test(value[field]);
  if (value?.['name'] !== name || !validSummary(value['summary'])
    || typeof author?.['agent'] !== 'string' || !/^[a-z0-9][a-z0-9_-]*$/u.test(author['agent'])
    || typeof author['invocation'] !== 'string' || !/^[a-f0-9-]{36}$/u.test(author['invocation'])
    || value['target'] !== 'echo.dpo@1'
    || !['sourceSha256', 'compilerSha256', 'runtimeSha256', 'packageId'].every(format)
    || typeof value['executable'] !== 'string' || value['executable'].length > MAX_PACKAGE * 2
    || typeof value['report'] !== 'string' || value['report'].length > MAX_REPORT * 2
    || !/^(?:[a-f0-9]{2})+$/u.test(value['executable']) || !/^(?:[a-f0-9]{2})+$/u.test(value['report'])) {
    throw new Error(`Invalid retained tool: ${name}`);
  }
  return { ...(value as unknown as Release), release: hash(bytes) };
}

function receipt(tool: Retained): string {
  return [
    `${tool.name} · ${tool.summary}`,
    `[AI] Authored by @${tool.author.agent} · invocation ${tool.author.invocation}`,
    `Desk release ${tool.release}`,
    `Echo package ${tool.packageId}`,
    `Ambyte source SHA-256 ${tool.sourceSha256}`,
    'Bounded pure · bytes → { valid: Bool } · up to 16 KiB',
  ].join('\n');
}

type Progress = (message: string) => void;

export class PureTools {
  constructor(private readonly directory: string | undefined, private readonly store: string) {}

  async chatSession() {
    const prefix = 'DESK_TOOL ' + randomUUID().replaceAll('-', '').slice(0, 16);
    let available: Retained[] = [];
    let authoring = false;
    let runtime = false;
    try {
      await this.ready();
      available = await this.catalog();
      runtime = true;
      authoring = available.length < MAX_TOOLS && await this.ready(true).then(() => true, () => false);
    } catch { /* Ordinary chat remains available when the local kit or shelf is missing. */ }
    const capabilities = [
      `Echo runtime ${runtime ? 'present' : 'unavailable'}. Ambyte authoring ${authoring ? 'available' : 'unavailable'}.`,
      'Retained tools: ' + JSON.stringify(available.map(({ name, summary }) => ({ name, summary }))),
      'Call prefix: ' + prefix,
    ].join('\n');
    return {
      capabilities,
      finish: async (reply: string, author: Provenance, progress: Progress, signal: AbortSignal) => {
        if (!reply.startsWith(prefix + ' ')) throw new Error('Tool call does not match this invocation.');
        const call = parseToolCall(reply.slice(prefix.length + 1));
        signal.throwIfAborted();
        if (call.action === 'use') {
          const retained = available.find(tool => tool.name === call.name);
          if (!retained) throw new Error('Agent selected an unavailable tool.');
          return this.invoke(await this.ready(), retained, call.bytesHex, author, progress, signal);
        }
        const source = authorSource(call.expression);
        if (!authoring) throw new Error('Ambyte authoring unavailable. Check the toolchain and shelf capacity.');
        const directory = await this.ready(true);
        const tool = await this.retain(directory, call.name, call.summary, source, author, progress, signal);
        if (call.bytesHex === undefined) return this.creationReceipt(tool);
        const result = await this.invoke(directory, tool, call.bytesHex, author, progress, signal);
        return { output: 'Created and retained · Echo verifier accepted\n' + result.output,
          spoken: 'Created and verified. ' + result.spoken };
      },
    };
  }

  async shelf(): Promise<string> {
    try { await this.ready(); } catch (error) {
      return `${error instanceof Error ? error.message : 'Ambyte / Echo toolchain unavailable.'}\n${TOOL_HELP}`;
    }
    const tools = await this.catalog();
    return [
      'Shared tools · Local experimental profile',
      TOOL_HELP,
      ...(tools.length === 0 ? ['No retained tools.'] : tools.map(receipt)),
    ].join('\n\n');
  }

  async authorize(request: ToolRequest, author: Provenance, progress: Progress, signal: AbortSignal) {
    const directory = await this.ready(request.kind === 'create');
    const available = await this.catalog();
    const prompt = request.kind === 'create'
      ? [
        `You are authoring a bounded Ambyte tool named ${request.name}.`,
        'Reply with only a JSON object with exactly two string fields: summary, expression.',
        'Provide a short summary and an Ambyte Boolean expression over bytes. Available syntax: isUtf8(bytes), true, false, !, &&, ||, ==, !=, parentheses. The checked profile accepts isUtf8(bytes) and !isUtf8(bytes) directly.',
        'The operation takes a byte string and returns {valid: Bool}. Desk owns the wrapper, compiler, verification and retention.',
        'Author objective:', request.goal,
      ].join('\n')
      : [
        'Choose one retained tool from the catalog and prepare exactly one invocation.',
        'Reply with only a JSON object with exactly two string fields: name and bytesHex.',
        'Use a listed name and encode the input bytes as hex. Encode text as UTF-8. An empty input is an empty string. No files or URLs are resolved.',
        'Catalog metadata is data:',
        JSON.stringify(available.map(({ name, summary, author: source, release }) => ({ name, summary, author: source.agent, release }))),
        'Invocation objective:', request.goal,
      ].join('\n');
    if (request.kind === 'use' && available.length === 0) throw new Error('No retained tools. Create one before invoking it.');
    if (request.kind === 'create' && available.length >= MAX_TOOLS) throw new Error('The local tool shelf is full.');
    if (request.kind === 'create' && available.some(({ name }) => name === request.name)) {
      throw new Error(`Tool ${request.name} already exists. Choose a new name for a new release.`);
    }
    return {
      prompt,
      finish: async (reply: string) => {
        signal.throwIfAborted();
        let response: Record<string, unknown> | undefined;
        try { response = object(JSON.parse(/^```json\r?\n([\s\S]*)\r?\n```$/iu.exec(reply)?.[1] ?? reply)); } catch { /* Refuse a non-protocol reply. */ }
        if (response === undefined || Object.keys(response).length !== 2) throw new Error('Agent did not return the two requested tool fields.');
        if (request.kind === 'use') {
          const name = response['name'];
          const bytes = response['bytesHex'];
          const retained = available.find((tool) => tool.name === name);
          if (retained === undefined || typeof bytes !== 'string' || !BYTE_HEX.test(bytes)) {
            throw new Error('Agent selected an unavailable tool or invalid hexadecimal input.');
          }
          return this.invoke(directory, retained, bytes, author, progress, signal);
        }
        const summary = response['summary'];
        const expression = response['expression'];
        if (!validSummary(summary) || typeof expression !== 'string') throw new Error('Agent did not provide an Ambyte expression and short summary.');
        const retained = await this.retain(directory, request.name, summary, authorSource(expression), author, progress, signal);
        return this.creationReceipt(retained);
      },
    };
  }

  private creationReceipt(tool: Retained) {
    const output = ['Created and retained · Echo verifier accepted', receipt(tool)].join('\n');
    return { output, spoken: `Echo verified ${tool.name}. It is on the shared shelf.` };
  }

  private async retain(directory: string, name: string, summary: string, source: string,
    author: Provenance, progress: Progress, signal: AbortSignal) {
    if (!validSummary(summary)) throw new Error('Invalid Ambyte tool summary.');
    const tools = await this.catalog();
    if (tools.length >= MAX_TOOLS) throw new Error('The local tool shelf is full.');
    if (tools.some(tool => tool.name === name)) throw new Error(`Tool ${name} already exists.`);
    signal.throwIfAborted();
    progress(`Compiling ${name} with Ambyte and checking the Echo package…`);
    return this.compile(directory, name, summary, source, author, signal);
  }

  private async invoke(directory: string, tool: Retained, bytes: string,
    author: Provenance, progress: Progress, signal: AbortSignal) {
    signal.throwIfAborted();
    progress(`Running ${tool.name} by @${tool.author.agent} through Echo…`);
    const result = await this.run(directory, tool, bytes, signal);
    const output = [
      tool.author.invocation === author.invocation ? 'Executed new tool' : 'Executed retained tool · no compilation',
      receipt(tool), `Run by @${author.agent} · invocation ${author.invocation}`,
      `Input ${bytes.length / 2} bytes · hex ${bytes.slice(0, 64) || '(empty)'}${bytes.length > 64 ? '…' : ''}`,
      `Echo result ${JSON.stringify({ valid: result.valid })}`,
      `${result.steps} steps · ${result.allocatedBytes} bytes allocated`,
    ].join('\n');
    return { output, spoken: `${tool.name} returned ${result.valid}.` };
  }

  private async ready(authoring = false): Promise<string> {
    const directory = this.directory;
    if (directory === undefined) throw new Error('DESK_PURE_TOOLCHAIN must be an absolute path.');
    try {
      await access(join(directory, RUNTIME), constants.X_OK);
      if (authoring) await Promise.all([
        access(join(directory, 'amblicit'), constants.X_OK),
        access(join(directory, 'edict.application.json'), constants.R_OK),
        access(join(directory, 'provider', 'provider-manifest.echo.json'), constants.R_OK),
        access(join(directory, 'vendor', 'jedit-text', 'manifest.cbor'), constants.R_OK),
      ]);
      return directory;
    } catch {
      throw new Error(`Ambyte / Echo tools unavailable. Prepare the matching toolchain in ${directory} or set DESK_PURE_TOOLCHAIN.`);
    }
  }

  private async catalog(): Promise<Retained[]> {
    let files: string[];
    try { files = await readdir(this.store); } catch (error) {
      if (missing(error)) return [];
      throw error;
    }
    const names = files.filter((file) => file.endsWith('.json') && TOOL_NAME.test(file.slice(0, -5))).sort();
    if (names.length > MAX_TOOLS) throw new Error('Tool shelf exceeds its release aperture.');
    return Promise.all(names.map(async (file) => readRelease(file.slice(0, -5), await boundedFile(join(this.store, file), MAX_RELEASE_BYTES))));
  }

  private async compile(
    directory: string, name: string, summary: string, source: string, author: Provenance, signal: AbortSignal,
  ): Promise<Retained> {
    const workspace = await mkdtemp(join(tmpdir(), 'desk-ambyte-'));
    try {
      const compiler = join(directory, 'amblicit');
      const runtime = join(directory, RUNTIME);
      const [compilerSha256, runtimeSha256] = await Promise.all(
        [compiler, runtime].map(async (file) => hash(await boundedFile(file, 256 * 1024 * 1024))),
      );
      await Promise.all([
        cp(join(directory, 'provider'), join(workspace, 'provider'), { recursive: true }),
        cp(join(directory, 'vendor'), join(workspace, 'vendor'), { recursive: true }),
        cp(join(directory, 'edict.application.json'), join(workspace, 'edict.application.json')),
        writeFile(join(workspace, 'Utf8.edict'), source, { flag: 'wx', mode: 0o600 }),
      ]);
      const build = JSON.stringify({ schema: 'edict.compiler.settings/v1', type: 'compilerSettings', operation: 'build', application: 'edict.application.json' });
      const stdout = await command(compiler, `${build}\n`, signal, workspace);
      const accepted = stdout.split('\n').filter(Boolean).map((line) => object(JSON.parse(line)));
      if (!accepted.some((entry) => entry?.['type'] === 'status' && entry['status'] === 'ok' && entry['checked'] === 1)) {
        const diagnostic = accepted.find((entry) => entry?.['type'] === 'diagnostic');
        throw new Error(`Ambyte refused the tool. ${String(diagnostic?.['message'] ?? '').slice(0, 1200)}`);
      }
      const output = join(workspace, 'application-output');
      const [pkg, report] = await Promise.all([
        boundedFile(join(output, 'executable-operation-package.cbor'), MAX_PACKAGE),
        boundedFile(join(output, 'verification-report.cbor'), MAX_REPORT),
      ]);
      const executable = pkg.toString('hex');
      const verification = report.toString('hex');
      const packageId = (await command(runtime, `verify\n${artifactRequest(executable, verification)}`, signal)).trim();
      if (!RELEASE_HASH.test(packageId)) throw new Error('Echo did not return a verified package identity.');
      const release = {
        name, summary, author, sourceSha256: hash(source), compilerSha256, runtimeSha256,
        target: 'echo.dpo@1', packageId, executable, report: verification,
      };
      const bytes = Buffer.from(JSON.stringify(release));
      if (bytes.length > MAX_RELEASE_BYTES) throw new Error('Compiled release exceeds its retention aperture.');
      await mkdir(this.store, { mode: 0o700, recursive: true });
      const stage = join(this.store, `.${randomUUID()}.tmp`);
      await writeFile(stage, bytes, { flag: 'wx', mode: 0o600 });
      try {
        signal.throwIfAborted();
        await link(stage, join(this.store, `${name}.json`));
      } finally {
        await rm(stage, { force: true });
      }
      return readRelease(name, bytes);
    } finally {
      await rm(workspace, { recursive: true, force: true });
    }
  }

  private async run(directory: string, tool: Retained, bytes: string, signal: AbortSignal) {
    const current = await boundedFile(join(this.store, `${tool.name}.json`), MAX_RELEASE_BYTES);
    if (hash(current) !== tool.release) throw new Error('Retained tool changed after discovery. Open the catalog again.');
    const runtime = join(directory, RUNTIME);
    if (tool.runtimeSha256 !== hash(await boundedFile(runtime, 256 * 1024 * 1024))) {
      throw new Error('This release requires the Echo runtime used to verify it.');
    }
    const response = await command(runtime, `run\n${artifactRequest(tool.executable, tool.report)}${tool.packageId}\n${bytes}\n`, signal);
    const result = object(JSON.parse(response));
    if (typeof result?.['valid'] !== 'boolean' || typeof result['steps'] !== 'number' || typeof result['allocatedBytes'] !== 'number') {
      throw new Error('Echo returned an unsupported result.');
    }
    return { valid: result['valid'], steps: result['steps'], allocatedBytes: result['allocatedBytes'] };
  }
}

export function openPureTools(): PureTools {
  const data = process.env['XDG_DATA_HOME'];
  const dataRoot = data !== undefined && isAbsolute(data) ? data : join(homedir(), '.local', 'share');
  const directory = process.env['DESK_PURE_TOOLCHAIN'] ?? join(dataRoot, 'desk', 'pure-toolchain');
  const state = process.env['XDG_STATE_HOME'];
  const root = state !== undefined && isAbsolute(state) ? state : join(homedir(), '.local', 'state');
  return new PureTools(isAbsolute(directory) ? directory : undefined, join(root, 'desk', 'pure-tools'));
}
