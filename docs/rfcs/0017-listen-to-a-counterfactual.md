---
title: "RFC 0017 · Listen to a counterfactual"
summary: "Fork a recorded jam after bar 16, change one drum decision and audition both futures from the same beat."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: [0011-ambyte-project-files.md, 0008-witnessed-delegation-and-handoff.md]
---

# RFC 0017 · Listen to a counterfactual

**Proposed for [#142](https://github.com/flyingrobots/desk/issues/142).** Start at bar 15.
A bass note hangs over the end of bar 16. The drummer drops out. Press **Keep the drums**.
The playhead keeps moving. The bass note is still ringing. Now you hear the groove you lost.

Press **Show the change**. The score opens on one changed decision. You can step backward
to its parent, audition the same beat again, or download the evidence and check it offline
with a locally trusted renderer built for the fixture’s pinned target and profile.

> You could listen to a counterfactual.

## Decision requested

Approve a bounded experiment with a fixed score, one Boolean intervention and a browser
audition anyone can try without installing Desk. Require a successful offline reconstruction
before describing the result as a verified fork. Defer live model calls, arbitrary seeking
in a running jam and generalized mixer snapshots.

The experiment asks **what would this exact arrangement sound like if the drummer kept
playing, with every other input held fixed?** A second experiment asks **what might the band
play in response?** Give those questions different buttons, evidence and labels.

| Listener action | What changes | Claim |
| --- | --- | --- |
| Replay A | Nothing | The recorded inputs reproduce the original render under the pinned profile. |
| Keep the drums (B) | One mute value | The output difference follows from that edit under this renderer. |
| Let the band respond (C, later) | New performances after B | One possible continuation. Another run may differ. |

A difference in the mix can include echoes, compression or other effects of the drums.
Holding the bass score fixed does not guarantee that subtracting A from B isolates a drum stem.
In addition, in the pinned `studio-dsp@a400deeb` mixer (`src/jam.rs`, `src/track.rs`), muting
a channel omits its notes from the flat `spec.notes` vector, and `build_voices` derives each
newly triggered voice’s stereo `pan` and `Xorshift64` noise PRNG seed from that compacted
vector index `idx`. Toggling channel 0’s mute therefore shifts stereo pan and noise PRNG
seeds of unrelated channels `1..7` triggered in bars 17–20 even when `delay = reverb = 0` or
drum velocity is zero. G0 mitigates this explicitly before closing.

## What exists

[Desk’s jam runner](../../rust/src/bin/desk-jam.rs) drains commands, plays one WAV through
`afplay` and renders the next bar while the current one plays. Its first bar renders before
the first drain. A user pressing a key during bar 16 may already be too late to affect bar 17.
The animated meter, process start time and chat timestamp cannot identify a render boundary.

The [pinned Studio mixer](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/jam.rs)
already supplies a cloneable `JamSession`, eight channels, a bar counter, pending commands
and a live mixer. `render_next_bar` applies pending commands in order, renders four beats
and advances the counter. Muting a channel calls `silence` and omits that channel’s notes
from `spec.notes` in ascending channel order (`0..8`), which couples compacted-index voice
pan and `Xorshift64` seeds on higher-numbered channels (`src/track.rs`). Omitting new notes
can leave an old voice ringing. That distinction is audible.

[Project files](0011-ambyte-project-files.md) provide revisioned inputs.
[Records](../topics/records/README.md) describe Echo commits. Desk’s causal debugger
verifier ([`experiments/group-chat-graph-model/rust-kernel/src/verifier/`](../../experiments/group-chat-graph-model/rust-kernel/src/verifier/),
merged into `main` via PR #140 at `d93cccd3`) provides reference verification patterns.
Neither a score revision nor a tick receipt alone identifies what entered the mixer. This
proposal adds that join.
[#8](https://github.com/flyingrobots/desk/issues/8) covers composition history and
[#65](https://github.com/flyingrobots/desk/issues/65) covers comparing saved takes.
Reuse its transport when available. This experiment produces a pair with a testable relationship.

## The reference performance

Use a synthetic session, 20 bars of 4/4 at 120 BPM, four ticks per beat, a four-bar loop
and stereo output at 44,100 Hz. Explicitly set tempo before rendering bar 1. Keep headroom.
Publish the score, patches and effects with the fixture.

Before Gate G0 closes, lock one of two channel-isolation options against the `studio-dsp@a400deeb`
compacted-index coupling:

- **Option A (default on pinned `studio-dsp@a400deeb`):** Assign the held bass note (from the
  last beat of bar 16 into bar 17) to channel 0, the delayed accent just before the cut
  (ringing across bar 17 in both A and B) to channel 1, and the recognizable downbeat drum hit
  to channel 7 (strictly above all other active channels, since `jam.rs` appends channels in
  ascending `0..8` order — verified by G0’s dry isolation check). In the `Silence` control,
  remove drum note events rather than zeroing velocity, starting from a bar-16 state with no
  drum voice tail ringing across the bar 16→17 boundary (since `Mute` calls `mixer.silence`).
- **Option B (optional upstream `studio-dsp` fix):** Key `pan` and `Xorshift64` seeds in
  `studio-dsp::track::build_voices` by `(channel, per_channel_note_idx)` instead of compacted
  `idx` and bump Desk’s `Cargo.toml`/`Cargo.lock` pin before G0 closes, allowing arbitrary
  channel indices (such as drums on channel 0, bass on channel 1, delayed accent on channel 2).

Use zero-based bar indices (matching `JamSession::bar_index()`) as the canonical convention
on all wire records (`Bar.absolute bar`, `Cut.next bar`, `Intervention.(bar, slot)` and
`Pair.audition interval`), reserving one-based bar numbers for human-facing prose and UI
labels.

| Musical position | Zero-based next bar | Frame offset from origin |
| --- | ---: | ---: |
| Listen from bar 15 | 14 | 1,234,800 |
| End of 16, before 17 | 16 | 1,411,200 |
| End of 20, exclusive | 20 | 1,764,000 |

A frame contains both channels. Each bar is 88,200 frames. Render the full 40 seconds
from origin. Play the last 12 seconds by default. Use absolute bars for history and modulo
four only for pattern lookup. Reject a tempo change, sample-rate mismatch or unexpected
frame count in this profile. Never stretch one take to fit the other.

## Fork protocol

1. Admit typed commands for a bar into an ordered batch. Validate channel bounds, finite
   parameter values, ordering and ownership before queueing (in the synthetic fixture, a
   single scripted owner holds all channels with no ownership transfer; in recorded rooms,
   commands must match the channel’s claimed owner). Capture resolved notes and
   patches, including any conversion from project files. Preserve the original source refs.
2. Render bars 1–16 once. Seal the parent immediately after the sixteenth render returns
   and **before queueing any command for bar 17**. The isolated G1 wrapper owns the queue
   exclusively (leaving shipped `rust/src/bin/desk-jam.rs` untouched).
   Stage future batches outside the mixer. Record the next bar, frame count and last applied
   sequence. Refuse an ambiguous boundary.
3. Clone that session twice. Keep the sealed parent immutable. Feed A the original suffix.
   For B replace the value in the same command slot. Keep all other inputs and order fixed.
   A previously captured performance stays immutable. Reconstruct its parent from origin
   and check A against the capture before publishing B.
4. Render through bar 20. Compare a fresh origin render of each branch with its clone
   render. Persist both outputs only after checking their parent, input delta and frames.
   A failure leaves the original intact. Retrying the same request reuses its result.
5. Publish the pair atomically. Audition moves a local cursor. It cannot move a project
   head, issue a tool call, grant authority or change a saved take.

```diff
- bar 17 (zero-based 16) / slot 0    Mute { channel: 7, muted: true  }
+ bar 17 (zero-based 16) / slot 0    Mute { channel: 7, muted: false }
```

*Listing 1. The only permitted input difference under Option A (channel 7; channel 0 if
Option B lands first). Wire records encode the bar as zero-based `16`.*

Require the toggled drum channel to be unmuted (`!muted`) before the cut and reject a
competing mute or ownership change in the suffix. Keep a matched no-op fork as a control.
The first changed command is known in advance. Compute the canonical audio representation
pinned in `PerformanceConfig.render profile` — interleaved 16-bit signed little-endian stereo
PCM payload (`i16` LE, 4 bytes per frame, matching `studio-dsp::wav::encode_stereo_wav`
clamp-and-round conversion and excluding RIFF/WAV container headers) — and find `measured
first differing frame` by comparing those exact canonical PCM bytes across A and B. An attack
envelope or quantization step may delay it. If no canonical PCM frame differs, set `measured
first differing frame` to `None` and report **No audible example established** (never
**Verified fork**). A nonzero difference alone does not establish that a person can hear it.

## Bind musical time to history

The following are proposed content-addressed records forming a strictly acyclic DAG created
in order (`PerformanceConfig` → `Batch`/`Bar` 0..15 → `Cut` → `Suffix`/`Intervention` →
`Bar` 16..19 → `Take` → `Pair` → `Outer receipt`). Store large objects once by content and
keep immutable references in Echo. Use a versioned canonical encoding with ordered arrays,
explicit units, zero-based bar indices and exact finite float bits. Reject unknown versions
and duplicate fields. Freeze a golden encoding and digest vector before implementing a second
reader.

| Record | Required content |
| --- | --- |
| PerformanceConfig | Renderer source commit/tree digest, target triple, build options and compiler profile, initial session (including `delay`, `reverb`, `loop_bars`), clock profile, canonical `render profile` (PCM16 LE conversion, rounding, clipping, byte order, header-excluded), exact score and asset revisions, and any randomness inputs (no per-bar batches; no host-specific executable digest) |
| Batch | Ordered admitted `Command` entries for one bar (command kind, channel, finite parameters, actor/owner, sequence number) and preserved original source refs |
| Bar | `PerformanceConfig` ID, zero-based `absolute bar`, starting frame, frame count, `Batch` ID (ordered applied commands), prior `Bar` ID (`None` for bar 0) and canonical PCM16 `output frame digest` |
| Cut | Parent worldline, session, commit, tick and state root, `last bar ID` (zero-based bar 15), canonical PCM16 `prefix digest`, zero-based `next bar` (`16`), `next frame` (`1,411,200`), `last applied sequence` and optional opaque `retained context reference` (one-way commitment hash) |
| Suffix | Ordered suffix `Batch` IDs for zero-based bars 16..19 |
| Intervention | Parent `Cut` ID, `original suffix ID` (Take A’s `Suffix` ID), `(bar, slot)` (zero-based bar `16`, slot `0`), expected old value, replacement, actor and decision reference |
| Take | Parent `Cut` ID, `PerformanceConfig` ID, branch identity, `Suffix` ID, optional `Intervention` ID (`None` for A), `ordered bar IDs` (the four suffix `Bar` IDs for zero-based bars 16..19 chaining from `Cut.last bar ID`), total `frame count` and canonical PCM16 `audio digest` |
| Pair | Ordered A and B `Take` IDs, zero-based `audition interval`, first changed `(bar, slot)` and optional canonical PCM16 `measured first differing frame` (`None` when identical) |
| Outer receipt | Echo commit coordinates for parent and child worldlines (including a witnessed linear continuation when A already existed), plus host-specific build provenance (`executable digest`) outside content-addressed record bodies |

Define IDs over record bodies excluding their own IDs. `PerformanceConfig` is hashed once at
session start with no per-bar batches, so `Bar.output frame digest` is well-defined before
any `Take` exists and parent bars 0..15 seal strictly before bar 16 (one-based bar 17) is
queued. Commit the parent bar manifest (bars 0..15) first. The `Cut` references that
completed commit and `last bar ID`. Child creation records then reference the `Cut`. Keep
child commit coordinates and host build provenance in the `Outer receipt` so a record body
never embeds its own commit or a non-reproducible local binary hash. Use one common parent
and separate child histories. A and B name distinct children even if their audio matches. A
preexisting A may remain on its original line with a witnessed continuation from the same
cut. Never infer ancestry from equal audio or equal state roots.

Partition `Cut`’s references into two distinct closures:

1. **Required audio-replay closure** (`PerformanceConfig`, parent `Batch`/`Bar` 0..15,
   score/assets, and Echo lineage receipts). Every object in this closure must resolve in
   verification Step 1; any missing object yields **Incomplete history**.
2. **Optional opaque private-context commitment** (`Cut.retained context reference`). For the
   synthetic fixture, the context is an explicit empty room with scripted decisions. For a
   recorded room, retain the exact delivered context, participant profile revisions, decision
   IDs and admitted tool results privately behind this one-way hash commitment. Distinguish
   delivery from acknowledgment. A chat transcript cannot reconstruct hidden model state. In a
   public export or redacted room, omit the private context payload while keeping
   `Cut.retained context reference` unchanged in `Cut` so `Cut ID` still matches the
   independent anchor; the verifier accepts the absent private payload, runs score-only
   reconstruction and withholds any claim about what a Kitten observed.

Desk owns batching and admission. Studio owns audio. Echo owns committed lineage. Parley-vous
receipt indexing is downstream and out of scope for Gates G0–G5. A dropped telemetry update
cannot change the performance. Capture effects as data. Replay runs with no agent, shell,
network or project-write capability. A recorded grant confers no fresh authority.

## Verification and recovery

Build the first verifier as a separate offline reader. Supply it with an independent trust
anchor obtained outside the downloaded bundle — for example, bundled in the tagged Desk
verifier release or published in a separate signed repository manifest — that pins **both**
the parent `Cut` (bars 1–16) **and** the original Take A anchor (`Take A` ID or Echo tip
anchor; if an `original Suffix ID` anchor is used instead, it is valid only when paired with
the parent `Cut` anchor and Step 3’s uniform `PerformanceConfig ID` check across `Cut`,
`Bar[0..19]`, `Take A` and `Take B`), together with the pinned renderer identity (`renderer
source commit/tree digest`, `target triple`, `build options` and `compiler profile`). Supplying only a parent `Cut`
anchor without a Take A anchor establishes only that A and B share that parent and differ by
one edit — not that A is the authentic recorded performance — and must not display **Verified
fork** for `Replay A`. A digest supplied solely inside the bundle establishes internal
consistency only. Reuse the causal debugger’s verification work
([`experiments/group-chat-graph-model/rust-kernel/src/verifier/`](../../experiments/group-chat-graph-model/rust-kernel/src/verifier/))
where compatible (checking music-domain type compatibility during G3 rather than assuming it),
and require an explicit check of the music-domain transition.

1. Resolve the complete **required audio-replay closure** (`PerformanceConfig`, parent and
   suffix `Batch`/`Bar` records, score/assets, Echo receipts). Bound decoding and allocation
   to the fixture profile. Reject missing required objects as **Incomplete history**, while
   accepting an omitted private payload behind `Cut.retained context reference` in score-only
   mode. Reject duplicate sequence numbers and unsupported renderer identities. Match the
   pinned `PerformanceConfig` renderer identity (`source digest`, `target triple`, `build
   options` and `compiler profile`) against a locally trusted renderer build, validating the
   **verifier’s own local renderer executable** against the verifier’s local trusted-build
   allowlist. Treat any `Outer receipt` `executable digest` as observational producer build
   provenance only — never as a cross-host Step 1 rejection gate and never hashed into
   `PerformanceConfig ID`. Never execute bundle contents.
2. Verify the parent `Cut` against the independent parent anchor and Echo evidence. Walk both
   child paths to that exact parent. Recompute bar order, command membership, frame offsets
   and record IDs. Compare Take A’s full suffix against the original suffix resolved from the
   independent Take A anchor or Echo evidence via `Intervention.original suffix ID` — never
   solely from the exported bundle — and reject any difference as **Mismatch**.
3. Verify that `Take A`, `Take B`, and every prefix and suffix `Bar` (`0..19`) all reference
   the **single `PerformanceConfig ID` committed under parent `Cut`** (resolved through
   `Cut.last bar ID` and `Bar[0..15]`, locking `initial_session`, `delay`/`reverb`,
   `clock_profile`, `render_profile`, `build_options`, `compiler profile` and randomness
   inputs); reject any parent-to-child or bar-to-take config divergence as **Mismatch**.
   Verify every Fork-protocol intervention admissibility invariant before deriving B:
   `Intervention.(bar, slot)` targets the profile’s permitted post-cut slot (zero-based
   `(16, 0)`), Take A’s command at `(bar, slot)` matches `Intervention.expected old value`,
   the replacement changes **only** the Boolean `muted` field of a `Mute` command on the same
   channel (rejecting command-kind substitution such as replacing `Mute` with `SetNotes`,
   `SetPatch`, `Claim` or `SetBpm`), the toggled channel is unmuted (`!muted`) immediately
   before `Cut`, and no competing `Mute` or `Claim` (ownership change) for that channel
   appears in bars 16..19. Derive B independently by applying that single verified edit to the
   verified Take A suffix. Compare every normalized command and referenced asset with the
   submitted B. Reject any admissibility violation, second edit or config/profile drift as
   **Mismatch** even if a dishonest exporter recomputed every digest and rendered matching
   audio.
4. Rebuild each session from its initial inputs in a fresh process under the pinned local
   renderer build for the same target and profile. No serialized Rust memory is required.
   Compare canonical interleaved 16-bit signed little-endian stereo PCM bytes (excluding
   RIFF/WAV headers) using the conversion, rounding, clipping and byte order frozen in
   `PerformanceConfig.render profile`. Require identical prefix bytes, complete matching bar
   digests, full-take `Take.audio digest` values and delivered WAV PCM16 payloads, and a
   recomputed `measured first differing frame` on those exact PCM16 bytes. If zero PCM16
   frames differ, emit **No audible example established** (with `measured first differing
   frame = None`) rather than **Verified fork**.
5. Always evaluate **listening availability** (WAV container parse, canonical `fmt ` header
   compatibility against `PerformanceConfig` — PCM format `1`, 2 channels, 44,100 Hz, 16-bit
   samples and matching payload byte length per `studio-dsp::wav::encode_stereo_wav` — plus
   PCM payload digest integrity against `Take.audio digest`) independently, even when an
   earlier evidence check fails: `"Report the earliest failed check"` selects the primary
   evidence diagnostic, never an early exit that skips audio-safety checks. If a `Take`
   record carrying `audio digest` is missing under **Incomplete history**, fail closed to
   **Corrupt audio** (refusing playback because payload integrity cannot be verified); missing
   non-`Take` closure objects with intact `Take` records and matching WAVs remain **Playable**.
   Emit separate results for ancestry, single edit, render reproduction and listening
   availability.

Every verification run reports two orthogonal fields — a top-level **evidence verdict** and
**listening availability** (`Playable` or `Corrupt audio`):

| Evidence verdict | Condition |
| --- | --- |
| **Verified fork** | Independent parent `Cut` and Take A anchors supplied, all Steps 1–4 pass, and at least one canonical PCM16 frame differs |
| **Internally consistent (unanchored)** | All internal checks pass, but no independent Take A + parent `Cut` anchor was supplied (includes parent-only anchors) |
| **Playback only** | Precomputed audio files played without running local Steps 1–4 verification (may display a subordinate, non-authoritative origin note such as `Playback only · precomputed by <origin>`, never a verification verdict) |
| **No audible example established** | Valid anchored single-edit fork where zero canonical PCM16 frames differ (`measured first differing frame = None`) |
| **Incomplete history** | Any required object in the audio-replay closure is missing (names the missing reference) |
| **Renderer unavailable** | No locally trusted renderer build matches the fixture’s pinned source digest, target triple, build options and compiler profile |
| **Mismatch** | Invalid anchor or parent, forged Take A suffix, extra edit, `PerformanceConfig` drift, falsified difference index or divergent recomputed PCM |

| Listening availability | Condition |
| --- | --- |
| **Playable** | Both WAV containers parse cleanly with `fmt ` headers matching `PerformanceConfig` and match their committed canonical `Take.audio digest` PCM16 payloads (remains playable alongside any evidence verdict) |
| **Corrupt audio** | Either WAV fails container/`fmt ` validation, has damaged/bit-flipped audio bytes, or cannot be checked because its `Take.audio digest` record is missing (playback is strictly refused) |

Pin the transitive inputs and both outputs until the pair is explicitly released. On restart
resolve IDs even if project heads advanced. Never substitute today’s project files or silently
call a model. Keep **Playable** audio available with its evidence verdict. **Corrupt audio**
must not play. Release pins only after checking shared references.

## The front door

Ship the same synthetic fixture in the browser and in a later terminal demo.
No checkout, account, microphone or API key. Start silent. One user gesture starts bar 15.
The first screen needs a play button, **Drop out / Keep playing**, a bar ruler and
**Show the change**. Keep the branch control available before the cut. Switching early
should produce no difference until bar 17.

Use one transport with both decoded buffers aligned to the same source frame. Switch
with a short complementary linear gain ramp, initially 10 ms (441 source frames).
Both gains sum to one. Keep the same fixed master gain and never normalize each take
separately. The ramp belongs to audition only. Inspection and verification always use
the unmixed source buffers. Restart the excerpt explicitly at the end. Do not splice a
reverb tail into the lead-in.

Support keyboard play/pause, branch selection, replay from bar 15 and inspection.
Expose the selected take, bar and verification state as text. Provide a silent event list
and a visible changed-command marker. Announce user actions rather than every beat.
Offer blind labels through the comparison flow in #65 when available (open issue #65 does not
block G4 or G5 closure).

**Show the change** freezes the cursor and reveals the common parent, mute delta and
first differing frame. **Try a bad take** loads a separately labeled fixture with a second
bass edit and internally consistent audio. Show exactly why the single-edit check fails.
This joins the debugger and the jam in one experience.

A static pair can launch as a clearly labeled browser audition without a browser DSP port.
A browser playing precomputed WAVs without executing G3 locally must display **Playback only**
— optionally accompanied by a subordinate, non-authoritative provenance note (`Playback only ·
precomputed by <origin>`) — and never **Verified fork** or an unauthenticated `Externally
verified` badge. Promoting external verification to a distinct verdict requires a later
specification defining a signed attestation record, pinned verifier public key and offline
verification step. Interactive local
rendering of B and bit-exact local PCM verification run in native Desk/CLI under the fixture’s
pinned native target and profile. Offline visitors verifying a downloaded bundle need a
locally trusted renderer built for that same pinned target and profile plus the independent
parent `Cut` + Take A anchor distributed outside the bundle. Any future browser-Wasm
interactive fork requires its own `wasm32`-targeted fixture, anchor and Wasm verifier profile
rather than mixing `wasm32` renders with a native-anchored fixture until cross-target byte
equality is measured. Browser resampling, speaker output and device latency fall outside the
PCM claim. Defer cross-target byte equality until measured.

Export only an allowlisted synthetic score, assets, manifest, public evidence and audio.
Exclude private room context payloads (keeping `Cut.retained context reference` as an opaque
hash), prompts, paths and credentials. A private session needs separate export consent and a
new disclosure review. Publish no room bundle by default.

## A second experiment with Kittens

After B, offer **Let the band respond**. Fork C from the completed bar 17 of B.
Prompt a bassist to continue from B’s ongoing bar-17 drum groove (with any pre-cut cue pinned
at bar 16) and give three bars to answer, without exposing A’s bar-17 dropout. Pin the
delivered context and profile, obtain fresh authority and record the accepted response as new
input for bars 18–20. An interrupted or refused response leaves B intact. Never let the
agent see A’s future by accidentally reading the current room head.

Replay C from recorded decisions. Requesting another answer creates another child.
Changing the bassist’s identity is a separate intervention. Neither one generated answer
nor matching seeds establish what a model would inevitably have done.

## Delivery and acceptance

Each row is a proposed independently reviewable task. Dependencies refer to rows.
Create implementation issues after the design decision. Every required behavior above
needs a named test or a documented human observation before its gate closes.

| Gate | Depends on | Deliverable and decisive check | Required controls |
| --- | --- | --- | --- |
| G0 | None | Headless Rust fixture using the pinned mixer (implementing Option A channel ordering or Option B upstream DSP fix). Clone after 16, change one mute, save two WAVs and a canonical PCM16 frame report. Prove uninterrupted render matches clone and cold replay byte for byte, and pass the dry/zero-velocity/beat-2 channel-isolation check. No Desk UI or audio device. | Continuity, Silence (fixture check) |
| G1 | G0 | Isolated typed batch recorder wrapper around `JamSession` (leaving `rust/src/bin/desk-jam.rs` untouched) and canonical encoding/digest vectors. Prove an input arriving after a drain lands in the next eligible batch, even while the prior WAV plays. | Boundary |
| G2 | G1 | Echo parent and child records (`PerformanceConfig` through `Outer receipt`), pinning and restart. Kill between child writes. No partial pair becomes visible and A survives. | Lineage, Recovery (persistence/restart) |
| G3 | G2 | Independent offline reader with independent parent `Cut` + Take A anchor. Accept the clean pair after restart, reject recomputed two-edit and twin-suffix forgeries, and check music-domain compatibility with the causal debugger verifier. | Continuity, Boundary, Silence, Lineage, Recovery, Isolation |
| G4 | G0 | Keyboard-accessible browser audition with explicit **Playback only** status (no browser DSP port required). Record a listening trial and a no-network replay after fixture load. | Listening |
| G5 | G3, G4 | Connect browser inspection (**Show the change**), **Try a bad take** failure display, and allowlisted public export with explicit **Playback only** status (and optional non-authoritative precomputed-origin note); connect interactive local intervention and local verification in native Desk/CLI under the pinned target (no mandatory browser DSP port). | Silence, Isolation, Listening |

### Required controls

- **Continuity (G0, G3).** Compare an uninterrupted render, a no-op clone and a cold replay
  byte for byte in canonical PCM16. A deliberately reset mixer must lose the sustained voice
  or tail and fail. Also verify channel isolation with `delay.mix = reverb.mix = 0`: toggling
  the drum channel mute on silent (`velocity = 0.0`) or beat-2 drum notes must produce zero
  sample difference on non-drum channels and zero difference prior to drum onset (ensuring no
  bar-16 drum voice tail remains active past frame `1,411,200`, since `Mute { muted: true }`
  invokes `mixer.silence` on ringing voices).
- **Boundary (G1, G3).** Move the mute one bar early and one bar late. Reject both. Include a
  pending-command leak and a wrong loop phase — injecting a non-zero phase offset (e.g.,
  `bar_counter = 17` or a non-multiple-of-4 cut), since `16 % 4 == 0 == 0 % 4` masks a reset
  counter. Check that A and B can render in either order.
- **Silence (G0, G3, G5).** Remove the drum note events in bars 17–20 from a bar-16 state
  with no active drum voice tail crossing bar 16→17 (either via empty drum notes across the
  4-bar loop or `SetNotes { channel: 7, notes: [] }` at bar 17 on a pattern whose bar-16 drum
  voices finish releasing before frame `1,411,200`, since `Mute { muted: true }` invokes
  `mixer.silence` on ringing voices), keeping `!muted` before the cut so admission accepts the
  edit. Verify that zero canonical PCM16 frames differ and report **No audible example
  established** (never **Verified fork**).
- **Lineage (G2, G3).** Independently reject each of: substituting an equal-state parent from
  another worldline, altering bars 17–20 identically in **both** A and B (e.g., adding a
  post-cut bass edit to both takes while flipping only the allowed drum mute, with recomputed
  digests and WAVs — must return **Mismatch** against the independent Take A anchor),
  reordering commands, changing a patch or `PerformanceConfig` field (`delay`/`reverb`/render
  profile), truncating a bar, and falsifying `measured first differing frame`.
- **Recovery (G2, G3).** Advance both heads, restart offline and compare outputs. In separate
  runs remove one required audio-replay closure object (**Incomplete history** / **Playable**
  or **Corrupt audio** as applicable), change the renderer (**Renderer unavailable** /
  **Playable**), and damage/bit-flip one WAV (**Mismatch** / **Corrupt audio**, playback
  refused), plus an intact bad-edit pair (**Mismatch** / **Playable**) and an unanchored clean
  pair (**Internally consistent (unanchored)** / **Playable**). Assert distinct statuses.
- **Isolation (G3, G5).** Count model, tool, network and project-write calls during replay.
  Expect zero. Inject a private sentinel into room context, export a public bundle keeping
  `Cut.retained context reference` as an opaque hash, verify zero sentinel bytes appear in
  the bundle, and confirm Step 1 succeeds in score-only mode with room claims withheld.
- **Listening (G4, G5).** Switch during the shared prefix and after the cut. Check monotonic
  position, unity combined gain and no switch click on identical audio. Ask a listener who has
  not seen the score to locate the dropout and describe the change before revealing the diff.
  Record misses as well as hits. This is a usability check, not a statistical listening study.

## Alternatives and stopping rules

Two saved WAVs are enough to hear a difference. They cannot establish its cause.
Rebuilding solely from current notes loses voices and effects. Serializing mixer internals
would couple recovery to private Rust layout. Replaying 40 seconds from origin is a
reasonable first trade. Measure render time, memory and bundle size before adding checkpoints.

Stop at G0 if the pinned mixer cannot reproduce its own uninterrupted output or fails the
dry channel-isolation check. Preserve the first divergent frame and investigate before
introducing Echo. If retained dependency closure recovery, pinned outputs or parent/Take-A
verification fails, ship only the labeled audition until repaired.
Do not make adoption depend on live agent access or a successful browser DSP port.

### Colophon

James Ross proposed the listening experiment. Codex drafted this RFC from the discussion,
the Studio and Desk sources and Antigravity’s audience proposal. The gates describe future
work. No listening trial or runtime result is claimed.
