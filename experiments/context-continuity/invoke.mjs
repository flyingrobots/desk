import { createHash } from 'node:crypto';
import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { mkdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { openAgents } from '../../dist/node-agents.js';

const [controlPath, evidencePath] = process.argv.slice(2);
const control = JSON.parse(await readFile(controlPath, 'utf8'));
let attemptPath = evidencePath;
let turnInvocations = 0;
const writeAt = (dir, file, value) => writeFileSync(join(dir, file), value, { mode: 0o600, flag: 'wx' });
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

const agents = await openAgents(({ id, turn, profile, prompt, context }) => {
  const invocationIndex = turnInvocations++;
  const invocationDir = invocationIndex === 0 ? attemptPath : join(attemptPath, `followup-${invocationIndex}`);
  if (invocationIndex > 0) mkdirSync(invocationDir, { mode: 0o700 });
  const write = (file, value) => writeAt(invocationDir, file, value);
  write('history-prefix.jsonl', context.prefix);
  write('prompt.txt', prompt);
  write('attempt.json', JSON.stringify({
    invocation: id, turn, kitten: `synthetic:${profile.id}`, hostPid: process.pid,
    command: profile.command, args: profile.args, transport: profile.input,
    history: { bytes: context.prefix.length, sha256: sha256(context.prefix), totalMessages: context.totalMessages },
    prompt: { bytes: prompt.length, sha256: sha256(prompt) },
    selectionPolicy: profile.input === 'argument'
      ? 'bounded-full-history-120k-utf8-bytes'
      : 'bounded-full-history-120k-chars',
    selected: context.recent,
    providerRequest: 'unobserved', priorProviderSession: 'no resume requested; provider internals unobserved',
  }, null, 2) + '\n');
  write('stdout.bin', Buffer.alloc(0));
  write('stderr.bin', Buffer.alloc(0));
  let retained = 0;
  let exhausted = false;
  function retain(file, bytes) {
    const room = Math.max(0, 1024 * 1024 - retained);
    if (bytes.length > room) exhausted = true;
    appendFileSync(join(invocationDir, file), bytes.subarray(0, room));
    retained += Math.min(room, bytes.length);
    if (exhausted) dispose?.();
  }
  return {
    stdout: (bytes) => retain('stdout.bin', bytes),
    stderr: (bytes) => retain('stderr.bin', bytes),
    ended: (outcome) => write('exit.json', JSON.stringify({ ...outcome, exhausted }, null, 2) + '\n'),
  };
}, undefined, { sessionNonce: '0000000000000000' });
if (agents.configError !== undefined) throw new Error(agents.configError);
const profile = agents.profiles.find(({ id }) => id === control.agent);
if (profile === undefined) throw new Error('Synthetic profile was not loaded.');
writeAt(evidencePath, 'host.json', JSON.stringify({ pid: process.pid, scene: control.scene }, null, 2) + '\n');

let dispose;
async function runTurn(request) {
  turnInvocations = 0;
  let timer;
  const result = await new Promise((resolve) => {
    const run = agents.start(profile, request, (event) => {
      if (event.type === 'agent.ended') resolve(event);
    }, undefined, true);
    dispose = () => run.dispose();
    timer = setTimeout(dispose, 60_000);
  });
  clearTimeout(timer);
  writeAt(attemptPath, 'result.json', JSON.stringify(result, null, 2) + '\n');
}

if (Array.isArray(control.requests)) {
  for (const [index, request] of control.requests.entries()) {
    attemptPath = join(evidencePath, `call-${index + 1}`);
    await mkdir(attemptPath, { mode: 0o700 });
    await runTurn(request);
  }
} else {
  await runTurn(control.request);
}
