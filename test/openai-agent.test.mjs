import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { openAgents, parseAgentProfiles } from '../dist/node-agents.js';

test('parseAgentProfiles accepts openai transport for LM Studio without CLI command', () => {
  const profiles = parseAgentProfiles({
    agents: [
      { id: 'local', transport: 'openai', baseUrl: 'http://127.0.0.1:1234/v1/', models: ['qwen2.5-coder'] },
    ],
  });
  assert.equal(profiles.length, 1);
  assert.equal(profiles[0]?.transport, 'openai');
  assert.equal(profiles[0]?.baseUrl, 'http://127.0.0.1:1234/v1');
  assert.deepEqual(profiles[0]?.models, ['qwen2.5-coder']);
});

test('openAgents discovers models and streams SSE replies from an OpenAI-compatible LM Studio server', async () => {
  const server = createServer((req, res) => {
    if (req.url === '/v1/models' && req.method === 'GET') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ data: [{ id: 'qwen-local-32b' }] }));
      return;
    }
    if (req.url === '/v1/chat/completions' && req.method === 'POST') {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write('data: {"choices":[{"delta":{"content":"Hello "}}]}\n\n');
      res.write('data: {"choices":[{"delta":{"content":"from LM Studio"}}]}\n\n');
      res.write('data: [DONE]\n\n');
      res.end();
      return;
    }
    res.writeHead(404);
    res.end();
  });

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const address = server.address();
  const port = typeof address === 'object' && address !== null ? address.port : 0;

  const dir = await mkdtemp(join(tmpdir(), 'desk-lmstudio-'));
  const prevAgents = process.env['DESK_AGENTS_CONFIG'];
  const previousState = process.env.XDG_STATE_HOME;
  process.env.XDG_STATE_HOME = dir;
  const prevChat = process.env['DESK_CHAT_LOG'];
  try {
    const configPath = join(dir, 'agents.json');
    process.env['DESK_AGENTS_CONFIG'] = configPath;
    process.env['DESK_CHAT_LOG'] = join(dir, 'chat.jsonl');
    await writeFile(configPath, JSON.stringify({
      defaultAgent: 'local',
      agents: [{ id: 'local', transport: 'openai', baseUrl: `http://127.0.0.1:${port}/v1` }],
    }));

    const agents = await openAgents();
    assert.equal(agents.profiles.length, 1);
    assert.deepEqual(agents.profiles[0]?.models, ['qwen-local-32b']);

    const profile = agents.profiles[0];
    assert.ok(profile !== undefined);

    const events = [];
    await new Promise((resolve) => {
      agents.start(profile, 'Ping local', (event) => {
        events.push(event);
        if (event.type === 'agent.ended') resolve(undefined);
      });
    });

    const ended = events.find((e) => e.type === 'agent.ended');
    assert.ok(ended !== undefined && ended.type === 'agent.ended');
    assert.equal(ended.response, 'Hello from LM Studio');
  } finally {
    if (prevAgents === undefined) delete process.env['DESK_AGENTS_CONFIG'];
    else process.env['DESK_AGENTS_CONFIG'] = prevAgents;
    if (previousState === undefined) delete process.env.XDG_STATE_HOME;
    else process.env.XDG_STATE_HOME = previousState;
    if (prevChat === undefined) delete process.env['DESK_CHAT_LOG'];
    else process.env['DESK_CHAT_LOG'] = prevChat;
    await new Promise((resolve) => server.close(resolve));
    await rm(dir, { recursive: true, force: true });
  }
});

for (const ending of ['json-length', 'json-error', '', 'data: {"error":{"message":"interrupted"}}\n\n', 'data: [DONE]\n\n']) {
  test('LM Studio completion requires a successful terminal frame ' + JSON.stringify(ending), async t => {
    const dir = await mkdtemp(join(tmpdir(), 'desk-sse-'));
    const env = { DESK_AGENTS_CONFIG: join(dir, 'agents.json'), DESK_CHAT_LOG: join(dir, 'log'), XDG_STATE_HOME: dir };
    const previous = new Map(Object.keys(env).map(key => [key, process.env[key]]));
    Object.assign(process.env, env);
    const text = 'x'.repeat(25000);
    const server = createServer((_req, res) => {
      if (ending.startsWith("json-")) {
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({
          ...(ending === "json-error" ? { error: { message: "interrupted" } } : {}),
          choices: [{ message: { content: text }, finish_reason: ending === "json-length" ? "length" : "stop" }],
        }));
        return;
      }
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.end('data: ' + JSON.stringify({ choices: [{ delta: { content: text } }] }) + '\n\n' + ending);
    });
    t.after(async () => {
      for (const [key, value] of previous) {
        if (value === undefined) delete process.env[key];
        else process.env[key] = value;
      }
      await new Promise(resolve => server.close(resolve));
      await rm(dir, { recursive: true, force: true });
    });
    await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
    await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({ agents: [
      { id: 'local', transport: 'openai', models: ['local'], baseUrl: 'http://127.0.0.1:' + server.address().port },
    ] }));
    const agents = await openAgents();
    const ended = await new Promise(resolve => agents.start(agents.profiles[0], 'hello', event => {
      if (event.type === 'agent.ended') resolve(event);
    }));
    if (ending.includes('[DONE]')) assert.equal(ended.response?.length, text.length);
    else assert.match(ended.error ?? '', /stream|interrupted/i);
  });
}

test('OpenAI capture stdout failure reports failure to both observer.ended and agent.ended', async t => {
  const dir = await mkdtemp(join(tmpdir(), 'desk-openai-cap-'));
  const env = { DESK_AGENTS_CONFIG: join(dir, 'agents.json'), DESK_CHAT_LOG: join(dir, 'log'), XDG_STATE_HOME: dir };
  const previous = new Map(Object.keys(env).map(key => [key, process.env[key]]));
  Object.assign(process.env, env);
  const server = createServer((_req, res) => {
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    res.end('data: {"choices":[{"delta":{"content":"hello"}}]}\n\ndata: [DONE]\n\n');
  });
  t.after(async () => {
    for (const [key, value] of previous) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    await new Promise(resolve => server.close(resolve));
    await rm(dir, { recursive: true, force: true });
  });
  await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
  await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({ agents: [
    { id: 'local', transport: 'openai', models: ['local'], baseUrl: 'http://127.0.0.1:' + server.address().port },
  ] }));
  let recordedOutcome;
  const agents = await openAgents(() => ({
    stdout() { throw new Error('disk full during capture'); },
    stderr() {},
    ended(outcome) { recordedOutcome = outcome; },
  }));
  const ended = await new Promise(resolve => agents.start(agents.profiles[0], 'hello', event => {
    if (event.type === 'agent.ended') resolve(event);
  }));
  assert.match(ended.error ?? '', /disk full during capture/u);
  assert.equal(recordedOutcome?.code, 1);
  assert.match(recordedOutcome?.failure ?? '', /disk full during capture/u);
});
