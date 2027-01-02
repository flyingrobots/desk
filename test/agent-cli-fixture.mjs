import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openAgents } from '../dist/node-agents.js';

export async function cli(t, output, exitCode = 0) {
  const state = await mkdtemp(join(tmpdir(), 'desk-wire-'));
  const roomWrites = [];
  t.after(async () => {
    await Promise.all(roomWrites);
    await rm(state, { recursive: true, force: true });
  });
  const config = join(state, 'agents.json');
  const log = join(state, 'chat.jsonl');
  for (const [key, value] of Object.entries({
    XDG_STATE_HOME: state, DESK_AGENTS_CONFIG: config, DESK_CHAT_LOG: log, DESK_PURE_TOOLCHAIN: state,
  })) {
    const prior = process.env[key];
    t.after(() => {
      if (prior === undefined) delete process.env[key];
      else process.env[key] = prior;
    });
    process.env[key] = value;
  }
  await writeFile(config, JSON.stringify({ agents: [{
    id: 'local', command: process.execPath, input: 'stdin',
    args: ['-e', 'process.stdin.resume(); process.stdout.write(process.argv[1]); process.exitCode = Number(process.argv[2])', '--', output, String(exitCode)],
  }] }));
  const loaded = await openAgents();
  const agents = {
    ...loaded,
    recordRoom(fact, turn) {
      const committed = loaded.recordRoom(fact, turn);
      roomWrites.push(committed);
      return committed;
    },
  };
  const history = async () => (await readFile(log, 'utf8')).trim().split('\n').map(row => JSON.parse(row));
  return { agents, history };
}
