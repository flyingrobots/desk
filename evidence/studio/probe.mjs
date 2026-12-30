/**
 * Read-only reproducer, Node 24. Run with the two repository roots as arguments.
 * Imports the unmodified Desk TypeScript bridge. Recomputes the Studio filter
 * recurrence in JavaScript binary64. Does not run the Rust renderer or output audio.
 * Refuses to import files unless they match the inspected revisions byte-for-byte.
 */
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict';
const [desk, studio] = process.argv.slice(2);
if (!desk || !studio) throw Error('Usage: node probe.mjs /path/to/desk /path/to/studio');
const bridge = resolve(desk,'src/studio-bridge.ts');
const dsp = resolve(studio,'src/dsp.rs');
for (const [file,expected] of [
  [bridge, '4b4249b46df89b6c5f23179222e73bc336e0c600d926900ec63d6884ef095377'],
  [dsp, '2f1b67b9743f2ed6142ec49e6aba0a4b4d57707d51235a720048ecd2d9570964'],
]) assert.equal(createHash('sha256').update(readFileSync(file)).digest('hex'), expected, 'Source mismatch: '+file);
const {parseStudioActions,validateTrackSpec,serializeTrackSpec}=await import(pathToFileURL(bridge));
const actions = input => parseStudioActions(['```desk-studio', JSON.stringify(input), '```'].join('\n'));
const gains = [0,1,2,650,1000].map(masterGain => actions({op:'ambient.set',params:{masterGain}})[0].params.masterGain);
console.log('Desk ambient.set masterGain inputs [0, 1, 2, 650, 1000] ->',gains);
assert.deepEqual(gains,[0,1,0.002,0.65,1]);
const malformed=validateTrackSpec({patches:[null],notes:[null]});
console.log('Desk null patch/null note ->',JSON.stringify(malformed.notes[0]));
const many=validateTrackSpec({patches:[{}],notes:Array(140).fill({midi:60})});
console.log('Desk 140 notes ->',many.notes.length);
assert.equal(many.notes.length,64);
const patch = actions({op:'synth.play',track:{patches:[{cutoffHz:12000,resonance:200}],notes:[{midi:69}]}})[0].track;
console.log('Desk serialized patch ->',serializeTrackSpec(patch).split('\n').find(x=>x.startsWith('PATCH')));
const {cutoffHz,resonance}=patch.patches[0];
assert.equal(cutoffHz,12000);
assert.equal(resonance,0.2);
// Transcribed from Studio src/dsp.rs lines 90-99. This is a unit impulse on
// the filter, separate from the tone that Desk would produce from a note.
function impulse(cutoff,res,rate=44100) {
  const hz=Math.max(20,Math.min(cutoff,rate*0.42));
  const f=2*Math.sin(Math.PI*hz/rate);
  const q=Math.max(0.1,1-Math.max(0,Math.min(res,0.9)));
  let low=0,band=0;
  let firstNonfinite=null;
  for (let n=0;n<4096;n++) {
    const high=(n===0?1:0)-low-q*band;
    band+=f*high;
    low+=f*band;
    if (!Number.isFinite(low)) {firstNonfinite=n;break;}
  }
  console.log('JS recurrence',JSON.stringify({rate,cutoff,res,stabilityExpression:f*f+2*f*q,firstNonfinite}));
  return firstNonfinite;
}
assert.equal(impulse(1200,resonance),null);
assert.notEqual(impulse(cutoffHz,resonance),null);
