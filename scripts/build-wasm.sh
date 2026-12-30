#!/bin/sh
# Builds the Node.js bindings in target/desk-wasm.
# Requires rustup and wasm-bindgen CLI 0.2.130 on PATH.
set -eu
unset CDPATH

main() {
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    printf '%s\n' 'install wasm-bindgen CLI 0.2.130 before building Desk Wasm' >&2
    return 1
  fi

  version=$(command wasm-bindgen --version)
  if [ "$version" != 'wasm-bindgen 0.2.130' ]; then
    printf 'Desk requires wasm-bindgen CLI 0.2.130, found %s\n' "$version" >&2
    return 1
  fi

  cd "$(dirname "$0")/.."
  rustc_path=$(command rustup which --toolchain 1.100.1 rustc)
  if [ "${1-}" = "--echo-pilot" ]; then
    RUSTC="$rustc_path" CARGO_INCREMENTAL=0 command rustup run 1.100.1 cargo build --locked --release \
      --manifest-path experiments/echo-draft/Cargo.toml --target wasm32-unknown-unknown \
      --target-dir target/echo-pilot-build -j 4
    command wasm-bindgen --target nodejs --out-dir target/echo-pilot-build/bindings \
      target/echo-pilot-build/wasm32-unknown-unknown/release/desk_echo_draft.wasm
    command node scripts/restrict-echo-exports.mjs target/echo-pilot-build/bindings/desk_echo_draft_bg.wasm
    mkdir -p target/desk-echo
    cp target/echo-pilot-build/bindings/desk_echo_draft.js target/echo-pilot-build/bindings/desk_echo_draft_bg.wasm target/desk-echo/
    printf '%s\n' '{"type":"commonjs"}' > target/desk-echo/package.json
    printf '%s\n' 'module.exports = { PilotDraft: require("./desk_echo_draft.js").PilotDraft };' > target/desk-echo/index.cjs
    return
  fi
  RUSTC="$rustc_path" \
  command rustup run 1.100.1 cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
  command wasm-bindgen --target nodejs --out-dir target/desk-wasm \
    target/wasm32-unknown-unknown/release/desk_core.wasm
  printf '%s\n' '{"type":"commonjs"}' > target/desk-wasm/package.json
}

main "$@"
