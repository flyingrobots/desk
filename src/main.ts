import { deskMain } from '../scripts/desk-cli.mjs';
import { runDesk } from './desk-terminal.js';
import { historyDirectory } from './parley-history.js';

process.exitCode = await deskMain(['open'], historyDirectory(), runDesk);
