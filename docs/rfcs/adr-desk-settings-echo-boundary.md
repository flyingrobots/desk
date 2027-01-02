---
title: "Who owns F2 settings?"
type: adr
status: accepted
visibility: private
date: 2027-01-02
decision_owner: James Ross
related: [0001-settings.md]
---

# Who owns F2 settings?

**Echo commits every effective setting through a WARP rewrite.** Choose option B of [#120](https://github.com/flyingrobots/desk/issues/120), including visual preferences. A person who rewinds a workspace must see the choices that applied at that tick. This costs a commit for a changed camera angle. Rendering the resulting frames needs no settings writes.

This decision accepts the ownership, schema and startup rules of [RFC 0001](0001-settings.md) as amended below. It leaves the generator design and implementation open. Today [settingsKey](../../src/ui/settings.ts) and [applySettings](../../src/desk-app.ts) still change TypeScript state. [#121](https://github.com/flyingrobots/desk/issues/121) covers the migration.

## Which rows does this cover?

The first 17 entries reproduce the audit at `e0867d94`. In [settingsSections](../../src/ui/settings.ts) at `cd1f289`, the two original agent rows have gone and the final eight entries have appeared. That gives 23 current row types. The visible count varies with capabilities and profiles. Each eligible profile supplies a model row, and each agent gets an interjection row when dynamics are available. The two historical rows remain classified for compatibility.

| Row ID | Owner | Decision and reason |
| --- | --- | --- |
| `theme` | Echo tick | Shell theme determines the palette of the restored workspace. |
| `cursor-rate` | Echo tick | Blink rate determines cursor timing during reproduction. |
| `cursor-shape` | Echo tick | Shape determines which cursor the editor displays. |
| `cursor-effect` | Echo tick | Effect determines how the cursor signals focus. |
| `knot-distance` | Echo tick | Distance sets the camera framing. |
| `knot-yaw` | Echo tick | Yaw in degrees fixes the horizontal viewing angle. |
| `knot-pitch` | Echo tick | Pitch in degrees fixes the vertical viewing angle. |
| `knot-tilt` | Echo tick | Tilt in degrees fixes the image rotation. |
| `knot-mesh` | Echo tick | Mesh color fixes the surface appearance. |
| `knot-light` | Echo tick | Light color determines the illumination. |
| `knot-glow` | Echo tick | Glow color determines the halo. |
| `agent` | Echo tick | Historical selection routed new prompts to a recipient. Preserve historical routing without adding a selector. |
| `agent-model` | Echo tick | Historical model choice bound the selected agent’s next request. Resolve the agent at the original cut. |
| `fps` | Echo tick | FPS meter visibility changes the display. The host can measure frame intervals. |
| `speech` | Echo tick | Read agent replies selects the engine or disables new speech. |
| `speech-setup` | Echo tick | Download Kokoro requests a setup proposal. Record its outcome separately. |
| `ambient` | Echo tick | Background music requests playback or stop. Device status needs observation. |
| `room-agents` | Echo tick | Room agents displays the admitted roster and configuration status read-only. The room retains membership authority. |
| `agent-model:${name}` | Echo tick | Bind the next invocation to the named agent’s validated model. |
| `dynamics` | Echo tick | Conversation dynamics controls whether listeners may receive speech excerpts. |
| `listener:${name}` | Echo tick | Interjection tendency affects the named agent’s participation. |
| `recognizer` | Echo tick | Dictation selects the recognizer that processes microphone input. |
| `keys` | Echo tick | Typing volume sets the gain for keyboard feedback. |
| `instrument` | Echo tick | Keyboard sound selects the synthesis instrument. |
| `kittens` | Echo tick | Kitten notes controls the gain for agent feedback. |

No row belongs to host presentation. The terminal can draw pixels, calculate geometry and maintain disposable caches from verified cuts. WARP owns drawer focus and navigation too, including while the title covers a retained session. These UI transitions belong to the workspace graph and need no preference fields.

## What survives restart?

`schema/desk.graphql` is the canonical authored contract for fields, types, units, defaults, scope, constraints, CLI exposure and row bindings. Wesley derives Rust and TypeScript types and CLI and UI bindings. The session graph holds effective values and revision references. Model roster information as a projection and setup as a command. Neither is a saved switch.

Resolve a fresh launch in increasing precedence, within the actor’s permissions.

1. Start with schema defaults. Apply project defaults, then saved participant overrides, then temporary session overrides. Import external profile values and available choices as versioned observations. A file change can propose a revision only.
2. Explicit CLI launch flags supply the initial session overrides. Reject invalid flags before opening the terminal. Commit the resolved snapshot and verify readback before the first workspace frame. Flags leave saved values intact.
3. Save accepted F2 preference edits as participant overrides for this project. Clear any launch override for the edited field in the same rewrite so the edit takes effect immediately. A new session after restart retains these saved choices and drops temporary overrides. Recovery of the same session restores its committed layers, including temporary overrides, without reapplying launch arguments.

## How does a change take effect?

Follow the [settings runtime](../topics/workspace/warp-runtime.md#settings) and [settings lawpack](../topics/sdk-and-lawpacks/warp-lawpacks.md). Admit a typed `desk.settings@1` request with actor, scope, observed cut, base revision and ordered field values with units and provenance. Read only named fields, their dependencies, the relevant profile and capability revisions and scoped grants. Check authority, revision, type, range and cross-field constraints. A stale edit reports a conflict. Invalid or already effective values produce zero settings ticks and preserve the view.

Commit changed overrides, resolved revision and any required effect intents atomically. Publish one verified change set under [RFC 0004](0004-model-observation-and-projections.md). Replace the local writers in the drawer, launch path, shortcuts and device callbacks. If readback fails, report settings unavailable and rebuild the projection before accepting another edit. Never apply an optimistic local value.

For example, changing a voice pins queued work to its original revision and selects the new voice for subsequent work. Disabling audio fences affected work immediately. Follow the [external effects contract](../topics/workspace/external-effects.md) for verified intent, durable attempt, current authority and revocation checks before release. Admit completion, cancellation or failure separately. Keep desired and observed state distinct and reconcile uncertain attempts before retry. A setup proposal grants no installation permission. Installer policy remains a separate decision.

Restore settings and permissions at the selected cut on rewind or fork. Never inherit live handles or dispatch rights. Keep probes, installs and playback disabled during reproduction. For #121, compare headless and rendered traces through launch, edit, stale rejection, restart and rewind across a grant change. Exercise cancellation racing completion and crash recovery at the real entry point. Require zero live calls on offline replay and fork.
