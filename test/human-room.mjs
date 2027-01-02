import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openAgents } from '../dist/node-agents.js';

export async function openHumanRoom(t, ids = ['codex', 'local']) {
  const root = await mkdtemp(join(tmpdir(), 'desk-human-'));
  const env = { XDG_STATE_HOME: root, DESK_PROJECT: 'desk', DESK_PURE_TOOLCHAIN: join(root, 'missing'),
    DESK_CHAT_LOG: join(root, 'chat.jsonl'), DESK_AGENTS_CONFIG: join(root, 'agents.json') };
  const old = { ...process.env };
  t.after(async () => {
    for (const key of Object.keys(env)) {
      if (old[key] === undefined) delete process.env[key];
      else process.env[key] = old[key];
    }
    await rm(root, { recursive: true, force: true });
  });
  Object.assign(process.env, env);
  await writeFile(env.DESK_AGENTS_CONFIG, JSON.stringify({ agents: ids.map(
    id => ({ id, command: process.execPath, args: ['-e', 'process.exit(1)'] })) }));
  const ticks = [];
  const agents = await openAgents(undefined, tick => ticks.push(tick.commitId));
  return { agents, env, ticks };
}
