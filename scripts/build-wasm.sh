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
  rustc_path=$(command rustup which --toolchain 1.97.1 rustc)
  RUSTC="$rustc_path" \
  command rustup run 1.97.1 cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
  command wasm-bindgen --target nodejs --out-dir target/desk-wasm \
    target/wasm32-unknown-unknown/release/desk_core.wasm
  printf '%s\n' '{"type":"commonjs"}' > target/desk-wasm/package.json
}

main "$@"
