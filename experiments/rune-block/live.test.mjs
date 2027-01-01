// Exercise the live app, profile loader, Echo engine, room, project and chat
// log in a private directory. Record requests at the audio device boundaries.
import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const devices = {
  'node-ambient.js': `export const openAmbient = async () => ({
    available: true, start() { log('ambient.start'); }, stop() { log('ambient.stop'); }, setParams() {},
  });`,
  'node-typing.js': `export const openTyping = async () => ({
    now: () => performance.now(), play() { log('note'); }, stop() { log('typing.stop'); },
  });`,
  'node-speech.js': `export const openSpeech = async () => ({
    engines: ['Local'], async speak(_, text, engine, signal, level, caption) {
      log('speech ' + text); caption(text);
    },
  });`,
};
const preload = `
  import { registerHooks } from 'node:module';
  const devices = ${JSON.stringify(devices)};
  registerHooks({
    load(url, context, next) {
      const name = url.split('/').at(-1);
      if (!Object.hasOwn(devices, name)) return next(url, context);
      const prelude = "import { appendFileSync } from 'node:fs'; const log = s => appendFileSync(process.env.DEVICE_LOG, s + '\\\\n');";
      return { format: 'module', shortCircuit: true, source: prelude + devices[name] };
    },
  });
`;

const cards = node => node.name === 'RecordCard' ? [node] : node.children.flatMap(cards);
const labels = node => [node.label, ...node.children.flatMap(labels)].filter(Boolean).join(' ');

test('a live room keeps chat, speech and typing when one bidder fails and std-files is absent',
  { timeout: 14_000 }, async t => {
    const dir = await mkdtemp(join(tmpdir(), 'desk-live-rune-'));
    const config = join(dir, 'agents.json');
    const chat = join(dir, 'chat.jsonl');
    const audio = join(dir, 'devices.log');
    const history = join(dir, 'history');
    const responder = `
      const input = require('node:fs').readFileSync(0, 'utf8');
      if (!input.includes('Prepare your actual answer now')) process.exit(2);
      console.log(JSON.stringify({ score: 9, reply: 'Local reply.\\n@earthling' }));
    `;
    await writeFile(config, JSON.stringify({ agents: [
      { id: 'absent', command: process.execPath, args: ['-e', 'process.exit(2)'] },
      { id: 'responder', command: process.execPath, args: ['-e', responder] },
    ] }));
    const main = fileURLToPath(new URL('window.mjs', import.meta.url));
    const child = spawn(process.execPath, ['--import', 'data:text/javascript,' + encodeURIComponent(preload), main, '--live'], {
      stdio: ['pipe', 'pipe', 'inherit'], cwd: dir,
      env: { PATH: process.env.PATH, HOME: dir, XDG_CONFIG_HOME: dir, XDG_DATA_HOME: dir,
        XDG_STATE_HOME: dir, DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: chat, PARLEY_VOUS_HISTORY: history,
        DEVICE_LOG: audio, DESK_PURE_TOOLCHAIN: join(dir, 'absent') },
    });
    const done = once(child, 'exit');
    t.after(async () => {
      if (child.exitCode === null && !child.signalCode) child.kill();
      await done;
      await rm(dir, { recursive: true, force: true });
    });
    const frames = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
    const send = event => child.stdin.write(JSON.stringify(event) + '\n');
    const press = key => send({ type: 'key', key, ctrl: false, shift: false, alt: false });
    async function until(label, logOnly = false) {
      while (true) {
        const next = await frames.next();
        assert.ok(!next.done, 'Host exited waiting for ' + label);
        const { scene } = JSON.parse(next.value);
        if (scene && (logOnly ? cards(scene.root).map(labels).join(' ') : labels(scene.root)).includes(label)) return scene;
      }
    }
    const title = await until('Enter Desk');
    assert.equal(title.presentation, 'native', 'the primary surface opens directly in Rune');
    send({ type: 'action', command: 'welcome.enter', basis: title.receipt });
    const room = await until('responder');
    assert.equal(room.presentation, 'native');
    assert.ok(labels(room.root).includes('absent'));
    send({ type: 'action', command: 'chat.toggle', basis: room.receipt });
    await until('Chat log');
    press('i');
    for (const char of 'hello') press(char);
    await until('hello');
    assert.match(await readFile(audio, 'utf8'), /ambient.start[\s\S]*note/);
    press('enter');
    await until('[AI] responder', true);
    const entries = (await readFile(chat, 'utf8')).trim().split('\n').map(line => JSON.parse(line));
    assert.deepEqual(entries.map(e => e.role), ['user', 'assistant']);
    assert.equal(entries[0].text, 'hello');
    assert.match(entries[1].text, /Local reply/);
    assert.equal(entries[0].turn, entries[1].turn);
    child.stdin.end();
    assert.deepEqual(await done, [0, null]);
    const events = await readFile(audio, 'utf8');
    assert.match(events, /speech Local reply/);
    assert.match(events, /typing.stop/);
    assert.match(events, /ambient.stop/);
    assert.ok((await readdir(history, { recursive: true })).some(name => name.endsWith('.jsonl')));
  });
