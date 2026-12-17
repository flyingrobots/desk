import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from '../dist/desk-app.js';
import { openAgents, parseAgentProfiles } from '../dist/node-agents.js';

function fakeDraftEngine() {
  let onDraft;
  return {
    subscribeToDraft(handler) {
      onDraft = handler;
      return { dispose() {} };
    },
    dispatch(command) {
      if (command.type === 'prompt.submit') return { type: 'prompt.submitted', text: command.text };
      onDraft({ type: 'draft.changed', text: command.text, revision: 1n });
    },
  };
}

test('agent profiles reject ambiguous IDs and validate executable arguments', () => {
  const echo = { id: 'echo', command: 'cat' };
  assert.deepEqual(parseAgentProfiles({ agents: [echo] }), [{ ...echo, args: [], input: 'stdin' }]);
  assert.throws(() => parseAgentProfiles({ agents: [echo, echo] }), /unique lowercase id/u);
  assert.throws(() => parseAgentProfiles({ agents: [{ ...echo, args: [5] }] }), /string arguments/u);
});

test('Desk routes a per-message override to a real local subprocess and streams its output', { timeout: 5000 }, async (t) => {
  const root = await mkdtemp(join(tmpdir(), 'desk-agent-test-'));
  const config = join(root, 'agents.json');
  const previous = process.env.DESK_AGENTS_CONFIG;
  t.after(async () => {
    if (previous === undefined) delete process.env.DESK_AGENTS_CONFIG;
    else process.env.DESK_AGENTS_CONFIG = previous;
    await rm(root, { recursive: true, force: true });
  });
  process.env.DESK_AGENTS_CONFIG = config;
  await writeFile(config, JSON.stringify({ agents: [
    { id: 'echo', command: process.execPath, args: ['-e', 'process.stdin.pipe(process.stdout)'] },
    { id: 'arg', command: process.execPath, args: ['-e', 'process.stderr.write("diagnostic\\n"); process.stdout.write("Reply: " + process.argv[1])', '--'], input: 'argument' },
  ] }));
  const loaded = await openAgents();
  assert.equal(loaded.configError, undefined);
  let ended;
  const finished = new Promise((resolve) => { ended = resolve; });
  const ctx = initDefaultContext();
  const runtime = await testRuntime(createDeskApp(ctx, fakeDraftEngine(), undefined, {
    ...loaded,
    start(profile, prompt, emit) {
      return loaded.start(profile, prompt, (event) => {
        emit(event);
        if (event.type === 'agent.ended') ended(event);
      });
    },
  }), { ctx, pulseFps: false });
  t.after(() => runtime.teardown());
  await runtime.resize(100, 24);
  await runtime.press('\x1bOQ');
  await runtime.press('\x1b[F');
  await runtime.press('\x1b[A');
  await runtime.press('\r');
  assert.equal(runtime.model.settings.agent, 'echo');
  await runtime.press('\x1b');

  await runtime.press('i');
  for (const key of '@arg hello $(date)') await runtime.press(key);
  await runtime.press('\r');
  assert.equal((await finished).error, undefined);
  await runtime.settle();
  assert.equal(runtime.model.agentRun.id, 'arg');
  assert.equal(runtime.model.agentRun.output.includes('diagnostic'), true);
  assert.equal(runtime.model.agentRun.running, false);
  assert.equal(runtime.model.settings.agent, 'echo');
  assert.equal(runtime.model.text, '');
  assert.equal(runtime.model.view, 'workspace');
  assert.equal(runtime.model.flash.text, '[AI] arg\nReply: hello $(date)');
  const frame = Array.from({ length: 24 }, (_, row) => runtime.frame.getRow(row).map(({ char }) => char).join(''));
  assert.match(frame.join('\n'), /Reply: hello \$\(date\)/u);

  const echo = loaded.profiles.find(({ id }) => id === 'echo');
  let echoed = '';
  const result = await new Promise((resolve) => {
    loaded.start(echo, 'line one\nline two', (event) => {
      if (event.type === 'agent.output') echoed += event.text;
      else resolve(event);
    });
  });
  assert.equal(result.error, undefined);
  assert.equal(echoed, 'line one\nline two');
});
