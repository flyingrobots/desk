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
