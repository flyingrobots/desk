import { deskMain } from '../scripts/desk-cli.mjs';
import { parseDeskCli } from './cli/parse-desk-cli.js';
import { runDesk } from './desk-terminal.js';
import { historyDirectory } from './parley-history.js';

const parsed = parseDeskCli(['open']);
if (!parsed.ok || parsed.value.kind !== 'command' || parsed.value.invocation.command !== 'open') {
  throw new Error('Desk could not decode the open command.');
}
process.exitCode = await deskMain(['open'], historyDirectory(), runDesk);
