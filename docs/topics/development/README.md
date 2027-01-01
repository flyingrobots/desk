# Develop Desk

Desk defaults to the native Rune window. Both the window and standalone terminal mount `createDeskApplication` with `runDeskSession`. The window requests the Bijou surface and native presentation tree from a single render. The terminal requests the surface alone. Switching the window's presentation preserves the running session.

The Wesley UI scenes in `src/ui` define the welcome action, workspace shortcuts, composer binding and revision inspector. The [shared shortcuts](../../../src/blocks/shortcuts.ts) resolve each command by ID for keyboard input and native controls. Other components use [Bijou blocks](../../../packages/bijou-rune/README.md#add-a-component) with TypeScript layout and custom GPU drawing where needed. Add the component once, then exercise it through both presentations.

## Session and input

Desk runs one application. Its state stack begins in boot, stacks the title screen when services are ready, and replaces the title screen with cosmos after Enter. `Ctrl+K` opens the Bijou command palette in a `modal()` overlay. **Return to title screen** and idle cosmos `Esc` open a return confirm modal; confirming it replaces cosmos with the title screen and keeps the cosmos runtime so Enter can restore it. `Esc` on the title screen, `Ctrl+C`, and **Quit Desk** open Bijou’s quit confirm modal from `renderShellQuitOverlay`. `schemas/desk.application.graphql` defines that state stack and the CLI argument parser, `scripts/desk-cli.mjs` defines Parley-vous discovery metadata and option bounds, and `schemas/desk.echo.tick.v1.json` and `schemas/desk.engine.status.v1.json` define the Parley wire record schemas.

Start with the [local build](../../../README.md#run-locally). Use `npm run dev` to rebuild and start the live window. Use `npm run dev:tui` for the standalone TypeScript terminal. Run `npm run build:wasm` again when Rust code for the Wasm target changes. `npm test` includes block parity and window session tests. See the [Rune guide](../../../experiments/rune-block/README.md#run-locally) for native builds and GPU capture.

The [Echo draft pilot](../../../experiments/echo-draft/README.md) runs the editor against a pinned Echo host through Node/Wasm.

## Use Just

Run `just` from Desk or a subdirectory to list the [recipes](../../../justfile). Use Just 1.60 or later for per-command help. Follow [Run locally](../../../README.md#run-locally) for the toolchains and profile settings. On a new checkout, `just setup` runs `npm ci` (replacing `node_modules`) and builds Desk. The first Rune fetch needs Git with `clone --revision` support. If you have an older Git, [prepare Rune manually](../../../experiments/rune-block/README.md#run-locally) first. Setup leaves an existing Rune checkout alone and stops if its revision differs.

Run `just doctor` to check the installation. Use `just preview` for the offline window. For a live session, `just dev` builds and opens the native window, `just run` opens the last build immediately, and `just tui` starts the standalone terminal without building Rune.

By default, `just dev` skips build progress and warnings from the pinned Rune checkout. Desk warnings and compiler errors stay visible. Use `just build --verbose` for full build diagnostics or `just dev --verbose` to include Rune's startup timings as well. Set `RUNE_PERF_WARN=1` to see those timings with `just run`.

Use `just check` for a quick type and Rust check or `just verify` for the build, application tests, Rust suites and Echo and Parley integrations.

### Capture the cell flip

With FFmpeg on your path, record the [offline sequence](../../../experiments/rune-block/flip.json). Each run replaces the MP4 with the chosen name in `target/`. Pick a fresh name to keep an earlier take.

```sh
just record --help
just record --fps 120 --quality 12 --name flip-120
```

_Listing 1. Write an 11.9-second clip to `target/flip-120.mp4`._

The options are independent and can appear in any order. Without options, `just record` writes `target/desk-wave.mp4` at 60 fps with an H.264 constant rate factor of 16. Lower `--quality` values give higher fidelity. Use `just compare` for two still images of the same inspector revision in `target/bijou.png` and `target/native.png`.

## Why the draft build resolves Studio

Desk’s [draft pilot](../../../experiments/echo-draft/Cargo.toml) depends on both Echo’s `warp-wasm` and Desk’s `desk-core`. The [Desk library](../../../rust/src/lib.rs) re-exports Studio’s renderer as `desk_core::ambient` for the audio players. That dependency enters the pilot through Desk. Echo has no Studio dependency.

After changing Desk’s Rust dependencies, check both the root lockfile and the pilot’s standalone lockfile. Run the following from the Desk checkout.

```sh
cargo tree --locked --manifest-path experiments/echo-draft/Cargo.toml --target wasm32-unknown-unknown -i studio-dsp
npm run build
npm run test:parley
```

_Listing 2. Trace the renderer to Desk, rebuild both Wasm targets and exercise the terminal integration._

## Application and CLI schema

`schemas/desk.application.graphql` generates the checked-in files under `src/generated/desk-application.d.ts`, `src/generated/cli/`, and `schemas/generated/`. Because those generated outputs are checked in, `npm run build` and `npm test` run without the Wesley CLI toolchain and do not regenerate them automatically.

The generated CLI argument validator uses the `zod` runtime dependency (`zod@^4.6.7`). Run `npm ci` after pulling changes or updating `package-lock.json`.

After editing `schemas/desk.application.graphql`, regenerate the checked-in outputs with `wesley`, `wesley-json-schema`, and `wesley-cli` (`wesley-cli-typescript` `0.1.0-alpha.1`) available on `PATH`. `scripts/generate-desk-schema.mjs` also syncs the generated CLI result validators with `schemas/desk.echo.tick.v1.json` and `schemas/desk.engine.status.v1.json` and updates `src/generated/cli/cli.provenance.json` digests.

```sh
npm run generate:schema
npm run build:ui
npm test
npm run test:parley
```

_Listing 3. Regenerate the application and CLI schema outputs and verify the build and tests._

## UI source

The workspace is authored in `src/ui/workspace.graphql`. Wesley UI compiles it to `ui-scene-ir/1`, and Desk’s Bijou adapter maps the scene’s draft binding to the interactive text-entry block. The generated scene is checked in so the regular build can run without either compiler checkout.

To regenerate it, use Wesley UI at `5f353cc` (with its dependencies installed) and its Bijou compile adapter. The current scene was generated with Bijou `17777b0e`.

```sh
WUI_ROOT=/path/to/wesley-ui BIJOU_ROOT=/path/to/bijou npm run compile:ui
npm test
```

_Listing 4. Regenerate the workspace scene and run the tests after changing the UI source._

`just scenes --help` shows how to pass those same checkout paths with `--wesley` and `--bijou`. Omitted options use `WUI_ROOT` and `BIJOU_ROOT` respectively.

## Commands and events

TypeScript pushes the text-entry layer onto Bijou’s input stack when the editor opens and removes it when the editor closes. View selection and cursor movement stay in the terminal UI.

A draft edit sends a `draft.replace` command through Wasm to Rust. Rust queues a revisioned event, and the TypeScript bridge publishes it on the draft channel. The terminal subscribes to that channel and renders the authoritative text. New subscribers receive the latest event immediately, including the initial empty draft at revision zero.

[All Desk guides](../../README.md)
