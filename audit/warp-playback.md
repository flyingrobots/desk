# Where Desk decides to play audio

Desk can **start a player without a committed playback intent**. A successful request and a refused request both left the same two kinds of project activity and the same reply text. A separate cold read reproduced the activity without invoking the player. It could not recover whether playback started.

This is the [Desk #70 investigation](https://github.com/flyingrobots/desk/issues/70), 2026-12-31. The decision under review is whether the existing path satisfies the [accepted Studio effects contract, lines 19–27](../docs/rfcs/adr-witnessed-studio-effects.md). It fails the intent, release and observation requirements. Keep the one-note release gate closed pending [#92](https://github.com/flyingrobots/desk/issues/92).

## Scope and source identity

All unqualified source lines below refer to [Desk main at 90bec052](https://github.com/flyingrobots/desk/tree/90bec05248741b97cfe6c19cbd80f028c6473054). At the earlier [prompt builder, lines 114–131](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-chat.ts#L114-L131), capabilities enter as text. The [historical SDK guide, lines 5–18](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/topics/sdk-and-lawpacks/README.md#L5-L18) describes installation. Current assembly still puts capabilities in the prompt. The [current guide, lines 20–30](../docs/topics/sdk-and-lawpacks/README.md#L20-L30) now also describes saved track playback. None of those descriptions supplies an attempt ID.

| Component | Evidence used |
| --- | --- |
| Studio DSP | `Cargo.toml:31` pins `a400deeb57a8e39b369f0f6afc2163c09d8bb2cb`. Native players and installed bundles were excluded from execution. |
| Echo | `experiments/echo-draft/Cargo.toml:15` and `rust/project-warp/Cargo.toml:11–13` pin `845b53191fa487233b6e99f51af0c02551cdb06b`. The project uses the trusted text binding in `src/node-project.ts:45–60`. The copied local `desk_echo_draft_bg.wasm` had SHA-256 `5d5253203479884c6f652a67880b2156af0b1149486371c7dfa4ba3cbf3844d4`. Build provenance of those bytes is unverified. |
| Host | Darwin arm64, Node 26.13.1, TypeScript 5.9.3, isolated source archive, installed JS dependencies, empty toolchain directory. No external model, Ambyte compiler, microphone or sound output. |

## Measured traces

Six fresh stores ran the real agent adapter with a local Node reply fixture, the real Studio parser and Desk update loop, a draft double, a counting playback port and a separate speech double. Each row began with one ambient start at workspace initialization (`src/desk-app.ts:969`). The counters measure calls, including refused calls. The audio ports had no device implementation. Only the project adapter emitted real Echo ticks in this probe. Startup identity sync was explicitly skipped.

| Reply or intervention | Project activities in order | Track calls | Speech calls | Observation after settling |
| --- | --- | ---: | ---: | --- |
| Plain Hello | Joined, Reply | 0 | 1 | No track flag |
| Standalone one-note control | Joined, Reply | 1 | 1 | Track flag true, chat says “Sent to Studio.” |
| Same control, Ctrl+X after persistence but before terminal event delivery | Joined, Reply, Stopped | 0 | 0 | Stale completion ignored |
| Valid play followed by bogus op in one fence | Joined, Reply | 0 | 1 | Chat kept the raw fence and its speech field contained JSON |
| Port returns false for the valid control | Joined, Reply | 1 | 1 | Track flag false, same acknowledgment |
| Missing project path | Joined, Reply | 0 | 1 | Resolution error in agent event |

A fresh `Project` read each store while the counters remained attached to the workspace. The six commit-ID lists matched in order, covering 13 ticks. The additional counts were **0 track, 0 speech and 0 ambient**. The project reader has no player port. This result covers cold project reconstruction alone. Reopening the workspace is a separate operation with its own ambient start. No history here records a stable player attempt that could be recovered or fenced after a crash.

## Trace matrix

Each row names the component responsible for a boundary. “Unchanged” means that the step issues no project commit of its own. **Measured** means the fixture exercised at least the named case. **Source** means a static trace only. Confidence is high for the sampled port calls and persisted activity, moderate for source-only routing. Native output, device consumption and what a person heard remain unknown.

| Owner and branch | Present authority and observation | Tick transition and cold recovery | Follow-up |
| --- | --- | --- | --- |
| Agent host · prompt and delivery, source | `src/node-chat.ts:212–239`, `src/node-pure-tools.ts:207–235`, `src/node-agents.ts:377–401,546–556`. Installed files influence instructions. The host launches generation after a turn marker. | Joined or Started records a digest. Replay checks activity, without reissuing the provider or verifying its capabilities. | [#116](https://github.com/flyingrobots/desk/issues/116) |
| Studio bridge · plain, inline and invalid batch, measured | `src/studio-bridge.ts:94–143,227–263`. Host normalizes units and validates up to 16 final fenced actions. One unrecognized action returns the whole reply as prose. | Unchanged. Valid JSON containing an unsupported operation reached the speech adapter as text. No persisted admission result. | [#74](https://github.com/flyingrobots/desk/issues/74), [#91](https://github.com/flyingrobots/desk/issues/91) |
| Project adapter · path lookup, missing case measured | `src/node-pure-tools.ts:251–274`, `src/node-agents.ts:504–526`. A saved path needs a file, caller and SDK. An eligible read uses the captured revision, then JS parses and validates the bytes. | A file transaction can advance project history (`src/node-project.ts:114–125,159–196`). Missing path added no file tick. Successful attachment readback remains unmeasured. | [#82](https://github.com/flyingrobots/desk/issues/82) |
| Chat host · final response, measured | `src/node-agents.ts:337–341,504–526`. Host strips valid controls, splits display from optional speech and derives a plain fallback, hashes display, appends JSONL, then emits the actions. | Joined → Reply. The activity digest covers display text. The control and player result cannot be recovered from that digest. JSONL append can fail separately. | [#114](https://github.com/flyingrobots/desk/issues/114), [#82](https://github.com/flyingrobots/desk/issues/82) |
| Desk reducer · alternate delivery, source | `src/desk-app.ts:772–781`, `src/node-agents.ts:349–357,497–505`. Explicit actions take precedence over fallback parsing. Result, decline and error suppress controls. | Unchanged. Cold read does not run this alternate parser. | [#81](https://github.com/flyingrobots/desk/issues/81) |
| Floor and cancellation · stale completion measured | `src/desk-app.ts:244–281,404–417`, `src/node-agents.ts:553–556`. Abort disposes the handle. Epoch and signal checks discard late deliveries. | Reply → Stopped in sampled ordering. A stopped turn supplies no serialized player release decision. Stop racing an already queued start remains unmeasured. | [#84](https://github.com/flyingrobots/desk/issues/84) |
| Studio reducer · mixed controls, source | `src/desk-app.ts:781–839`. Stop and ambient start clear pending play. Mix and layout changes run locally. Later play replaces pending play. Suspension suppresses dispatch. | Unchanged. Neither layout nor pending transport is reconstructed by project replay. | [#118](https://github.com/flyingrobots/desk/issues/118), [#84](https://github.com/flyingrobots/desk/issues/84) |
| Transport · acceptance and refusal measured | `src/desk-app.ts:840–889,1309–1342`. JS sets the playing flag before running the command. Missing port, synchronous rejection and later end use host messages. | Unchanged on both branches. No durable release, withdrawal or correlated terminal tick. | [#82](https://github.com/flyingrobots/desk/issues/82), [#86](https://github.com/flyingrobots/desk/issues/86) |
| Player host · source | `src/node-ambient.ts:210–284`. Missing binary refuses. Otherwise stop prior children, spawn detached synth, write track, inspect child identity, stdout, errors and exit. | Unchanged. Return true precedes completion. Process identity is local to the run. | [#83](https://github.com/flyingrobots/desk/issues/83), [#84](https://github.com/flyingrobots/desk/issues/84) |
| Synth · one-shot and loop, source | `rust/src/bin/desk-synth.rs:71–93,115–136`. Failed input parsing may select the demo. Loop telemetry precedes audio start. One-shot emits rendered telemetry after spawning afplay, then waits. | Unchanged. Neither telemetry point proves device consumption. | [#75](https://github.com/flyingrobots/desk/issues/75), [#83](https://github.com/flyingrobots/desk/issues/83) |
| Studio UI and ambient · source | `src/desk-app.ts:518–553,1028–1049,1588–1608,1712–1714`, `src/node-ambient.ts:295–332`, `rust/src/bin/desk-ambient.rs:151–195`. Settings, Space, resume and mixer changes reach the host. Live telemetry can seed a mixer adjustment. | Unchanged. Effective values and device observations can affect later commands without a tick. | [#121](https://github.com/flyingrobots/desk/issues/121), [#118](https://github.com/flyingrobots/desk/issues/118) |
| Drawer · source | `src/ui/synth-studio-drawer.ts:141–145,168–170,201–205`. Elapsed time drives beats and fallback samples can replace missing telemetry. | Unchanged. Repainting can imply progress without player evidence. | [#85](https://github.com/flyingrobots/desk/issues/85) |
| Speech · invocation measured, native source only | `src/desk-app.ts:754–773`, `src/node-speech.ts:55–98`. A separate command requests native or Kokoro playback. Captions and levels come from host callbacks. | Unchanged. A speech cue does not establish a track start. | [#123](https://github.com/flyingrobots/desk/issues/123) |
| Jam · source | `scripts/desk-jam-mcp.mjs:61–63,175–220`, `rust/src/bin/desk-jam.rs:53–56,102–146`. The automation path sends transport and channel text over stdin. | Unchanged. A write supplies no durable player acknowledgment. | [#76](https://github.com/flyingrobots/desk/issues/76), [#117](https://github.com/flyingrobots/desk/issues/117) |
| Project · cold read measured | `src/node-project.ts:130–144,170–197`. Replay checks predecessor, admission, commit and stored tick equality. New events publish after staging. | Recomputed existing ticks, no new device calls. Interrupted publication and damaged segments remain unknown. | [#107](https://github.com/flyingrobots/desk/issues/107), [#86](https://github.com/flyingrobots/desk/issues/86) |

## Local prototype delta

Source comparison only against `e956650c9fa5eba9198919775fc0f679c682b7fb`. The prototype queues speech from partial sentences (`src/desk-app.ts:193,1380`, `src/agent-reply.ts:39–63`) before the completed Reply marker. Extend [#123](https://github.com/flyingrobots/desk/issues/123) to cover sentence ordering, cancellation and the final suffix. Local key and agent notes also bypass the ordinary transport (`src/desk-app.ts:1363,1788–1803`, `src/node-typing.ts:12–21`). Proposed follow-up **feature** · authorize live synth notes against an active transport attempt and reject stale notes after stop. Dictation mutes the ambient mix before opening the listener (`src/desk-app.ts:1110–1114`). Proposed follow-up **feature** · bind mute and restore to a capture attempt, including cancellation. The uncommitted interjection experiment is excluded.

## Reproduce the sample

Use a local Desk checkout with installed dependencies and the matching Echo binding. From its root, create a fresh scratch tree. This script reads the probe below from the report. It uses the same archive layout as the original run. The fixture substitutes only synthetic replies, draft editing and audio ports. It waits for the persisted completion before exercising the cancellation race.

```sh
set -eu
work=$(mktemp -d)
git archive 90bec05248741b97cfe6c19cbd80f028c6473054 src package.json tsconfig.json skills scripts | tar xf - -C "$work"
ln -s "$PWD/node_modules" "$work/node_modules"
mkdir "$work/target"
cp -R target/desk-echo "$work/target/"
awk '/^```js$/ {copy=1;next} /^```$/ {copy=0} copy' audit/warp-playback.md > "$work/probe.mjs"
cd "$work"
shasum -a 256 target/desk-echo/desk_echo_draft_bg.wasm
node_modules/.bin/tsc -p tsconfig.json
HOME="$work" node probe.mjs first
```

The following temporary fixture prints one JSON record per case. Compare the activity labels and counters above. Check the saved chat text, spoken field and actual speech inputs separately. Both solo and refused should say “Sent to Studio.” The invalid batch should expose the bogus operation in speech. An absent `running` field means the initial value was undefined. Each `match` must be true and `before` and `after` must agree.

```js
import { initDefaultContext } from '@flyingrobots/bijou-node';
import { testRuntime } from '@flyingrobots/bijou-tui';
import { createDeskApp } from './dist/desk-app.js';
import { openAgents } from './dist/node-agents.js';
import { Project } from './dist/node-project.js';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
const play={op:'synth.play',track:{patches:[{waveform:'sine'}],notes:[{midi:60}]}};
const fence = value => '\x60\x60\x60desk-studio\n'+JSON.stringify(value)+'\n\x60\x60\x60';
for(const [name,reply] of Object.entries({plain:'Hello.',solo:fence(play),cancel:fence(play),invalid:fence([play,{op:'bogus'}]),refused:fence(play),missing:fence({op:'synth.play',path:'missing.json'})})) {
  const root=resolve(process.argv[2],name);
  await mkdir(root,{recursive:true});
  Object.assign(process.env,{XDG_STATE_HOME:root,DESK_CHAT_LOG:root+'/chat',DESK_AGENTS_CONFIG:root+'/agents.json',DESK_PURE_TOOLCHAIN:root,DESK_PROJECT:'desk'});
  await writeFile(root+'/agents.json',JSON.stringify({agents:[{id:'local',command:process.execPath,args:['-e','process.stdin.resume(); process.stdout.write(process.argv[1])',reply]}]}));
  const ticks=[];
  const a=await openAgents(undefined,t=>ticks.push(t),{signal:AbortSignal.abort()});
  const done=Promise.withResolvers();
  const ctx=initDefaultContext();
  let onDraft;
  const draft={subscribeToDraft(h){onDraft=h;return{dispose(){}}},dispatch(c){
    if(c.type==='prompt.submit')return {type:'prompt.submitted',text:c.text};
    onDraft({type:'draft.changed',text:c.text,revision:1n});
  }};
  const counts={ambient:0,track:0,speech:0};
  const player={available:true,start(){counts.ambient++},stop(){},setParams(){},playTrack(){counts.track++;return name!=='refused'}};
  const speechInputs=[];
  const speech={engines:['fake'],canInstallKokoro:false,async speak(_,text){counts.speech++;speechInputs.push(text)}};
  const agents={...a,start(p,q,emit,id,required){
    return a.start(p,q,e=>{if(e.type==='agent.ended')done.resolve({e,emit});else emit(e)},id,required);
  }};
  const rt=await testRuntime(createDeskApp(ctx,draft,undefined,agents,[],speech,0,undefined,undefined,player),{ctx,pulseFps:false});
  await rt.resize(100,24);
  for(const k of 'i@local x\r')await rt.press(k);
  await rt.pulse(4.5);
  const {e,emit}=await done.promise;
  if(e.error)throw Error(e.error);
  if(name==='cancel')await rt.press('\x18');
  emit(e);
  await rt.settle();
  const running=rt.model.studio.customTrackPlaying;
  const before={...counts};
  const snapshot=await a.project.read();
  const replay=await new Project(root+'/desk/pure-tools/projects/desk',root).read();
  const ids=s=>s.ticks.map(t=>t.commitId);
  const saved=JSON.parse((await readFile(root+'/chat','utf8')).trim().split('\n').at(-1));
  console.log(JSON.stringify({name,before,running,response:e.response,chat:saved.text,spoken:saved.spoken,speechInputs,studioError:e.studioError,ticks:snapshot.activity.map(x=>x.text.split(' ')[1]),match:JSON.stringify(ids(snapshot))===JSON.stringify(ids(replay)),after:counts}));
  await rt.teardown();
}
```

## Decision for the migration

Prioritize committed intent [#82](https://github.com/flyingrobots/desk/issues/82) and player evidence [#83](https://github.com/flyingrobots/desk/issues/83). Then verify release fencing [#84](https://github.com/flyingrobots/desk/issues/84) and observation commits [#86](https://github.com/flyingrobots/desk/issues/86) with a forced stop race and cold recovery. Keep emergency stop independent of storage. The sample cannot certify recovery after a crash, native audio, installed SDK revisions, or unseen routes.
