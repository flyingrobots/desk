import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { cp, mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { PureTools } from '../dist/node-pure-tools.js';
import { authorSource, toolRequest } from '../dist/pure-tool-protocol.js';

test('authoring accepts only the bounded Ambyte predicate syntax', () => {
  assert.deepEqual(toolRequest('/tool create utf8-check Check UTF-8'), {
    kind: 'create', name: 'utf8-check', goal: 'Check UTF-8',
  });
  assert.equal(toolRequest('/tool create ../../escape Bad'), undefined);
  assert.match(authorSource('!isUtf8(bytes)'), /return if \(!isUtf8\(bytes\)\)/u);
  assert.throws(() => authorSource('true; import tool.exfiltrate'), /predicate/u);
  assert.throws(() => authorSource('isUtf8(bytes)\nfalse'), /predicate/u);
});

const toolchain = process.env['DESK_PURE_TOOLS_TEST'];
test('a fresh consumer runs a retained release with no compiler installed', {
  skip: toolchain === undefined ? 'Set DESK_PURE_TOOLS_TEST to the prepared native toolchain.' : false,
}, async () => {
  const root = await mkdtemp(join(tmpdir(), 'desk-pure-test-'));
  try {
    const storage = join(root, 'releases');
    const readerKit = join(root, 'runtime-only');
    await mkdir(readerKit);
    await cp(join(toolchain, 'desk-pure-tool'), join(readerKit, 'desk-pure-tool'));
    const cancel = new AbortController();
    const author = { agent: 'author', invocation: randomUUID() };
    const reader = { agent: 'reader', invocation: randomUUID() };
    const create = await new PureTools(toolchain, storage).authorize({
      kind: 'create', name: 'utf8-check', goal: 'Validate UTF-8',
    }, author, () => {}, cancel.signal);
    const { output: result, spoken: creation } = await create.finish(JSON.stringify({ summary: 'Validate UTF-8', expression: 'isUtf8(bytes)' }));
    assert.match(creation, /utf8-check/u);
    assert.match(result, /Echo verifier accepted/u);
    const release = join(storage, 'utf8-check.json');
    const original = await readFile(release);
    const newSession = new PureTools(readerKit, storage);
    const chat = await newSession.chatSession();
    const context = chat.capabilities;
    assert.match(context, /utf8-check/u);
    assert.match(context, /authoring unavailable/iu);
    assert.doesNotMatch(context, /package jedit|isUtf8|\.json/u);
    assert.match(await newSession.shelf(), /Authored by @author/u);
    const use = await newSession.authorize({
      kind: 'use', goal: 'Check FF',
    }, reader, () => {}, cancel.signal);
    assert.match(use.prompt, /utf8-check/u);
    assert.doesNotMatch(use.prompt, /isUtf8\(bytes\)|package jedit/u);
    const { output, spoken } = await use.finish('{"name":"utf8-check","bytesHex":"ff"}');
    assert.match(spoken, /utf8-check.*false/u);
    assert.match(output, /no compilation/u);
    assert.match(output, /Run by @reader/u);
    assert.match(output, /\{"valid":false\}/u);
    assert.deepEqual(await readFile(release), original);
    await assert.rejects(use.finish('{"name":"utf8-check","bytesHex":"file:///etc/passwd"}'), /invalid hexadecimal/u);
    await writeFile(release, Buffer.concat([original, Buffer.from(' ')]));
    await assert.rejects(use.finish('{"name":"utf8-check","bytesHex":"ff"}'), /changed after discovery/u);
    const prefix = context.match(/^Call prefix: (.*)$/mu)[1];
    const call = prefix + ' {"action":"use","name":"utf8-check","bytesHex":"ff"}';
    await assert.rejects(chat.finish(call, reader, () => {}, cancel.signal), /changed after discovery/u);
    const another = await newSession.chatSession();
    await assert.rejects(another.finish(call, reader, () => {}, cancel.signal), /invocation/u);
  } finally {
    await rm(root, { force: true, recursive: true });
  }
});

test('Studio loads the advertised Echo revision and never falls back to disk', { skip: !toolchain }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'desk-track-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tools = new PureTools(toolchain, root);
  const path = 'cosmic-drift.json';
  const text = JSON.stringify({ name: 'Cosmic Drift', patches: [{ waveform: 'sine' }], notes: [{ velocity: 58 }] });
  await tools.project.transact('ada', [{ op: 'create', path, text }]);
  const session = await tools.chatSession('Loop cosmic-drift.json.', { agent: 'ben', invocation: randomUUID() });
  assert.match(session.capabilities, /Cosmic Drift/u);
  await tools.project.transact('ada', [{ op: 'replace', path, revision: 1, text: '{}' }]);
  const [play] = await session.resolveStudio([{ type: 'synth.load', path, loop: true }]);
  assert.equal(play.track.name, 'Cosmic Drift');
  assert.equal(play.track.loop, true);
  await assert.rejects(session.resolveStudio([{ type: 'synth.load', path: 'package.json' }]), /project track/u);
});
