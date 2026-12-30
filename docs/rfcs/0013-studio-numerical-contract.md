---
title: "RFC 0013 · A numerical contract for Studio"
summary: "Give a score exactly one meaning from Ambyte output to the first sample."
type: rfc
status: proposed
edition: "Editor’s Edition"
visibility: private
authors: [Codex]
created: 2026-12-18
related: [adr-studio-numerical-contract.md, 0012-witnessed-studio-effects.md, 0014-agent-capability-discovery.md]
---

# RFC 0013 · A numerical contract for Studio

**Editor’s Edition · Proposed December 18, 2026 · Design only**

Move a gain slider from one thousandth to two thousandths. The gain should double. Put those two integers through Desk’s current JSON bridge and gain falls from 1.0 to 0.002. You turned it up and it got 500 times quieter.

The proposed [decision](adr-studio-numerical-contract.md) gives every accepted score one interpretation. Keep the score, admission checks and sample schedule exact. Isolate native sample processing behind a one-way conversion. Fail a render that breaks its numerical contract. A valid score, a successful render and a listener hearing the result each require different evidence.

## Contents

- [1. Where the guarantees end](#1-where-the-guarantees-end)
- [2. What may cross the boundary](#2-what-may-cross-the-boundary)
- [3. The clock](#3-the-clock)
- [4. The renderer](#4-the-renderer)
- [5. Enforcement and migration](#5-enforcement-and-migration)
- [6. Release tests](#6-release-tests)
- [Appendices](#appendices)

## 1. Where the guarantees end

The [Ambyte core specification][core] omits a built-in float type and allows explicit target semantics. The [checked Bunny Q32.32 profile][bunny] excludes host floats from canonical math. At the inspected revision its implementation supplies a Rust foundation. It adds no source type or provider operation. [Ambyte’s Studio guide][guide] actually instructs a host to turn ambient thousandths into native floating-point controls.

The [Studio lawpack][lawpack] describes bounded lists of integer fields. It declares no semantic effects. Its [example program][score] selects tempo and effect settings and passes through the supplied notes and patches. That establishes neither validity of every patch reference nor a stable transfer function at a particular sample rate. The [Desk host path][host] can also receive JSON without running Ambyte. A change to the language alone leaves that path untouched.

| Observation at the pinned revisions | Consequence |
| --- | --- |
| Running [Desk’s bridge][bridge] on master gain values 0, 1, 2, 650 and 1000 yielded 0, 1, 0.002, 0.65 and 1. The bridge chooses units by magnitude. | An integer 1 is ambiguous. An ambient preset expressed in thousandths can become full gain if forwarded unchanged. |
| The same bridge turned a null patch and null note into a playable default middle C. It kept 64 of 140 notes. | A receipt for the submitted score could describe a different performance. |
| [Desk’s native runner][runner] chooses the demonstration song on an absent track header. [Studio’s Rust API][voices] turns a start tick of 2^32 into zero. Its [frame counter][cap] silently limits length. | Bad input can select another song, change time or cut the end. Desk’s current JSON front end already bounds start ticks and rejects excessive length. Direct native callers need that protection too. |
| [The ambient delay][delay] limits both taps to 44,099 frames. A quarter note at 48 kHz and 64 BPM needs 45,000. | The right tap arrives 901 frames early. Buffer capacity also matters at lower tempos. |

_Table 1. The first two rows come from a Node 24 run of the pinned bridge. The last two are findings from the source. None identifies the cause of a particular listening session._

## 2. What may cross the boundary

Introduce a versioned Studio profile with a digest. The profile fixes the schema, units, arithmetic, limits, waveform table, defaults, clock and renderer compatibility. A new wire interpretation needs a new identity. Field names below describe the proposal.

1. **Ambyte and Studio** publish one machine-readable contract. Check provable constants at compile time. Require the provider to validate dynamic output immediately after evaluation and before Echo admits a render request. An ordinary composition may remain a saved artifact if it lacks playback capability.
2. **Echo** admits only a validated, bounded plan and its profile under the separate effect authority in [RFC 0012](0012-witnessed-studio-effects.md). Retain the original score revision, plan digest, sample rate, seed, renderer identity and exact resource reservation. A digest by itself grants no permission. Replay reads the record and never plays it.
3. **Desk** adapts agent, editor, import and jam requests through the same checker. Expose effective limits via [RFC 0014](0014-agent-capability-discovery.md). Reject an entire invalid request before stopping the current track or scheduling its replacement. A UI can offer a smaller arrangement as a new, explicitly accepted revision.
4. **Studio** decodes and revalidates the plan before allocating render buffers. A private constructor issues the only type the rendering entry points accept. Direct Rust and CLI callers must pass through it too. Compare the recomputed digest to the admitted one. Fail on mismatch or missing profile.

| Quantity | Initial profile |
| --- | --- |
| Normalized controls | Use explicit integer fields such as `masterGainMilli`, `velocityMilli` and `mixMilli` in 0–1000. Resonance 0–900, delay feedback 0–850 and delay damping 0–920. Reject values outside the supported domain, including reverb damping outside 50–900. |
| Pitch, shape and time | MIDI 0–127. Waveform 0–9. Detune spread 0–50 cents. Attack 1–4000 ms, decay 5–4000 ms, release 10–5000 ms. Delay taps 10–1900 ms. Integer Hz for cutoff, subject to §4. |
| Tempo and rate | Integer BPM 30–240 for tracks, 40–120 for ambient, 40–200 for jam. Integer ticks per beat 1–16. First profile permits 44,100 and 48,000 Hz. Hosts advertise their actual subset. |
| Score and resources | One to eight patches, one to 64 events per track request. Allow a rest through a declared duration. Use explicit silence for an empty bar. Valid zero-based channel, nonnegative start, positive duration. At most 16,777,215 frames per offline request including tails. Apply tighter host limits before admission. |

_Table 2. Proposed limits for the first release. A renderer that lacks an extended instrument mapping must reject that instrument before dispatch._

Use canonical unsigned integers on the wire. In JSON, use canonical decimal strings for wide counters and exact bounded integers for small values. Read tokens losslessly. Reject duplicate keys, negative zero, fractional or exponential spellings, unsupported fields, nulls and invalid references. Never round an unsafe JavaScript number into a tick. Any optional default must be defined by the profile and materialized before hashing. Preserve stable source order for simultaneous notes.

For each request, check the exact frame count, peak voices, estimated voice operations, delay storage, output bytes and peak working bytes with checked intermediates. Include concurrent temporary buffers. Reserve against the published host and session budgets before work. A pure compiler budget cannot pay for an unbounded renderer. At the current frame cap a stereo pair of binary64 samples costs almost 256 MiB for the frames alone. A streaming host separately limits work per bar, pending commands and retained voices. Reject before partial application.

Return a structured failure with phase, code, field or frame, bounds, profile and request identity. Examples include `AmbiguousUnit`, `InvalidChannel`, `Overflow`, `BudgetExceeded`, `UnsupportedRate` and `UnstableFilter`. Missing data, an incomplete stream, duplicate headers, failed reads, missing end markers and malformed CLI fields are failures. Require an explicit demo command for demo music.

## 3. The clock

Use checked wide integer products and rational times. Round once at an absolute sample boundary, to nearest with ties to even. Reject arithmetic overflow and zero denominators. A score tick is a musical coordinate. An Echo tick orders application history.

```text
boundary(t) = round_even(t × 60 × sampleRate / (bpm × ticksPerBeat))
start       = boundary(startTick)
end         = boundary(checked_add(startTick, durationTicks))
frames      = end − start
```

_Listing 1. Each note occupies the half-open interval from start to end. Reject a positive duration that quantizes to zero frames._

For tempo changes, retain the exact elapsed rational at each change and add the next segment before rounding. Limit the number of segments and denominator size. Reject a plan that exceeds those limits. Use successive boundary differences for bars. At 44,100 Hz and 92 BPM, 23 four-beat bars last exactly 2,646,000 samples. [Rounding each bar independently][bar] loses 11 samples over that span.

For offline length use the maximum exact note end plus its own release and the declared effect tail, rounded up to cover the full interval. The first profile reserves 1,500 ms of effect tail and at least two seconds overall. Declare the finite cutoff of that tail to the caller. Compute ambient taps as 3/4 and 1 beat at the selected tempo. Reserve at least `ceil(sampleRate × 60 / minimumBpm) + 1` frames for each ambient delay ring. The extra frame accounts for [the read limit][ring]. Recompute on a rate change. Reject an unsupported allocation.

## 4. The renderer

The current setting is reachable. [Desk accepts a 12,000 Hz cutoff][bridge] and converts resonance 200 to 0.2. Its [dispatch][dispatch], [serializer and child process][child], [native parser][parser] and [voice mixer][mixer] pass this pair to [Studio’s filter][filter] at 44,100 Hz. The filter’s 0.42 times rate ceiling permits it.

For fixed coefficients, put `f = 2 sin(π cutoff / rate)` and `q = 1 − resonance`. The filter’s zero-input update has trace `2 − f² − fq` and determinant `1 − fq`. Substituting −1 in its characteristic polynomial gives `4 − f² − 2fq`. A negative result puts a real pole below −1. This happens even with exact arithmetic.

For that pair, `f² + 2fq ≈ 4.69126`. A JavaScript binary64 transcription using a unit impulse produced its first nonfinite output at zero-based sample 1,483. The 1,200 Hz control stayed finite for all 4,096 samples. This exercise tested the recurrence. The native Rust build and audio device were not exercised. The [PCM writer][wav] currently replaces a nonfinite sample with zero. Changing to fixed-point without stabilizing the filter would exchange runaway floating-point state for overflow.

**Immediate containment.** Limit the current filter to `40 ≤ cutoffHz ≤ min(12000, floor(sampleRate / 5))` for this profile. Use integer comparisons before rendering. For fixed coefficients, the worst case at one fifth of rate and q = 1 gives `f² + 2fq < 3.74`. Verify all derived coefficients too. Forbid unverified modulation or state carry across abrupt coefficient changes. The static bound alone says nothing about arbitrary coefficient switching. Test sweeps, parameter changes and long runs separately. Replace the filter or certify a wider domain under a new renderer version before restoring higher cutoffs.

**Native sample processing.** Convert integer thousandths exactly once at the named DSP adapter, using the declared scale. Forbid binary floating-point in score interpretation, scheduling, eligibility, budget checks, canonical encoding and application state. Keep host sample buffers, meters and oscillator phases private to the renderer. A host may return a bounded observation with a result code, frame count, renderer build and PCM digest. A portable, bit-identical PCM claim needs its own profile covering tables, transcendental approximations, rounding, overflow, dithering and cross-target output vectors.

**Failure.** Detect invalid state before limiting or encoding, including nonfinite values, excessive internal levels and invalid coefficients. Set and test a per-stage headroom bound in the renderer manifest. On failure, stop the affected voice or stream safely, discard any incomplete offline output and report `RenderFault` with the first frame, stage and already submitted frame count. Never label substituted silence as a completed render. Retain partial delivery evidence if live playback already began.

## 5. Enforcement and migration

- Separate the integer plan library from the renderer. Deny dependencies from the plan library into DSP, platform math or native audio. Reject floating-point types, constants, casts and operations in the canonical dependency closure after macro expansion and code generation. Check reachable compiler IR, linked Wasm instructions and permitted imports. Fail closed on an opaque dependency. Include a deliberately failing helper dependency and generated-code fixture in CI.
- Generate bindings and a single conformance corpus from the profile. A host must present the matching profile digest and pass the same vectors before a new pin is promoted. Require a negative test that a stand-alone SDK program with an invalid dynamic output compiles but fails admission without dispatch.
- Keep historical v1 artifacts readable by original digest. Convert through a named adapter only when source units are established. Reject ambiguous legacy JSON and offer an explicit unit choice with a preview. Preserve original bytes and write a linked revision. Existing receipts stay as recorded. Roll back a bad release by disabling the new capability and retaining read access. Never fall back to the old heuristic on failure.

## 6. Release tests

| Fixture | Required result |
| --- | --- |
| Every integer from 0 through 1000, tested at each supported unit field | Accepted values preserve order and exact canonical round trips. Gain 1 and 2 yield 0.001 and 0.002 at the DSP adapter. Out-of-domain values fail. |
| Null note, unknown waveform, 65th note, 140 notes, bad channel, duplicate key, partial CLI stream | Typed failure with field location. No partial score, demo output, player launch or change to current playback. |
| Start tick 2^32, end overflow near U64 maximum, pathological rate, exact frame budget and one above | No wrap, allocation before validation or clipping. Exact budget passes if the other limits permit it. |
| 23 bars at 92 BPM, tempo switch, restart at a bar, two sample rates | Absolute boundaries match one reference clock. At 48 kHz and 64 BPM the right tap is at 45,000. At 44.1 kHz and 40 BPM it is at 66,150. |
| 12,000 Hz at 44.1 kHz with resonance 200 milli, stable control, swept parameters and injected NaN | Reject the unsafe pair before work under containment. An eventual replacement must pass impulse, sustained and modulation tests. An injected fault cannot produce a success receipt. |
| Native x86-64, ARM64 and Wasm against the pinned vectors | Identical plan bytes, sample boundaries, acceptance and error codes. PCM is compared only within the claimed rendering profile. |

_Table 3. Retain the input, expected plan or rejection, actual result, tool versions and negative controls with each release._

## Appendices

### Evidence and scope

Desk [introduced the DSP][origin] before extracting Studio. The original filter source and the [pinned Studio copy][filter] have identical bytes. The relevant Desk revision [pins that Studio revision][pin]. The current [ambient repeatability test][test] compares two fresh instances in one process over 4,410 frames. It cannot establish portability or stability for all permitted patches.

### Colophon

Codex prepared this draft on December 18, 2026. Exact source revisions are linked below. The thresholds and wire design are proposals. Human review and native regression runs are pending.

[core]: https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/SPEC_edict-language-v1.md#L2020-L2021
[bunny]: https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/SPEC_edict-language-v1.md#L2085-L2125
[guide]: https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/studio.md#L13-L18
[lawpack]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/synth/lawpack.json#L13-L41
[score]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/lawpacks/synth/track.ambyte#L4-L27
[host]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/topics/sdk-and-lawpacks/README.md#L20-L22
[bridge]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/studio-bridge.ts#L74-L138
[runner]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/src/bin/desk-synth.rs#L52-L61
[voices]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/track.rs#L155-L204
[cap]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/track.rs#L459-L469
[delay]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/lib.rs#L422-L428
[bar]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/track.rs#L269-L299
[ring]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/dsp.rs#L137-L143
[dispatch]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/desk-app.ts#L518-L572
[child]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-ambient.ts#L173-L201
[parser]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/src/bin/desk-synth.rs#L177-L202
[mixer]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/track.rs#L239-L252
[filter]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/dsp.rs#L90-L99
[wav]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/wav.rs#L47-L52
[origin]: https://github.com/flyingrobots/desk/blob/6839c4cb88ce764746e5b0b733ac2f39a4b3d70c/rust/src/ambient/dsp.rs#L90-L99
[pin]: https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/Cargo.toml#L26
[test]: https://github.com/flyingrobots/studio/blob/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb/src/lib.rs#L533-L545
