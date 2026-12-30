import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import resultSchema from '../schemas/desk.engine.status.v1.json' with { type: 'json' };
import tickSchema from '../schemas/desk.echo.tick.v1.json' with { type: 'json' };
import { openDraftEngine } from '../dist/open-draft-engine.js';
import { SCHEMAS } from 'parley-vous/write';

const entry = fileURLToPath(new URL('../scripts/desk-cli.mjs', import.meta.url));
const schemas = new Map(SCHEMAS.map(({ id, version, schema }) => [`${id}@${version}`, schema]));
schemas.set('desk.engine.status@1.0.0', resultSchema);
schemas.set('desk.echo.tick@1.0.0', tickSchema);

const ajv = new Ajv2020({ strict: false, allErrors: true });
addFormats(ajv);
for (const format of [
  'parley-vous-sha256',
  'parley-vous-code',
  'parley-vous-startup-code',
  'parley-vous-semver',
  'parley-vous-absolute-path',
  'parley-vous-relative-path',
]) ajv.addFormat(format, true);
const validators = new Map();

function checkRecord(record, schema) {
  let validate = validators.get(schema);
  if (!validate) {
    validate = ajv.compile(schema);
    validators.set(schema, validate);
  }
  return validate(record) ? { ok: true } : { ok: false, errors: validate.errors };
}

function records(text) {
  return text.split('\n').filter(Boolean).map((line) => {
    const record = JSON.parse(line);
    const { id, version } = record._schema;
    const schema = schemas.get(`${id}@${version}`);
    assert.ok(schema, `missing schema for ${id}@${version}`);
    assert.deepEqual(checkRecord(record, schema), { ok: true }, line);
    return record;
  });
}

function scratch(t) {
  const cwd = mkdtempSync(join(tmpdir(), 'desk-parley-test-'));
  t.after(() => rmSync(cwd, { recursive: true }));
  return cwd;
}

function invoke(t, args, echoPilot = '0') {
  const cwd = scratch(t);
  const env = { ...process.env, DESK_ECHO_PILOT: echoPilot, XDG_STATE_HOME: join(cwd, 'state') };
  delete env.PARLEY_VOUS_HISTORY;
  const child = spawnSync(process.execPath, [entry, ...args], { cwd, env, encoding: 'utf8' });
  assert.ifError(child.error);
  return child;
}

function verifyStatus(t, engine, echoPilot) {
  const child = invoke(t, ['status'], echoPilot);
  assert.equal(child.status, 0, child.stderr);
  assert.deepEqual(records(child.stderr), []);
  const [bootstrap, result, end] = records(child.stdout);
  assert.equal(bootstrap.event, 'run');
  assert.equal(result.engine, engine);
  assert.equal(end.status, 0);
  assert.ok(bootstrap.paths.history, 'create the shared history even on first launch');
  assert.deepEqual(records(readFileSync(bootstrap.paths.history, 'utf8')), records(readFileSync(bootstrap.paths.receipt, 'utf8')));
  const receipt = records(readFileSync(bootstrap.paths.receipt, 'utf8'));
  assert.deepEqual(receipt.find((record) => record.event === 'result'), result);
  assert.deepEqual(receipt.at(-1), end);
}

test('status emits a schema-valid Rust/Wasm result and receipt', (t) => {
  verifyStatus(t, 'rust-wasm', '0');
});

const echoBuild = new URL('../target/desk-echo/index.cjs', import.meta.url);
test('status checks the Echo/Wasm engine', { skip: !existsSync(echoBuild) }, (t) => {
  verifyStatus(t, 'echo-wasm', '1');
});

test('discovery publishes the result schema and invalid arguments emit diagnostic JSON Lines', (t) => {
  for (const args of [['status', '--help'], ['--schema']]) {
    const discovery = invoke(t, args);
    assert.equal(discovery.status, 0, discovery.stderr);
    assert.deepEqual(records(discovery.stderr), []);
    assert.ok(records(discovery.stdout).some((record) => record.event === 'schema'
      && Object.values(record).some((value) => value?.$id === resultSchema.$id)));
  }
  const openHelp = invoke(t, ['open', '--help']);
  assert.equal(openHelp.status, 0, openHelp.stderr);
  assert.ok(records(openHelp.stdout).some((record) => record.event === 'schema'
    && Object.values(record).some((value) => value?.$id === tickSchema.$id)));

  const failure = invoke(t, ['status', 'unexpected']);
  assert.equal(failure.status, 3);
  assert.deepEqual(records(failure.stdout), []);
  assert.equal(records(failure.stderr)[0].code, 'startup.arguments_invalid');
});

const expectAvailable = spawnSync('expect', ['-v']).status === 0;
test('live Desk writes one Parley-vous artifact per Echo commit even after a publication gap', {
  skip: !existsSync(echoBuild) || !expectAvailable,
}, (t) => {
  const cwd = scratch(t);
  const env = {
    ...process.env, DESK_ECHO_DROP_FIRST: '1',
    DESK_TEST_NODE: process.execPath, DESK_TEST_ENTRY: fileURLToPath(new URL('../dist/main.js', import.meta.url)), TERM: 'xterm-256color',
    XDG_STATE_HOME: join(cwd, 'state'),
    // A configured Kitten would publish a project tick before the draft edits.
    XDG_CONFIG_HOME: join(cwd, 'config'),
  };
  delete env.DESK_AGENTS_CONFIG;
  delete env.DESK_ECHO_PILOT;
  env.PARLEY_VOUS_HISTORY = 'off';
  const child = spawnSync('expect', ['-c', String.raw`
    set timeout 5
    set stty_init "rows 24 columns 80"
    spawn -noecho $env(DESK_TEST_NODE) $env(DESK_TEST_ENTRY)
    expect {
      -exact "\033\[?1049h" {}
      timeout { exit 90 }
      eof { exit 91 }
    }
    expect {
      -exact "\033\[?1000l\033\[?1002l\033\[?1003l\033\[?1006l\033\[?1006h\033\[?1002h" {}
      timeout { exit 89 }
      eof { exit 88 }
    }
    send -- "i"
    expect {
      -exact "▏" {}
      timeout { exit 92 }
      eof { exit 93 }
    }
    send -- "A"
    expect {
      -exact "A" {}
      timeout { exit 94 }
      eof { exit 95 }
    }
    send -- "B"
    expect {
      -exact "B" {}
      timeout { exit 96 }
      eof { exit 97 }
    }
    send -- "\003"
    expect {
      eof {}
      timeout { exit 98 }
    }
    exit [lindex [wait] 3]
  `], { cwd, env, encoding: 'utf8', timeout: 15_000 });
  assert.ifError(child.error);
  assert.equal(child.status, 0, (child.stdout + child.stderr).slice(-1600));
  assert.ok(!child.stdout.includes('desk.echo.tick'), 'protocol records must stay off the screen');

  const receipts = join(cwd, '.parley-vous', 'receipts');
  const names = readdirSync(receipts);
  assert.equal(names.length, 1);
  const receipt = records(readFileSync(join(receipts, names[0]), 'utf8'));
  const dir = join(cwd, 'state', 'parley-vous', 'history');
  const history = readdirSync(dir).sort().flatMap(file => records(readFileSync(join(dir, file), 'utf8')));
  assert.deepEqual(history, receipt);
  const ticks = receipt.filter((record) => record._schema.id === 'desk.echo.tick');
  assert.deepEqual(ticks.map((tick) => tick.worldlineTickAfter), ['1', '2']);
  assert.deepEqual(ticks.map((tick) => tick.insertedBytes), [1, 2]);
  assert.equal(ticks[1].stateRootBefore, ticks[0].stateRootAfter);
  assert.equal(ticks[1].basisDigestBefore, ticks[0].basisDigestAfter);
  assert.equal(ticks[1].basisTickBefore, ticks[0].worldlineTickAfter);
  assert.notEqual(ticks[0].commitId, ticks[1].commitId);
  assert.equal(receipt.at(-1).status, 0);
});

test('new Desk processes append in the same directory without an opt-in', t => {
  const cwd = scratch(t);
  const env = { ...process.env, XDG_STATE_HOME: join(cwd, 'state') };
  delete env.PARLEY_VOUS_HISTORY;
  for (const value of [undefined, 'off']) {
    if (value) env.PARLEY_VOUS_HISTORY = value;
    const child = spawnSync(process.execPath, [entry, 'status'], { cwd, env, encoding: 'utf8' });
    assert.equal(child.status, 0, child.stderr);
  }
  const dir = join(env.XDG_STATE_HOME, 'parley-vous', 'history');
  const entries = readdirSync(dir).flatMap(file => records(readFileSync(join(dir, file), 'utf8')));
  assert.equal(new Set(entries.filter(e => e.event === 'result').map(e => e.run)).size, 2);
});

test('interactive history keeps recording after the first Echo session fills', () => {
  const ticks = [];
  const engine = openDraftEngine(tick => ticks.push(tick));
  let draft;
  const subscription = engine.subscribeToDraft(value => { draft = value; });
  try {
    for (let i = 0; i < 260; i++) engine.dispatch({ type: 'draft.replace', text: String(i), basis: draft.basis });
    assert.equal(ticks.length, 260);
    assert.equal(draft.text, '259');
    assert.equal(draft.commitId, ticks.at(-1).commitId);
  } finally {
    subscription.dispose();
    engine.dispose();
  }
});

test('interactive recording resumes when an oversized draft is cleared', () => {
  const ticks = [];
  const engine = openDraftEngine(tick => ticks.push(tick));
  let draft;
  const subscription = engine.subscribeToDraft(value => { draft = value; });
  try {
    for (const text of ['x'.repeat(256 * 1024 + 1), '', 'next']) {
      engine.dispatch({ type: 'draft.replace', text, basis: draft.basis });
    }
    assert.equal(ticks.length, 1);
    assert.equal(ticks[0].insertedBytes, 4);
  } finally {
    subscription.dispose();
    engine.dispose();
  }
});
