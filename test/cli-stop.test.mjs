import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { channel } from 'node:diagnostics_channel';
import test from 'node:test';
import { openHumanRoom } from './human-room.mjs';

// The synthetic CLI exits on EOF. Neither fake delivers a signal, even if
// a regression asks it to target the wrong process group.
function cliStopFixture(t, phase, denied) {
  const control = new AbortController();
  const closed = Promise.withResolvers();
  const marker = 'desk-bid-stop-fixture';
  const attempts = [], warnings = [], released = [];
  const signalProcess = (pid, signal) => {
    attempts.push([pid, signal]);
    if (denied) throw Object.assign(Error('private host detail'), { code: 'EPERM' });
    return true;
  };
  t.mock.method(process, 'kill', signalProcess);
  t.mock.method(process, 'emitWarning', message => warnings.push(message));
  const spawned = channel('child_process');
  const observe = ({ process: child }) => child.once('spawn', () => {
    if (child.spawnargs.at(-1) !== marker) return;
    t.mock.method(child, 'kill', signal => signalProcess(child.pid, signal));
    child.once('close', () => closed.resolve(process.platform === 'win32' ? child.pid : -child.pid));
    if (phase === 'spawn') {
      control.abort();
      released.push(child.stdout.destroyed && child.stderr.destroyed);
    }
    else child.once('exit', () => control.abort());
  });
  spawned.subscribe(observe);
  t.after(() => spawned.unsubscribe(observe));
  const profile = { id: 'local', input: 'stdin', command: process.execPath, args: ['-e', 'process.stdin.resume()', '--', marker] };
  return { profile, control, attempts, warnings, released, target: closed.promise };
}

for (const phase of ['spawn', 'exit']) {
  test('pending bid stops safely at CLI ' + phase + ' despite signal denial', { timeout: 5000 }, async t => {
    const { agents } = await openHumanRoom(t);
    const { profile, control, attempts, warnings, released, target } = cliStopFixture(t, phase, true);
    const result = await agents.bid(profile, [], control.signal);
    const pid = await target;
    assert.equal(result.pass, true);
    assert.deepEqual(released, phase === 'spawn' ? [true] : []);
    assert.equal(result.prepared, undefined);
    assert.deepEqual(attempts, phase === 'spawn' ? [[pid, 'SIGKILL']] : []);
    assert.deepEqual(warnings, phase === 'spawn' ? ['Could not confirm agent stop (EPERM).'] : []);
    assert.equal(result.error, warnings[0]);
    assert.equal(result.stopError, phase === 'spawn' ? 'EPERM' : undefined);
  });
}

test('a CLI stop never escalates against an exited process group', { timeout: 5000 }, async t => {
  const { agents } = await openHumanRoom(t);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { profile, control, attempts, target } = cliStopFixture(t, 'spawn', false);
  const context = { speaker: 'codex', text: 'Hello', topic: 'greeting', mode: 'Natural', tendency: 'Normal' };
  await agents.interject(profile, context, control.signal);
  const pid = await target;
  t.mock.timers.tick(2500);
  assert.deepEqual(attempts, [[pid, 'SIGKILL']]);
});

test('Stop ends a same-group CLI helper even if it ignores TERM', {
  skip: process.platform === 'win32', timeout: 7500,
}, async t => {
  const { agents, env } = await openHumanRoom(t);
  const marker = env.DESK_CHAT_LOG + '.helper';
  const helper = `
    process.on('SIGTERM', () => {});
    process.stdout.write('ready');
    setTimeout(() => require('node:fs').writeFileSync(process.argv[1], 'survived'), 2300);
  `;
  const leader = `
    require('node:child_process').spawn(process.execPath, ['-e', ${JSON.stringify(helper)}, process.argv[1]], {
      stdio: ['ignore', 'inherit', 'inherit'],
    });
  `;
  const control = new AbortController();
  const spawned = channel('child_process');
  const ready = Promise.withResolvers();
  const observe = ({ process: child }) => child.once('spawn', () => {
    if (child.spawnargs.at(-1) !== marker) return;
    child.stdout.once('data', () => { control.abort(); ready.resolve(); });
  });
  spawned.subscribe(observe);
  t.after(() => spawned.unsubscribe(observe));
  const result = agents.bid({ id: 'local', command: process.execPath, args: ['-e', leader, marker], input: 'stdin' }, [], control.signal);
  await ready.promise;
  assert.equal((await result).pass, true);
  await new Promise(resolve => setTimeout(resolve, 2500));
  assert.equal(existsSync(marker), false);
});
