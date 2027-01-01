# Who controls Desk after the title screen?

**2026-12-31 · Desk investigation [#71](https://github.com/flyingrobots/desk/issues/71)**

The live floor can start an agent without a durable human turn. Project activity has Echo text receipts, but file projection and conversation history still have independent writers. In the controlled restart below, the replay root matched even when the projected file retained the wrong edit.

## Scope and evidence

This source review covers the shipping open path at `90bec05248741b97cfe6c19cbd80f028c6473054` (M) and the local prototype at `e956650c9fa5eba9198919775fc0f679c682b7fb` (P). File coordinates below use M and the `src/` prefix unless marked otherwise. The [audit brief](outside-echo-audit.md) defines the evidence categories. The [accepted Studio decision](../docs/rfcs/adr-witnessed-studio-effects.md) lines 17–26 separates intent, release and observation. Applying that distinction to other subsystems is an audit criterion, not a claim that their laws already exist.

Both draft and CLI tool lockfiles pin Echo `845b53191fa487233b6e99f51af0c02551cdb06b` (`experiments/echo-draft/Cargo.toml:15`, `rust/bin/Cargo.toml:18–19`, `rust/bin/Cargo.lock:636–638`). Studio is `a400deeb57a8e39b369f0f6afc2163c09d8bb2cb` (`Cargo.toml:31`). The binary used below is identified separately. The installed toolchain, provider executable versions and equivalence of existing Wasm bytes to a clean rebuild remain unknown.

## Authority matrix

Each row identifies the subsystem owner, observed input or write, and the evidence before and after it. **H** means high confidence in the inspected source path. **M** means the consequence depends on runtime conditions. A dash means no matching transition at the inspected call site. D and Pj are distinct draft and project text sessions. A tick for a related action cannot certify a separate effect. Issue numbers refer to [Desk tracking](https://github.com/flyingrobots/desk/issues). Letter codes identify proposals below.

| Owner and source | Input, write and authority | Tick and restart evidence | Confidence and follow-up |
| --- | --- | --- | --- |
| Shell · `desk-application.ts:119–165,205–229`, `desk-app.ts:1028–1054` | Host screen stack, return confirmation, saved Cosmos, suspend and resume. Suspended clock still advances work. | — In-process restoration only. | H · UI |
| Workspace · `desk-app.ts:1061,1129–1138,1588–1660,1681–1703` | Host input and focus route keys to Jim, Studio or draft. Starfield, flybys and avatar poses are disposable rendering. | — Focus can change the next command. Frames can be redrawn. | H · UI |
| Settings · `desk-app.ts:224–230,510–532,1508–1521`, `ui/settings.ts` | Host settings select model, speech and appearance. Setup can start an external installation. | — Reopening reads host configuration. An install outlives the view. | H · #120–122 |
| Composer · `desk-app.ts:1001–1008,1348,1429,1660`, `echo-draft-engine.ts:46–90` | Terminal edits and paste submit replacement with observed basis. Publication can recover via reread. | D n → n+1 for a committed edit. Rotation creates another session. | H · #109–110 |
| Draft exceptions · `open-draft-engine.ts:17–50`, `../experiments/echo-draft/src/lib.rs:106–121,227` | A local over-limit draft has no commit ID. Explicit legacy Rust selection without a tick sink is separate from terminal startup with a sink (`desk-terminal.ts:42,70`). | — Local text and revision alone give no Echo replay basis. | H · #109–110 |
| Submission · `desk-app.ts:601–618,645–675`, `../experiments/echo-draft/src/lib.rs:100–104` | Tool, no-agent and room branches call the prompt queue. Clearing the draft is a separate edit. | — Submission does not advance D. A subsequent blank D cannot prove submission. | H · #108, #113 |
| Room · `desk-app.ts:697–718,224–230`, `node-agents.ts:705–710` | Host creates turn UUID, appends user JSONL and schedules room work. Failed recording returns the previous ID. | — Bidders await the chain, which can resolve after failure. Restart sees only persisted rows. | H · #113 |
| Floor · `group-chat.ts:648–690,722–773,781–810,824–886` | Host epoch, mentions, parallel bids, escalation, decline and abort determine who speaks. A successful reply re-enters the room. | — No durable award or lease here. Late results face a process-local epoch check. | H · #26, #115, #141 |
| Clock and RNG · `desk-terminal.ts:84`, `desk-app.ts:174,360,923–961,1289`, `group-chat.ts:166–174,828–829` | Crypto seed drives floor jitter as well as visuals. Frame deltas and flash expiry release the next turn. | — Replaying text cannot reconstruct the seed or elapsed time. | H · #115, TIME |
| Provider · `node-agents.ts:124–139,222–269,317,329–339,546–556,572` | Host fetches models, spawns CLI or streams HTTP, flushes diagnostics and kills children. UUIDs identify turns and attempts. | Pj activity before normal launch and on some outcomes. No committed per-delta stream or evidence that a stopped process exited. | H · #21, #116, #138 |
| Reply · `node-agents.ts:483,497–522,539–546`, `desk-app.ts:1263–1289` | Host callbacks publish output. Pass and reply activity precede independent log append. Failed recording can invoke the failure handler. | Pj n → n+1 can survive absent JSONL. Failure recording can also fail. | H · #114, #116 |
| Context · `node-chat.ts:83–158,165–194,212–228,266–294`, `node-agents.ts:436–483` | Host reads, validates, searches, selects and serializes JSONL for prompts and bids. Search can invoke another process. | — Disk order and retained text govern reconstruction. | H · #22, #114, #116 |
| Receipts · `desk-terminal.ts:70–85`, `parley-history.ts:22–26,60–101`, `desk-app.ts:437–445,490–492` | Chat drawer and Parley history read separate stores. Host bounds Parley reads and projects records. | — Missing or truncated history need not imply missing commits. | H · #25, #114, HIST |
| Project · `node-project.ts:43–61,130–198` | Node reads numbered tick directories, checks lineage, commits serialized events, compares receipts, stages and renames directories. | Pj n → n+1, rotating every 128 events. Restart rebuilds via disk replay. A receipt alone cannot prove publication. | H · #107, #160, #162 |
| Attachments · `project-files.ts:23–36,64–100`, `node-project.ts:103–119,159–187` | Host scopes operations, runs std-files, constructs references and publishes attachment metadata. Read requests can enter transactions. | Pj records event bytes after evaluation. Separate file state and patch admission need independent verification. | H · #79, #106, #159–161 |
| Tools · `node-project.ts:26–40`, `node-pure-tools.ts:172,399–431,474–560` | Host nonce, compilation, external evaluation, admission and shelf file publication. Disk catalog determines reuse. | Pj records source and activity. A failed hard link can leave recorded activity without a discoverable release. | M · #77, #80, #111–112 |
| Profiles · `node-agents.ts:714–748`, `kittens.ts:46,71–85` | Node reads profiles, hashes identities and submits project batches. A sync warning can leave configured agents available. | Pj attachment on successful transaction. Digest alone supplies no profile attestation. | H · #119 |
| Editor · `node-jim.ts:33–45`, `ui/project-editor.ts:68–99,117–135` | Jim edits a host web filesystem. Save, fork and read use project ports. Revision conflicts preserve a local draft. | — Live edits. Pj on successful project transaction only. | H · #124 |
| P dictation · `node-dictation.ts:20–33,50–101`, `../rust/listen/src/endpoint.rs:1–4`, `desk-app.ts:1073–1114` | Host listener, microphone permission, worker JSON, timeout, cancellation and 50 quiet frames feed transcript insertion. | — Device lifecycle has no replay input. A resulting draft tick can attest text only. | H · MIC |
| P timing · `desk-app.ts:1168–1176,1803–1806`, `group-chat.ts:3–12,790–827` | 500 ms idle submission, zero human delay, one-second bid deadline and pending-agent fallback replace earlier scheduling. | — Still host arbitration. Restart cannot infer the deadline winner. | H · #41, #115, TIME |
| P output · `node-agents.ts:263`, `desk-app.ts:193,1363–1380,1788–1800`, `typing.ts:52,77` | CLI stdout is separated for narration. Partial sentences, key sounds and reply notes can trigger host effects before final acceptance. | — A later reply digest cannot attest earlier dispatch. | H · #123, TIME |

## Context comparison

Compared `git diff 5f9ab796 HEAD -- src/node-chat.ts` from the historical lead to M. The old lines 68–98 kept 15 messages and trimmed capture references together. M lines 83–111 retain the full validated history before bounded suffix selection at 165–194. M lines 114–145 add direct log search. Both append a line then sync it (old 101–110, M 147–158). P has no further diff in this file. This is the module imported by `node-agents.ts:11` and `desk-terminal.ts:10,85`. The host log therefore matters to future decisions even if project replay succeeds.

## Restart probe

Ran this Node 26.13.1 probe on Darwin arm64 against an existing local `target/desk-echo/desk_echo_draft_bg.wasm` with SHA-256 `5d5253203479884c6f652a67880b2156af0b1149486371c7dfa4ba3cbf3844d4`. Run from a Desk root with the Echo pilot built. The recorder here is the fixed two-edit list. A new real pilot simulates a cold restart. An in-memory file double fails before replacing A with B after the second commit. The restart replays known inputs instead of loading a real project directory. No real files, agents or devices receive effects.

```sh
node <<'EOF'
const { PilotDraft } = require(process.cwd() + '/target/desk-echo/index.cjs')
const { createHash } = require('node:crypto')
const digest = text => createHash('sha256').update(text).digest('hex')
function replay() {
  const p = new PilotDraft()
  for (const s of ['A', 'B']) p.replace(p.read().basis, s)
  const { stateRootBefore, stateRootAfter, worldlineTickAfter } = p.tickArtifact(1)
  const text = p.read().text
  p.free()
  return [worldlineTickAfter, stateRootBefore, stateRootAfter, digest(text)]
}
const first = replay()
for (const fail of [false, true]) {
  let file = 'A'
  try {
    if (fail) throw new Error('EIO')
    file = 'B'
  } catch (error) { console.log(error.message) }
  const reopened = replay()
  console.log(reopened, JSON.stringify(first) === JSON.stringify(reopened), digest(file))
}
EOF
```

The initial run and both replays returned tick 2. The before root was `7a896d999b940c95b5f94576b888b14bfde7115ac89e53166b1d3217d1858016`. Both replays matched the initial tuple. Results below abbreviate hashes to 16 hex characters.

| Projection | Replay root after edit | SHA-256 of replayed text | SHA-256 of file |
| --- | --- | --- | --- |
| Success | `47ff2e4d3e21b3a7` | `df7e70e5021544f4` | `df7e70e5021544f4` |
| Injected EIO | `47ff2e4d3e21b3a7` | `df7e70e5021544f4` | `559aead08264d579` |

This witnesses independence of the two checks. It makes no claim about actual std-files recovery, process death, torn writes, power loss or fsync durability.

## Limits and follow-up

The matrix samples source branches. No live network, model, microphone or audio sessions ran. Five areas remain unverified here. Transport and device playback belong to #70. Disk import and export recovery belong to #34–44. Cross-process storage faults belong to #107 and #162. Provider isolation and external capture consumers belong to #116. The graph chat experiment and unmerged local branches require separate integration evidence under #26 and #115. The title screen precedes this boundary. Uncommitted interjection code is excluded.

Proposed tasks below are local recommendations. Each owner should require a committed decision before an effect and a separate observation afterward. Recovery must issue zero duplicate effects.

- **UI · feature · shell owner.** Commit focus, command routing, suspension and session restoration. Replay a return to Cosmos with pending work and compare the resulting input target.
- **TIME · feature · scheduler owner.** Admit clock advances, deadlines, RNG and key feedback intents. Replay a stalled renderer and verify identical awards and zero repeated output.
- **HIST · feature · history owner.** Bind each displayed receipt to a verified worldline and cut. Remove one projection and rebuild it while detecting foreign history.
- **MIC · feature · dictation owner.** Bind capture permission, attempt, cancellation and transcript to the draft basis. Reject late results after cancellation and replay without opening a device.
