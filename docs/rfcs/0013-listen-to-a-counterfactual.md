---
title: "RFC 0013 · Listen to a counterfactual"
summary: "Fork a recorded jam after bar 16, change one drum decision and audition both futures from the same beat."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: [0011-ambyte-project-files.md, 0008-witnessed-delegation-and-handoff.md]
---

# RFC 0013 · Listen to a counterfactual

**Proposed for [#142](https://github.com/flyingrobots/desk/issues/142).** Start at bar 15.
A bass note hangs over the end of bar 16. The drummer drops out. Press **Keep the drums**.
The playhead keeps moving. The bass note is still ringing. Now you hear the groove you lost.

Press **Show the change**. The score opens on one changed decision. You can step backward
to its parent, audition the same beat again, or download the evidence and check it offline.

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

## What exists

[Desk’s jam runner](../../rust/src/bin/desk-jam.rs) drains commands, plays one WAV through
`afplay` and renders the next bar while the current one plays. Its first bar renders before
the first drain. A user pressing a key during bar 16 may already be too late to affect bar 17.
The animated meter, process start time and chat timestamp cannot identify a render boundary.

The [pinned Studio mixer](https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/jam.rs)
already supplies a cloneable `JamSession`, eight channels, a bar counter, pending commands
and a live mixer. `render_next_bar` applies pending commands in order, renders four beats
and advances the counter. Muting a channel calls `silence`. Omitting new notes can leave
an old voice ringing. That distinction is audible.

[Project files](0011-ambyte-project-files.md) provide revisioned inputs.
[Records](../topics/records/README.md) describe Echo commits. Neither a score revision
nor a tick receipt alone identifies what entered the mixer. This proposal adds that join.
[#8](https://github.com/flyingrobots/desk/issues/8) covers composition history and
[#65](https://github.com/flyingrobots/desk/issues/65) covers comparing saved takes.
Reuse its transport when available. This experiment produces a pair with a testable relationship.

## The reference performance

Use a synthetic session, 20 bars of 4/4 at 120 BPM, four ticks per beat, a four-bar loop
and stereo output at 44,100 Hz. Explicitly set tempo before rendering bar 1. Include a
recognizable drum hit on channel 0 at every downbeat, a held bass note on channel 1
from the last beat of bar 16 into bar 17, and a delayed accent just before the cut.
Keep headroom. Publish the score, patches and effects with the fixture.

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
   parameter values, ordering and ownership before queueing. Capture resolved notes and
   patches, including any conversion from project files. Preserve the original source refs.
2. Render bars 1–16 once. Seal the parent immediately after the sixteenth render returns
   and **before queueing any command for bar 17**. The wrapper owns the queue exclusively.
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
- bar 17 / slot 0    Mute { channel: 0, muted: true  }
+ bar 17 / slot 0    Mute { channel: 0, muted: false }
```

*Listing 1. The only permitted input difference. Bar numbers here are one-based.*

Require channel 0 to be audible before the cut and reject a competing mute or ownership
change in the suffix. Keep a matched no-op fork as a control. The first changed command
is known in advance. Find the first differing stereo frame by comparing the actual renders.
An attack envelope may delay it. If no frame differs, report **No audible example established**.
A nonzero difference alone does not establish that a person can hear it.

## Bind musical time to history

The following are proposed records. Store large objects once by content and keep immutable
references in Echo. Use a versioned canonical encoding with ordered arrays, explicit units
and exact finite float bits. Reject unknown versions and duplicate fields. Freeze a golden
encoding and digest vector before implementing a second reader.

| Record | Required content |
| --- | --- |
| Performance | Renderer source and executable digests, target, build options, initial session, clock profile, exact score and asset revisions, ordered batches and any randomness inputs |
| Bar | Performance ID, absolute bar, starting frame, frame count, ordered applied command IDs, prior bar ID, output frame digest |
| Cut | Parent worldline, session, commit, tick and state root, last bar ID, prefix digest, next bar, next frame, last applied sequence and retained context reference |
| Intervention | Parent cut ID, original suffix ID, slot, expected old value, replacement, actor and decision reference |
| Take | Parent cut ID, branch identity, suffix and intervention refs, ordered bar IDs, render profile, frame count and audio digest |
| Pair | Ordered A and B take IDs, audition interval, first changed slot and measured first differing frame |

Define IDs over record bodies excluding their own IDs. Commit the parent bar manifest first.
The cut references that completed commit. Child creation records then reference the cut.
Keep the child commit coordinates in an outer receipt so a body never embeds its own commit.
Use one common parent and separate child histories. A and B name distinct children even if
their audio matches. A preexisting A may remain on its original line with a witnessed
continuation from the same cut. Never infer ancestry from equal audio or equal state roots.

For the synthetic fixture the context is an explicit empty room with scripted decisions.
For a recorded room retain the exact delivered context, participant profile revisions,
decision IDs and admitted tool results privately. Distinguish delivery from acknowledgment.
A chat transcript cannot reconstruct hidden model state. If room evidence is absent,
offer score-only reconstruction and withhold any claim about what a Kitten observed.

Desk owns batching and admission. Studio owns audio. Echo owns committed lineage.
Parley-vous indexes the corresponding receipts. A dropped telemetry update cannot change
the performance. Capture effects as data. Replay runs with no agent, shell, network or
project-write capability. A recorded grant confers no fresh authority.

## Verification and recovery

Build the first verifier as a separate offline reader. Give it a trusted fixture parent
and renderer identity independently of the exported pair. A digest supplied by the same
bundle establishes internal consistency only. Reuse the causal debugger’s verification
work where compatible, but require an explicit check of the music-domain transition.

1. Resolve the complete retained dependency closure. Bound decoding and allocation to
   the fixture profile. Reject missing objects, duplicate sequence numbers and unsupported
   renderer identities. Run only a locally trusted renderer. Never execute bundle contents.
2. Verify the parent against the supplied anchor and Echo evidence. Walk both child paths
   to that exact parent. Recompute bar order, command membership, frame offsets and IDs.
3. Derive B independently by applying the allowed edit to A. Compare every normalized
   command and referenced asset with the submitted B. Reject a second edit even if a
   dishonest exporter recomputed every digest and rendered matching audio.
4. Rebuild each session from its initial inputs in a fresh process. No serialized Rust
   memory is required. Compare canonical interleaved stereo PCM bytes under the same
   pinned build and target. Freeze conversion, rounding, clipping and byte order in the
   profile. Require identical prefix bytes, complete matching outputs and a recomputed
   first difference. Report the earliest failed check.
5. Emit separate results for ancestry, single edit, render reproduction and listening
   availability. Display **Verified fork** only when all evidence checks pass against
   the independent anchor. A matching audio file alone earns **Playback only**.

Pin the transitive inputs and both outputs until the pair is explicitly released.
On restart resolve IDs even if project heads advanced. Missing inputs yield **Incomplete
history** with the missing reference. An unavailable build yields **Renderer unavailable**.
An invalid parent, extra edit or divergent render yields **Mismatch**. Never substitute
today’s project files or silently call a model. Keep valid audio available with its evidence
status. Corrupt audio itself must not play. Release pins only after checking shared references.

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
Offer blind labels through the comparison flow in #65.

**Show the change** freezes the cursor and reveals the common parent, mute delta and
first differing frame. **Try a bad take** loads a separately labeled fixture with a second
bass edit and internally consistent audio. Show exactly why the single-edit check fails.
This joins the debugger and the jam in one experience.

A static pair can launch as a clearly labeled audition. To claim an interactive fork,
let the visitor change the command and actually render B locally. To claim local
verification, run the checks locally. A browser playing precomputed WAVs must identify
where verification happened. Browser resampling, speaker output and device latency fall
outside the PCM claim. Defer cross-target byte equality until measured.

Export only an allowlisted synthetic score, assets, manifest, public evidence and audio.
Exclude private room context, prompts, paths and credentials. A private session needs
separate export consent and a new disclosure review. Publish no room bundle by default.

## A second experiment with Kittens

After B, offer **Let the band respond**. Fork C from the completed bar 17 of B.
Give a bassist the observed drum change and three bars to answer. Pin the delivered
context and profile, obtain fresh authority and record the accepted response as new
input for bars 18–20. An interrupted or refused response leaves B intact. Never let the
agent see A’s future by accidentally reading the current room head.

Replay C from recorded decisions. Requesting another answer creates another child.
Changing the bassist’s identity is a separate intervention. Neither one generated answer
nor matching seeds establish what a model would inevitably have done.

## Delivery and acceptance

Each row is a proposed independently reviewable task. Dependencies refer to rows.
Create implementation issues after the design decision. Every required behavior above
needs a named test or a documented human observation before its gate closes.

| Gate | Depends on | Deliverable and decisive check |
| --- | --- | --- |
| G0 | None | Headless Rust fixture using the pinned mixer. Clone after 16, change one mute, save two WAVs and a frame report. No Desk UI or audio device. |
| G1 | G0 | Typed batch recorder and canonical vectors. Prove an input arriving after a drain lands in the next eligible batch, even while the prior WAV plays. |
| G2 | G1 | Echo parent and child records, pinning and restart. Kill between child writes. No partial pair becomes visible and A survives. |
| G3 | G2 | Independent offline reader. Accept the clean pair after restart and reject the recomputed two-edit forgery. |
| G4 | G0 | Keyboard-accessible browser audition with explicit playback-only status. Record a listening trial and a no-network replay after fixture load. |
| G5 | G3, G4 | Connect inspection, export and local intervention. Show measured evidence status and the failed check on the bad take. |

### Required controls

- **Continuity.** Compare an uninterrupted render, a no-op clone and a cold replay byte
  for byte. A deliberately reset mixer must lose the sustained voice or tail and fail.
- **Boundary.** Move the mute one bar early and one bar late. Reject both. Include a
  pending-command leak and a wrong loop phase. Check that A and B can render in either order.
- **Silence.** Remove the drum notes. Report an ineffective example even with a valid edit.
- **Lineage.** Substitute an equal-state parent from another worldline, reorder commands,
  change a patch, truncate a bar or falsify the difference index. Reject each independently.
- **Recovery.** Advance both heads, restart offline and compare outputs. Remove one retained
  object, change the renderer and damage one WAV in separate runs. Assert distinct statuses.
- **Isolation.** Count model, tool, network and project-write calls during replay. Expect zero.
  Verify that the public bundle contains no private sentinel inserted into room context.
- **Listening.** Switch during the shared prefix and after the cut. Check monotonic position,
  unity combined gain and no switch click on identical audio. Ask a listener who has not
  seen the score to locate the dropout and describe the change before revealing the diff.
  Record misses as well as hits. This is a usability check, not a statistical listening study.

## Alternatives and stopping rules

Two saved WAVs are enough to hear a difference. They cannot establish its cause.
Rebuilding solely from current notes loses voices and effects. Serializing mixer internals
would couple recovery to private Rust layout. Replaying 40 seconds from origin is a
reasonable first trade. Measure render time, memory and bundle size before adding checkpoints.

Stop at G0 if the pinned mixer cannot reproduce its own uninterrupted output. Preserve
the first divergent frame and investigate before introducing Echo. If historical attachment
recovery or parent verification fails, ship only the labeled audition until repaired.
Do not make adoption depend on live agent access or a successful browser DSP port.

### Colophon

James Ross proposed the listening experiment. Codex drafted this RFC from the discussion,
the Studio and Desk sources and Antigravity’s audience proposal. The gates describe future
work. No listening trial or runtime result is claimed.
