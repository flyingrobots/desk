# Desk SDKs and lawpacks

Desk compiles agent tools with `desk.sdk@1` and project operations with `std.files@1`. The [compiler adapter](../../../src/node-pure-tools.ts) selects those profiles. Saving an audio program as a project attachment does not run it.

## Studio integration

[Studio](https://github.com/flyingrobots/studio) owns `studio.synth@1`, `studio.instrument@1`, `studio.ambient@1` and the Rust renderer. [Cargo.toml](../../../Cargo.toml) pins one revision for both the native players and the Ambyte bundle installer. Desk owns [drawer controls](../../../sdk/studio/lawpack.json) and [Kitten descriptions](../../../sdk/kitten/lawpack.json).

With Cargo, Node.js and the local Ambyte toolchain installed, run these commands from Desk.

```sh
cargo build --locked --release --bin desk-ambient --bin desk-synth --bin desk-jam
node scripts/prepare-audio-sdks.mjs "${XDG_DATA_HOME:-$HOME/.local/share}/desk/pure-toolchain"
```

_Listing 1. Build the players and prepare a complete generation of five standalone bundles._

The installer switches `desk-audio.current` after every bundle builds. Existing generations and legacy bundles remain available for old imports. A new coordinate requires a new digest and verification. Follow [Studio’s build instructions](https://github.com/flyingrobots/studio#start-with-an-ambyte-program) to compile standalone examples.

## Playback

On macOS, Desk uses `afplay` and displays waveform telemetry in Synth Studio (F8). A successful agent reply consisting solely of one fenced `desk-studio` JSON block can request local controls. Failed, stopped and tool-result messages cannot operate the player. These host actions do not run an Ambyte program or publish an Echo commit.
