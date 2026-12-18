// Characterization of the 5f9ab79 behavior, NOT intended as a desired contract.
// Read-only. Use Node 24. From flyingrobots/desk at 5f9ab796f9dee1589e70b4343fc82d1abded9dd1:
//   node /path/to/desk-probe.mjs
// This probes the bridge, speech transformation and app fence predicate.
// It never launches Desk, a model, synthesis, or an audio device.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const source = name => resolve('src', name + '.ts');
const component = name => import(pathToFileURL(source(name)));
const { parseStudioActions, validateTrackSpec } = await component('studio-bridge');
const { plainSpeech } = await component('agent-reply');
const app = readFileSync(source('desk-app'), 'utf8');
const gate = /^\x60{3}desk-studio\s*\n[^\x60]*\x60{3}$/u;
assert.ok(app.includes('!msg.result && !msg.declined && ' + gate + '.test(response)'), 'App gate changed. Inspect the new code before interpreting this probe.');
const fence = value => '\x60\x60\x60desk-studio\n' + JSON.stringify(value) + '\n\x60\x60\x60';
const gains = [0,1,2,650,1000].map(masterGain => parseStudioActions(fence({op:'ambient.set',masterGain}))[0].params.masterGain);
assert.deepEqual(gains,[0,1,0.002,0.65,1]);
const invented = validateTrackSpec({patches:[null],notes:[null]}).notes[0];
assert.equal(invented.midi,60);
assert.equal(invented.velocity,0.75);
const count = validateTrackSpec({patches:[{}],notes:Array(140).fill({midi:64})}).notes.length;
assert.equal(count,64);
const mixed = fence([{op:'ambient.stop'},{op:'studio.configure',mode:'tracks'},{op:'synth.play',notes:[]}]);
const surviving = parseStudioActions(mixed);
assert.deepEqual(surviving,[{type:'ambient.stop'},{type:'studio.configure',spec:{}}]);
const prose = 'Enter now.\n' + mixed;
assert.deepEqual(parseStudioActions(prose),surviving);
assert.equal(gate.test(mixed),true);
assert.equal(gate.test(prose),false);
assert.ok(plainSpeech(mixed).includes('"op":"synth.play"'));
console.log(JSON.stringify({gains, invented, retainedOf140:count, surviving, bareGate:gate.test(mixed), proseGate:gate.test(prose), speech:plainSpeech(mixed)},null,2));
