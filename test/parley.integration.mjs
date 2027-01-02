import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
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
const PARLEY_VOUS_FORMATS = {
  'parley-vous-sha256': /^[0-9a-f]{64}$/u,
  'parley-vous-code': /^[a-z0-9_]+(?:\.[a-z0-9_]+)+$/u,
  'parley-vous-startup-code': /^startup\.[a-z0-9_]+(?:\.[a-z0-9_]+)*$/u,
  'parley-vous-semver': /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/u,
  'parley-vous-absolute-path': /^\/[^\0]+$/u,
  'parley-vous-relative-path': /^(?!\/)(?!.*\0)(?!.*(?:^|\/)\.\.(?:\/|$)).+$/u,
};
for (const [format, validator] of Object.entries(PARLEY_VOUS_FORMATS)) ajv.addFormat(format, validator);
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

test('discovery publishes the result schema, supported flags, and diagnostic JSON Lines on invalid args', (t) => {
  for (const args of [['status', '--help'], ['--schema']]) {
    const discovery = invoke(t, args);
    assert.equal(discovery.status, 0, discovery.stderr);
    assert.deepEqual(records(discovery.stderr), []);
    assert.ok(records(discovery.stdout).some((record) => record.event === 'schema'
      && Object.values(record).some((value) => value?.$id === resultSchema.$id)));
    assert.match(discovery.stdout, /--engine/u, `${args.join(' ')} must mention --engine`);
  }
  const fullSchema = invoke(t, ['--schema']);
  assert.match(fullSchema.stdout, /--history-days/u, '--schema must mention --history-days');

  const openHelp = invoke(t, ['open', '--help']);
  assert.equal(openHelp.status, 0, openHelp.stderr);
  assert.ok(records(openHelp.stdout).some((record) => record.event === 'schema'
    && Object.values(record).some((value) => value?.$id === tickSchema.$id)));
  assert.match(openHelp.stdout, /--history-days/u, 'open --help must mention --history-days');

  const failure = invoke(t, ['status', 'unexpected']);
  assert.equal(failure.status, 3);
  assert.deepEqual(records(failure.stdout), []);
  assert.equal(records(failure.stderr)[0].code, 'startup.arguments_invalid');
});

test('--version prints the Desk version cleanly across CLI and deskMain including --human', async (t) => {
  for (const args of [['--version'], ['--version', '--human']]) {
    const child = invoke(t, args);
    assert.equal(child.status, 0, `${args.join(' ')} stderr: ${child.stderr}`);
    assert.equal(child.stdout, '0.1.0\n');
    assert.equal(child.stderr, '');
  }

  const { deskMain } = await import('../scripts/desk-cli.mjs');
  const cwd = scratch(t);
  const historyDir = join(cwd, 'history');
  mkdirSync(historyDir, { recursive: true });
  let captured = '';
  const origWrite = process.stdout.write.bind(process.stdout);
  process.stdout.write = (chunk, ...rest) => {
    captured += String(chunk);
    return true;
  };
  let status;
  try {
    status = await deskMain(['--version'], historyDir, async () => {});
  } finally {
    process.stdout.write = origWrite;
  }
  assert.equal(status, 0);
  assert.equal(captured, '0.1.0\n');
});

test('CLI applies parsed --engine and --history-days options and rejects invalid option values', async (t) => {
  // status --engine rust-wasm overrides default echo-wasm even when DESK_ECHO_PILOT is unset/1.
  const rustOverride = invoke(t, ['status', '--engine', 'rust-wasm'], '1');
  assert.equal(rustOverride.status, 0, rustOverride.stderr);
  const [, rustResult] = records(rustOverride.stdout);
  assert.equal(rustResult.engine, 'rust-wasm');

  if (existsSync(echoBuild)) {
    const echoOverride = invoke(t, ['status', '--engine', 'echo-wasm'], '0');
    assert.equal(echoOverride.status, 0, echoOverride.stderr);
    const [, echoResult] = records(echoOverride.stdout);
    assert.equal(echoResult.engine, 'echo-wasm');
  }

  // Verify the selected engine is forwarded to the engine opener, not just echoed in the result record.
  {
    const { deskMain } = await import('../scripts/desk-cli.mjs');
    const cwd = scratch(t);
    const historyDir = join(cwd, 'engine-spy-history');
    mkdirSync(historyDir, { recursive: true });
    const prevPilot = process.env.DESK_ECHO_PILOT;
    const prevCwd = process.cwd();
    const origWrite = process.stdout.write.bind(process.stdout);
    process.stdout.write = () => true;
    process.chdir(cwd);
    try {
      const opened = [];
      const spyOpen = (emitTick, engineKind) => {
        opened.push(engineKind);
        return openDraftEngine(emitTick, engineKind);
      };

      process.env.DESK_ECHO_PILOT = '1';
      assert.equal(await deskMain(['status', '--engine', 'rust-wasm'], historyDir, async () => {}, spyOpen), 0);

      if (existsSync(echoBuild)) {
        process.env.DESK_ECHO_PILOT = '0';
        assert.equal(await deskMain(['status', '--engine', 'echo-wasm'], historyDir, async () => {}, spyOpen), 0);
        assert.deepEqual(opened, ['rust-wasm', 'echo-wasm']);
      } else {
        assert.deepEqual(opened, ['rust-wasm']);
      }
    } finally {
      process.stdout.write = origWrite;
      process.chdir(prevCwd);
      if (prevPilot === undefined) delete process.env.DESK_ECHO_PILOT;
      else process.env.DESK_ECHO_PILOT = prevPilot;
    }
  }

  // Invalid --engine emits structured diagnostic JSON Lines and exit 3.
  const badEngine = invoke(t, ['status', '--engine', 'bogus'], '0');
  assert.equal(badEngine.status, 3);
  assert.deepEqual(records(badEngine.stdout), []);
  assert.equal(records(badEngine.stderr)[0].code, 'startup.arguments_invalid');

  // Invalid --history-days emits structured diagnostic JSON Lines and exit 3.
  const badDays = invoke(t, ['open', '--history-days', '0'], '0');
  assert.equal(badDays.status, 3);
  assert.deepEqual(records(badDays.stdout), []);
  assert.equal(records(badDays.stderr)[0].code, 'startup.arguments_invalid');

  // open --history-days 3 applies retention of 3 days (pruning a 5-day-old segment).
  const { deskMain } = await import('../scripts/desk-cli.mjs');
  const cwd = scratch(t);
  const historyDir = join(cwd, 'history');
  mkdirSync(historyDir, { recursive: true, mode: 0o700 });
  const staleAt = new Date(Date.now() - 5 * 86_400_000);
  const staleDate = staleAt.toISOString().slice(0, 10);
  const staleSegment = join(historyDir, `${staleDate}.jsonl`);
  writeFileSync(staleSegment, '{}\n', 'utf8');
  // parley-vous spares segments modified within the last 24 hours by filesystem mtime.
  utimesSync(staleSegment, staleAt, staleAt);

  const prevInTTY = process.stdin.isTTY;
  const prevOutTTY = process.stdout.isTTY;
  const prevCwd = process.cwd();
  process.stdin.isTTY = true;
  process.stdout.isTTY = true;
  process.chdir(cwd);
  try {
    const status = await deskMain(['open', '--history-days', '3'], historyDir, async () => {});
    assert.equal(status, 0);
  } finally {
    process.chdir(prevCwd);
    process.stdin.isTTY = prevInTTY;
    process.stdout.isTTY = prevOutTTY;
  }
  assert.equal(existsSync(staleSegment), false, 'expected --history-days 3 to prune 5-day-old segment');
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
    expect {
      -exact "Press Enter" {}
      timeout { exit 87 }
      eof { exit 86 }
    }
    send -- "\r"
    expect {
      -exact "Chat" {}
      timeout { exit 85 }
      eof { exit 84 }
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
      -exact "Quit" {}
      timeout { exit 98 }
      eof { exit 99 }
    }
    send -- "y"
    expect {
      eof {}
      timeout { exit 100 }
    }
    exit [lindex [wait] 3]
  `], { cwd, env, encoding: 'utf8', timeout: 15_000, maxBuffer: 16 * 1024 * 1024 });
  assert.ifError(child.error);
  assert.equal(child.status, 0, (child.stdout + child.stderr).slice(-1600));
  assert.ok(!child.stdout.includes('desk.echo.tick'), 'protocol records must stay off the screen');

  const receipts = join(cwd, '.parley-vous', 'receipts');
  const names = readdirSync(receipts);
  assert.equal(names.length, 1);
  const receipt = records(readFileSync(join(receipts, names[0]), 'utf8'));
  assert.deepEqual(receipt.filter((record) => record.event === 'warning'), []);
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

test('live Desk keeps parley-vous warnings off the interactive terminal while recording them in the receipt', {
  skip: !existsSync(echoBuild) || !expectAvailable,
}, (t) => {
  const cwd = scratch(t);
  const blockedHistory = join(cwd, 'history-is-a-file');
  writeFileSync(blockedHistory, 'not a directory\n');
  const env = {
    ...process.env,
    DESK_TEST_NODE: process.execPath,
    DESK_TEST_ENTRY: fileURLToPath(new URL('../dist/main.js', import.meta.url)),
    TERM: 'xterm-256color',
    XDG_STATE_HOME: join(cwd, 'state'),
    XDG_CONFIG_HOME: join(cwd, 'config'),
    PARLEY_VOUS_HISTORY: blockedHistory,
  };
  delete env.DESK_AGENTS_CONFIG;
  delete env.DESK_ECHO_PILOT;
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
    expect {
      -exact "Press Enter" {}
      timeout { exit 87 }
      eof { exit 86 }
    }
    send -- "\r"
    expect {
      -exact "Chat" {}
      timeout { exit 85 }
      eof { exit 84 }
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
    send -- "\003"
    expect {
      -exact "Quit" {}
      timeout { exit 98 }
      eof { exit 99 }
    }
    send -- "y"
    expect {
      eof {}
      timeout { exit 100 }
    }
    exit [lindex [wait] 3]
  `], { cwd, env, encoding: 'utf8', timeout: 15_000, maxBuffer: 16 * 1024 * 1024 });
  assert.ifError(child.error);
  const terminalOutput = child.stdout + child.stderr;
  assert.equal(child.status, 0, terminalOutput.slice(-1600));
  assert.ok(!terminalOutput.includes('"event":"warning"'), 'protocol warnings must stay off the interactive terminal');
  assert.ok(!terminalOutput.includes('history.unavailable'), 'history warnings must stay off the interactive terminal');
  assert.ok(!terminalOutput.includes('desk.echo.tick'), 'protocol records must stay off the interactive terminal');

  const receipts = join(cwd, '.parley-vous', 'receipts');
  const names = readdirSync(receipts);
  assert.equal(names.length, 1);
  const receipt = records(readFileSync(join(receipts, names[0]), 'utf8'));
  const warnings = receipt.filter((record) => record.event === 'warning');
  assert.ok(warnings.some((record) => record.code === 'history.unavailable'), 'receipt must retain history.unavailable warning');
  assert.equal(receipt.at(-1).status, 0);
});

test('interactive open suppresses history warnings on stderr across degraded history paths (0500, regular file, 0777)', {
  skip: process.geteuid?.() === 0,
}, (t) => {
  const cases = [
    {
      name: 'read-only 0500 directory',
      expectedCode: 'history.write_failed',
      prepare(cwd) {
        const target = join(cwd, 'readonly-history');
        mkdirSync(target, { mode: 0o700 });
        chmodSync(target, 0o500);
        t.after(() => { try { chmodSync(target, 0o700); } catch {} });
        return target;
      },
    },
    {
      name: 'regular file',
      expectedCode: 'history.unavailable',
      prepare(cwd) {
        const target = join(cwd, 'regular-file-history');
        writeFileSync(target, 'not a directory\n');
        return target;
      },
    },
    {
      name: 'world-writable 0777 directory',
      expectedCode: 'history.unavailable',
      prepare(cwd) {
        const target = join(cwd, 'world-writable-history');
        mkdirSync(target, { mode: 0o700 });
        chmodSync(target, 0o777);
        t.after(() => { try { chmodSync(target, 0o700); } catch {} });
        return target;
      },
    },
  ];

  for (const { name, expectedCode, prepare } of cases) {
    const cwd = scratch(t);
    const historyTarget = prepare(cwd);
    const env = { ...process.env, XDG_STATE_HOME: join(cwd, 'state') };
    delete env.PARLEY_VOUS_HISTORY;
    const script = `
      import { deskMain } from ${JSON.stringify(new URL('../scripts/desk-cli.mjs', import.meta.url).href)};
      Object.defineProperty(process.stdin, 'isTTY', { value: true, configurable: true });
      Object.defineProperty(process.stdout, 'isTTY', { value: true, configurable: true });
      process.exitCode = await deskMain(['open'], ${JSON.stringify(historyTarget)}, async () => {});
    `;
    const child = spawnSync(process.execPath, ['--input-type=module', '-e', script], { cwd, env, encoding: 'utf8' });
    assert.ifError(child.error);
    assert.equal(child.status, 0, `${name} failed: ${child.stderr}`);
    assert.equal(child.stdout, '', `${name} must not leak records on stdout`);
    assert.equal(child.stderr, '', `${name} must keep history warnings off interactive stderr`);
    const receipts = join(cwd, '.parley-vous', 'receipts');
    const names = readdirSync(receipts);
    assert.equal(names.length, 1, `${name} must write one receipt`);
    const receipt = records(readFileSync(join(receipts, names[0]), 'utf8'));
    const warnings = receipt.filter((record) => record.event === 'warning');
    assert.ok(warnings.some((record) => record.code === expectedCode), `${name} receipt must retain ${expectedCode} warning`);
    assert.equal(receipt.at(-1).status, 0);
  }
});

test('uncaught errors during interactive open still report uncaught.exception on stderr with exit code 2', (t) => {
  const cwd = scratch(t);
  const historyDir = join(cwd, 'state', 'parley-vous', 'history');
  const env = { ...process.env, XDG_STATE_HOME: join(cwd, 'state') };
  delete env.PARLEY_VOUS_HISTORY;
  const script = `
    import { deskMain } from ${JSON.stringify(new URL('../scripts/desk-cli.mjs', import.meta.url).href)};
    Object.defineProperty(process.stdin, 'isTTY', { value: true, configurable: true });
    Object.defineProperty(process.stdout, 'isTTY', { value: true, configurable: true });
    process.exitCode = await deskMain(['open'], ${JSON.stringify(historyDir)}, async () => {
      throw new Error('simulated interactive crash');
    });
  `;
  const child = spawnSync(process.execPath, ['--input-type=module', '-e', script], { cwd, env, encoding: 'utf8' });
  assert.ifError(child.error);
  assert.equal(child.status, 2, child.stderr);
  assert.deepEqual(records(child.stdout), []);
  const stderrRecords = records(child.stderr);
  assert.equal(stderrRecords.length, 1);
  assert.equal(stderrRecords[0].event, 'error');
  assert.equal(stderrRecords[0].code, 'uncaught.exception');
});

test('schema validator rejects invalid parley-vous-sha256 digests in Echo tick records', () => {
  const sha = 'a'.repeat(64);
  const baseRecord = {
    event: 'result',
    posture: 'committed',
    commitId: sha,
    stateRootBefore: sha,
    stateRootAfter: sha,
    worldlineTickAfter: '1',
    basisDigestBefore: sha,
    basisDigestAfter: sha,
    basisTickBefore: '0',
    startByte: 0,
    endByte: 0,
    insertedBytes: 1,
    _schema: { id: 'desk.echo.tick', version: '1.0.0' },
    t: 1,
    seq: 1,
    run: '01ARZ3NDEKTSV4RRFFQ69G5FAV',
    producer: { tool: 'desk', v: '0.1.0', hostname: 'test' },
  };
  assert.deepEqual(checkRecord(baseRecord, tickSchema), { ok: true });
  const bad = checkRecord({ ...baseRecord, commitId: 'NOT-A-VALID-SHA256' }, tickSchema);
  assert.equal(bad.ok, false, 'invalid parley-vous-sha256 digest must fail schema validation');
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

test('interactive recording skips an oversized edit and accepts the next valid draft', () => {
  const ticks = [];
  const engine = openDraftEngine(tick => ticks.push(tick));
  let draft;
  const subscription = engine.subscribeToDraft(value => { draft = value; });
  try {
    const before = draft;
    engine.dispatch({ type: 'draft.replace', text: 'x'.repeat(256 * 1024 + 1), basis: draft.basis });
    assert.deepEqual(draft, before);
    assert.equal(ticks.length, 0);
    engine.dispatch({ type: 'draft.replace', text: 'next', basis: draft.basis });
    assert.equal(ticks.length, 1);
    assert.equal(ticks[0].insertedBytes, 4);
  } finally {
    subscription.dispose();
    engine.dispose();
  }
});
