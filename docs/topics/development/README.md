# Develop Desk

The TypeScript UI uses Bijou. A Rust library compiled to WebAssembly owns the application state. The terminal keeps cursor position and layout local. Launch runs one application, `createDeskApplication`. Its state stack begins in boot, stacks the title screen when services are ready, and replaces the title screen with cosmos after Enter. `Ctrl+K` opens the Bijou command palette in a `modal()` overlay. **Return to title screen** and idle cosmos `Esc` open a return confirm modal; confirming it replaces cosmos with the title screen and keeps the cosmos runtime so Enter can restore it. `Esc` on the title screen, `Ctrl+C`, and **Quit Desk** open Bijou’s quit confirm modal from `renderShellQuitOverlay`. `schemas/desk.application.graphql` defines that state stack and the CLI argument parser, `scripts/desk-cli.mjs` defines Parley-vous discovery metadata and option bounds, and `schemas/desk.echo.tick.v1.json` and `schemas/desk.engine.status.v1.json` define the Parley wire record schemas.

Start with the [local build](../../../README.md#run-locally). For TypeScript development, run `npm run dev` after the initial build. Run `npm run build:wasm` again when the Rust source changes.

The [Echo draft pilot](../../../experiments/echo-draft/README.md) runs the editor against a pinned Echo host through Node/Wasm.

## Why the draft build resolves Studio

Desk’s [draft pilot](../../../experiments/echo-draft/Cargo.toml) depends on both Echo’s `warp-wasm` and Desk’s `desk-core`. The [Desk library](../../../rust/src/lib.rs) re-exports Studio’s renderer as `desk_core::ambient` for the audio players. That dependency enters the pilot through Desk. Echo has no Studio dependency.

After changing Desk’s Rust dependencies, check both the root lockfile and the pilot’s standalone lockfile. Run the following from the Desk checkout.

```sh
cargo tree --locked --manifest-path experiments/echo-draft/Cargo.toml --target wasm32-unknown-unknown -i studio-dsp
npm run build
npm run test:parley
```

_Listing 1. Trace the renderer to Desk, rebuild both Wasm targets and exercise the terminal integration._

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

_Listing 2. Regenerate the application and CLI schema outputs and verify the build and tests._

## UI source

The workspace is authored in `src/ui/workspace.graphql`. Wesley UI compiles it to `ui-scene-ir/1`, and Desk’s Bijou adapter maps the scene’s draft binding to the interactive text-entry block. The generated scene is checked in so the regular build can run without either compiler checkout.

To regenerate it, use Wesley UI at `5f353cc` (with its dependencies installed) and its Bijou compile adapter. The current scene was generated with Bijou `17777b0e`.

```sh
WUI_ROOT=/path/to/wesley-ui BIJOU_ROOT=/path/to/bijou npm run compile:ui
npm test
```

_Listing 3. Regenerate the workspace scene and run the tests after changing the UI source._

## Commands and events

TypeScript pushes the text-entry layer onto Bijou’s input stack when the editor opens and removes it when the editor closes. View selection and cursor movement stay in the terminal UI.

A draft edit sends a `draft.replace` command through Wasm to Rust. Rust queues a revisioned event, and the TypeScript bridge publishes it on the draft channel. The terminal subscribes to that channel and renders the authoritative text. New subscribers receive the latest event immediately, including the initial empty draft at revision zero.

[All Desk guides](../../README.md)
