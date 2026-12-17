# Desk

Desk is a terminal workspace for working with agents. Its initial screen
opens with a focused text entry box at the bottom.

The TypeScript UI uses Bijou. A Rust library compiled to WebAssembly owns
the application state. The terminal keeps cursor position and layout local.

## Run locally

Use Node.js, npm, rustup, and `wasm-bindgen` CLI 0.2.130 on your PATH.
The project’s Rust toolchain file selects the compiler and WebAssembly target.

```sh
npm ci
npm run build
npm start
```

For TypeScript development, run `npm run dev` after the initial build. Run
`npm run build:wasm` again when the Rust source changes.

Type to edit the draft. Use Left, Right, Home, and End to move within the line,
and Ctrl+C to quit.

## UI source

The workspace is authored in `src/ui/workspace.graphql`. Wesley UI compiles it
to `ui-scene-ir/1`, and Desk’s Bijou adapter maps the scene’s draft binding to
the interactive text-entry block. The generated scene is checked in so the
regular build can run without either compiler checkout.

To regenerate it, use Wesley UI at `5f353cc` (with its dependencies installed)
and its Bijou compile adapter. The current scene was generated with Bijou
`17777b0e`.

```sh
WUI_ROOT=/path/to/wesley-ui BIJOU_ROOT=/path/to/bijou npm run compile:ui
npm test
```
