# Desk SDKs and Lawpacks

Desk exposes its application-level tool, background ambient, and Synth Studio capabilities through pinned Ambyte lawpacks built with `amblicit` and executed against Echo. Neutral Echo-level lawpacks (`echo.warp@1`) are documented in the Echo repository, and standalone Ambyte-level lawpacks (`ambyte.synth@1`, `ambyte.instrument@1`, `std.files@1`) are documented in the Ambyte repository.

## Desk Lawpack Inventory

Desk owns three application-specific lawpacks under [sdk/](../../../sdk/) for general pure tools, background ambient modulation, and top-down Synth Studio drawer control.

| Lawpack | Target Profile | Manifest Digest | Source | Purpose |
| --- | --- | --- | --- | --- |
| `desk.sdk@1` | `echo.dpo@1` | `sha256:61e88e0b82b61fbc2ad0d401d67eaba334f52bd8a2112d21ddb4747cafbeed15` | [sdk/desk.lawpack.json](../../../sdk/desk.lawpack.json) | Core Desk pure-compute types (`Text`, `Task`, `Tool`, `Claim`, `Document`, `Report`) |
| `desk.ambient@1` | `echo.dpo@1` | `sha256:26ff9ed79c365cb6eb045bf059063305e0afc4912df4511388709cf54a0ac215` | [sdk/ambient/lawpack.json](../../../sdk/ambient/lawpack.json) | Modulate Desk background ambient synth (`AmbientParams`, `MoodPreset`) |
| `desk.studio@1` | `echo.dpo@1` | `sha256:d5dda4c900b8546107e0163e90fdee5199c4313c55e71e98eb2977330729aff6` | [sdk/studio/lawpack.json](../../../sdk/studio/lawpack.json) | Control top-down Synth Studio drawer visibility and layout (`StudioPanelSpec`, `StudioEvent`) |

_Table 1. Desk-owned Ambyte lawpacks._

Desk also pins and consumes `std.files@1` (`sdk/files/`), `ambyte.synth@1` (`sdk/synth/`), and `ambyte.instrument@1` (`sdk/instrument/`) from Ambyte.

## Preparing the Local Kit

Before agents can compile Ambyte programs against the audio and studio lawpacks, install the built bundles into your local kit (`~/.local/share/desk/pure-toolchain` by default).

```sh
node scripts/prepare-audio-sdks.mjs "${XDG_DATA_HOME:-$HOME/.local/share}/desk/pure-toolchain"
```

_Listing 1. Build and install `desk.ambient@1`, `ambyte.synth@1`, `desk.studio@1`, and `ambyte.instrument@1` into the local kit._

When [src/node-pure-tools.ts](../../../src/node-pure-tools.ts) opens a chat session, it reads each `manifest.sha256` from the kit and supplies the coordinates and digests in the agent prompt context.

## Audio and Synth Studio Runtime

Desk pairs the Desk and Ambyte audio lawpacks with a pure-Rust DSP engine in [rust/src/ambient/mod.rs](../../../rust/src/ambient/mod.rs) and two native binaries built from [Cargo.toml](../../../Cargo.toml).

```sh
cargo build --release --bin desk-ambient --bin desk-synth
```

_Listing 2. Build the native background ambient player and custom `TrackSpec` renderer._

When running `npm run dev`, Desk launches `desk-ambient --loop --telemetry` via `/usr/bin/afplay` and streams downsampled waveform telemetry to the top-down Synth Studio drawer (`F8` or `F5 -> Synth Stage`). Agents can stop BGM, configure the drawer, or play custom `TrackSpec` compositions through [src/studio-bridge.ts](../../../src/studio-bridge.ts), while custom instruments and tracks can be persisted as WARP node attachments via `std.files@1`.

## Colophon

Agent-written documentation (`Gemini 4 Hydrogen`, 2026-12-18) — ready for human editorial review.
