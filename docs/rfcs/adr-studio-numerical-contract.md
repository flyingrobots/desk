---
title: "Accept a numerical contract for Studio"
type: adr
status: accepted
visibility: private
date: 2026-12-18
decision_owner: James Ross
related: [0013-studio-numerical-contract.md]
---

# Accept a numerical contract for Studio

**James Ross ratified [RFC 0013](0013-studio-numerical-contract.md) without amendment on December 18, 2026.** The reviewed RFC retains its original proposal text. This record establishes acceptance. Release and deployment decisions remain separate.

The SHA-256 digest of the exact UTF-8 bytes of [RFC 0013 · A numerical contract for Studio, Editor’s Edition](0013-studio-numerical-contract.md) is `278b0495daf36457d4898731a55fb5a8a3ae6f2c0c3021de07d50ad57d82bed0`. If the text changes, review and identify the new bytes before adoption.

## Context

An integer field can carry more than one unit. Desk currently maps a gain of 1 to full scale and 2 to two thousandths. A setting accepted by the JSON bridge also reaches a filter whose recurrence can diverge at 44,100 Hz. A bounded Ambyte result does not establish either a stable renderer or an acknowledged host action. The mechanisms are independently testable. Neither has been linked to the observed listening session.

## Decision

Accept RFC 0013 under the following terms.

1. Require a versioned numerical profile. Bind units, ranges, target capabilities, resource limits and rounding to the plan. Require exact integer or checked rational interpretation through the last scheduled frame.
2. Check dynamic Ambyte output before effect admission. Require the identical checks for direct callers and at native decode. Reject malformed or over-budget requests intact. Never select a demo song, substitute a patch, move a note or shorten a score implicitly.
3. Keep floating-point sample processing inside an isolated host adapter. Enforce the dependency direction and canonical arithmetic policy at build time. Require matching profiles and checked conversion at runtime. Playback may use a host-specific signal. Any claim of portable PCM requires a separately verified profile.
4. Withhold unsafe filter settings until their supported range has evidence. Reject nonfinite or runaway internal state. Record failures and partial delivery against the exact request. Preserve valid silence as a legitimate render.
5. Require the release tests in RFC 0013 §6. Distinguish the recorded Node observations, the arithmetic model and unexecuted native regressions in the review.

## Alternatives considered

**Ban floating-point everywhere.** This would also require a defined numerical profile for oscillators, filter coefficients and limiting. It leaves the 1-to-2 unit ambiguity and the unstable recurrence intact. Defer this larger commitment until a shared byte-identical rendering requirement justifies it.

**Keep the current coercions and add warnings.** A warning cannot restore 76 dropped notes. The renderer must operate on the score named by the request, and a migration that changes the meaning needs an explicit revision.

**Validate only in Ambyte.** Native callers and host controls can bypass compilation. Require validation where typed output crosses the boundary and where the renderer consumes it.

## Consequences

Some old inputs will need explicit unit selection. High cutoffs lose availability under the initial containment rule. Older artifacts remain readable by digest, and a failed rollout can disable new rendering without rewriting history. An admitted plan can still encounter a missing player, device error or unknown outcome. The evidence rules in [RFC 0012](0012-witnessed-studio-effects.md) govern those claims.

## Revision policy

Keep the RFC bytes immutable. Record amendment text here or issue a separately hashed revision. A change to the accepted DSP range, byte-identity promise or canonical float policy requires a new decision.
