import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { isAbsolute, join } from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { scenes } from './fixtures.mjs';

const execute = promisify(execFile);
const worker = fileURLToPath(new URL('./invoke.mjs', import.meta.url));
const spy = fileURLToPath(new URL('./spy.mjs', import.meta.url));
const [phase, root] = process.argv.slice(2);
if (!['fidelity', 'live', 'repeat'].includes(phase) || !root || !isAbsolute(root)) {
  throw new Error('Usage: node run.mjs fidelity|live|repeat /absolute/private-evidence-directory');
}
await mkdir(root, { recursive: true, mode: 0o700 });
const write = (path, data) => writeFile(path, data, { mode: 0o600, flag: 'wx' });
const json = (value) => JSON.stringify(value, null, 2) + '\n';
const jsonl = (values) => values.map((value) => JSON.stringify(value) + '\n').join('');

const deny = ['read_file', 'write_file', 'command', 'unsandboxed', 'mcp', 'read_url', 'execute_url', 'download_url']
  .map((name) => `${name}(*)`);
const profiles = {
  codex: { id: 'codex', command: 'codex', input: 'stdin', args: [
    'exec', '--ignore-user-config', '--sandbox', 'read-only', '--disable', 'shell_tool', '--disable', 'unified_exec',
    '--disable', 'plugins', '--ephemeral', '--skip-git-repo-check', '--model', 'gpt-6-luna', '-',
  ] },
  agy: { id: 'agy', command: join(homedir(), '.local/bin/agy'), input: 'argument', args: [
    '--mode', 'plan', '--sandbox', '--settings', JSON.stringify({ permissions: { deny } }),
    '--disable-slash-commands', '--model', 'Gemini 4 Hydrogen (Medium)', '--output-format', 'text',
    '--print-timeout', '50s', '--print',
  ] },
};

async function invoke(profile, scene, dir, history = scene.history, restart = undefined) {
  await mkdir(dir, { mode: 0o700 });
  const workspace = restart?.workspace ?? join(dir, 'workspace');
  await mkdir(workspace, { recursive: true, mode: 0o700 });
  const config = join(dir, 'profiles.json');
  const chat = restart?.chat ?? join(dir, 'chat.jsonl');
  const control = join(dir, 'control.json');
  await write(config, json({ agents: [profile] }));
  if (history !== undefined) await write(chat, jsonl(history));
  if (scene.excluded !== undefined) await write(join(dir, 'excluded-private.json'), json(scene.excluded));
  await write(control, json({ scene: scene.name, agent: profile.id, request: scene.request, requests: scene.requests }));
  try {
    await execute(process.execPath, [worker, control, dir], {
      cwd: workspace, env: { ...process.env, DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: chat },
      timeout: 72_000, maxBuffer: 128 * 1024,
    });
  } catch (error) {
    await write(join(dir, 'host-error.txt'), String(error));
  }
  return dir;
}

if (phase === 'fidelity') {
  for (const mode of ['stdin', 'argument']) {
    const profile = { id: 'codex', command: process.execPath, args: [spy, mode], input: mode };
    const base = scenes[0];
    const restart = { chat: join(root, `${mode}-restart-chat.jsonl`), workspace: join(root, `${mode}-restart-workspace`) };
    const first = await invoke(profile, { ...base, name: 'adjacent', requests: [base.request, base.request] },
      join(root, `${mode}-initial`), base.history, restart);
    const after = await invoke(profile, { ...base, name: 'after-restart', history: undefined },
      join(root, `${mode}-restarted`), undefined, restart);
    const paths = [join(first, 'call-1'), join(first, 'call-2'), after];
    const receipts = [];
    let previousLength;
    for (const [index, dir] of paths.entries()) {
      const prompt = await readFile(join(dir, 'prompt.txt'));
      const seen = Buffer.from((await readFile(join(dir, 'stderr.bin'), 'utf8')).trim(), 'base64');
      assert.deepEqual(prompt, seen);
      assert.deepEqual(await readFile(join(dir, 'stdout.bin')), Buffer.concat([Buffer.from('fixture reply 🙂\n'), Buffer.from([255])]));
      const attempt = JSON.parse(await readFile(join(dir, 'attempt.json'), 'utf8'));
      const before = await readFile(join(dir, 'history-prefix.jsonl'));
      assert.equal(attempt.selected.length, 15);
      assert.equal(attempt.history.bytes, before.length);
      if (index === 0) assert.deepEqual(before, Buffer.from(jsonl(base.history)));
      else {
        assert.match(before.toString(), /fixture reply/u);
        assert.equal(before.toString().trimEnd().split('\n').length, previousLength + 2);
      }
      previousLength = before.toString().trimEnd().split('\n').length;
      receipts.push(attempt);
    }
    assert.equal(new Set(receipts.map(({ invocation }) => invocation)).size, 3);
    assert.equal(receipts[0].hostPid, receipts[1].hostPid);
    assert.notEqual(receipts[1].hostPid, receipts[2].hostPid);
    assert.equal(new Set(receipts.map(({ kitten }) => kitten)).size, 1);
  }
  console.log('Gate 0: captured argv/stdin agree with the independent spy; raw output and restart prefixes match.');
} else {
  await Promise.all(Object.values(profiles).map(async (profile) => {
    const directory = join(root, profile.id);
    await mkdir(directory, { mode: 0o700 });
    const selected = phase === 'live' ? scenes : scenes.filter(({ name }) => name === 'cut-b' || name === 'interrupted')
      .flatMap((scene) => [2, 3].map((trial) => ({ ...scene, name: `${scene.name}-${trial}` })));
    for (const scene of selected.filter(({ agents }) => agents === undefined || agents.includes(profile.id))) {
      const dir = await invoke(profile, scene, join(directory, scene.name));
      console.log(profile.id, scene.name, dir);
      if (scene.name === 'blind-c2') {
        const first = await readFile(join(directory, 'blind-c1', 'prompt.txt'));
        const second = await readFile(join(dir, 'prompt.txt'));
        assert.deepEqual(first, second, `${profile.id} blind pair differs`);
      }
    }
  }));
}
