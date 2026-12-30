// Node 24. Imports the pinned Desk wrapper. No real subprocesses, audio or writes.
// Mocks platform, executable existence and the child process in this process only.
import {readFileSync, realpathSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {registerHooks} from 'node:module';
import {EventEmitter} from 'node:events';
import assert from 'node:assert/strict';
const deskArg = process.argv[2];
if (!deskArg) throw Error('Usage: node host.mjs /path/to/desk');
const desk = realpathSync(resolve(deskArg));
const bridge = realpathSync(resolve(desk,'src/studio-bridge.ts'));
const host = realpathSync(resolve(desk,'src/node-ambient.ts'));
for (const [file,expected] of [
  [bridge, '4b4249b46df89b6c5f23179222e73bc336e0c600d926900ec63d6884ef095377'],
  [host, 'db891ea6537d681571d81476fe1ebe07a60adda58eddb675ca3613eb3a94338b'],
]) assert.equal(createHash('sha256').update(readFileSync(file)).digest('hex'), expected, 'Source mismatch: '+file);
let synthPresent = false;
const processes=[];
globalThis.testDeskFakes={
  access:async path=>{if (!synthPresent && path.endsWith('/desk-synth')) throw Error('missing synth')},
  spawn:(path,args,opts)=>{
    const child = Object.assign(new EventEmitter(), {
      stdout: Object.assign(new EventEmitter(),{setEncoding(){}}),
      stdin: {end(){}}, path,args,opts
      // PID intentionally absent, so the wrapper cannot signal a real process.
    });
    processes.push(child);
    return child;
  }
};
const hooks=registerHooks({resolve(specifier,ctx,next) {
  if(ctx.parentURL===pathToFileURL(host).href){
    if(specifier==='./studio-bridge.js') return {shortCircuit:true,url:pathToFileURL(bridge).href};
    const name=specifier==='node:fs/promises'?'access':specifier==='node:child_process'?'spawn':null;
    if (name) return {shortCircuit:true,url:'data:text/javascript,export const '+name+'=globalThis.testDeskFakes.'+name};
  }
  return next(specifier,ctx);
}});
const {openAmbient}=await import(pathToFileURL(host));
const {validateTrackSpec}=await import(pathToFileURL(bridge));
hooks.deregister();
const track=bpm=>validateTrackSpec({bpm,patches:[{}],notes:[{midi:60}]});
const platform=Object.getOwnPropertyDescriptor(process,'platform');
try {
  Object.defineProperty(process,'platform',{value:'darwin'});
  const missing=await openAmbient();
  let ended=0;
  const result=missing.playTrack(track(80),()=>{ended++});
  assert.equal(missing.available,true);
  assert.equal(result,undefined);
  assert.equal(processes.length,0);
  assert.equal(ended,0);
  console.log('Mock synth absent, ambient present -> available=true, no spawn, no callback, undefined result');
  synthPresent=true;
  const port=await openAmbient();
  for (const code of [0,1]){
    let callbackArgs;
    port.playTrack(track(80),(...args)=>{callbackArgs=args});
    const child=processes.at(-1);
    assert.equal(child.opts.stdio[2],'ignore');
    child.emit('exit',code,null);
    assert.deepEqual(callbackArgs,[]);
    console.log('Mock exit',code,'-> onEnded(), stderr ignored');
  }
  port.playTrack(track(80));
  const old=processes.at(-1);
  port.playTrack(track(120));
  assert.equal(port.telemetry(),undefined);
  old.stdout.emit('data','WAVE bpm=80 data='+'80'.repeat(16)+'\n');
  const stale=port.telemetry();
  assert.equal(stale.bpm,80);
  assert.equal(stale.playing,true);
  console.log('Mock A at 80 BPM replaced by B at 120 BPM. Late A telemetry before B data -> playing=true, bpm=80');
} finally {
  Object.defineProperty(process,'platform',platform);
  delete globalThis.testDeskFakes;
}
