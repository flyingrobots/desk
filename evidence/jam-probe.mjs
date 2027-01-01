// Characterization at flyingrobots/desk 5f9ab796f9dee1589e70b4343fc82d1abded9dd1.
// From that checkout, Node 24: node /path/to/jam-probe.mjs
// Runs only a temporary copy of the JS wrapper in an empty tree, with no player.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as wait } from 'node:timers/promises';
const temp = mkdtempSync(join(tmpdir(),'desk-no-player-'));
try {
  const script = 'scripts/desk-jam-mcp.mjs';
  mkdirSync(join(temp,'scripts'));
  copyFileSync(script, join(temp,script));
  const child = spawn(process.execPath,[script],{cwd:temp,stdio:['pipe','pipe','inherit']});
  const lines = createInterface({input:child.stdout})[Symbol.asyncIterator]();
  async function request(id,name) {
    child.stdin.write(JSON.stringify({jsonrpc:'2.0',id,method:'tools/call',params:{name,arguments:{}}})+'\n');
    const {value} = await lines.next();
    const response = JSON.parse(value);
    assert.equal(response.id,id);
    return JSON.parse(response.result.content[0].text);
  }
  try {
    const start = await request(1,'jam_start');
    await wait(150);
    const status = await request(2,'jam_status');
    console.log(JSON.stringify({start, laterRunning:status.running}));
    assert.deepEqual(start,{ok:true,running:true});
    assert.equal(status.running,false);
  } finally {
    child.stdin.end();
  }
} finally {
  rmSync(temp,{recursive:true,force:true});
}
