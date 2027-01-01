#!/usr/bin/env bash
# Builds the experiment-local Echo group-chat WASM targets:
#   - `pkg/` (`--no-default-features --features demo-kernel`): shipping demo loaded by `index.html` (zero `fault_bridge`).
#   - `pkg-verifier/` (`--no-default-features --features verifier-wasm`): clean isolated verifier WASM (zero `warp-wasm`, `GroupChatKernel`, `GateABridge`, or `fault_bridge`).
#   - `pkg-test-harness/` (`--features test-fault-harness`, only when `BUILD_TEST_HARNESS=1`): non-demo fault-bundle producer for `make verify`.
# Requires `rustup` (with toolchain 1.100.1 + target wasm32-unknown-unknown) and `wasm-bindgen 0.2.130` on PATH.

main() {
  if [[ -z "${BASH_VERSINFO[0]:-}" ]]; then
    printf '%s\n' "build.sh requires bash" >&2
    return 2
  fi
  set -euo pipefail
  if ((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4))); then
    shopt -s inherit_errexit
  fi
  if ((BASH_VERSINFO[0] > 5 || (BASH_VERSINFO[0] == 5 && BASH_VERSINFO[1] >= 2))); then
    shopt -u patsub_replacement
  fi
  unset CDPATH GLOBIGNORE
  umask 022

  local script_dir
  script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  local kernel_dir
  kernel_dir="$(cd "${script_dir}/../../rust/chat-kernel" && pwd)"
  local pkg_dir="${script_dir}/pkg"
  local pkg_verifier_dir="${script_dir}/pkg-verifier"
  local pkg_harness_dir="${script_dir}/pkg-test-harness"
  local toolchain="${RUST_TOOLCHAIN:-1.100.1}"
  local cargo_flags_raw="${CARGO_FLAGS:---locked}"
  local build_harness="${BUILD_TEST_HARNESS:-0}"

  if ! command -v rustup >/dev/null 2>&1; then
    printf '%s\n' "missing rustup on PATH" >&2
    return 1
  fi
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    printf '%s\n' "missing wasm-bindgen 0.2.130 on PATH" >&2
    return 1
  fi

  local wb_ver
  wb_ver="$(command wasm-bindgen --version)"
  if [[ "${wb_ver}" != "wasm-bindgen 0.2.130" ]]; then
    printf 'expected wasm-bindgen 0.2.130, found %s\n' "${wb_ver}" >&2
    return 1
  fi

  local rustc_bin
  rustc_bin="$(command rustup which --toolchain "${toolchain}" rustc)"

  local -a cargo_flags=()
  read -r -a cargo_flags <<< "${cargo_flags_raw}"

  cd "${kernel_dir}"

  # 1. Shipping demo WASM (`pkg/`): `demo-kernel` only — zero `fault_bridge` or permissive harness exports!
  RUSTC="${rustc_bin}" CARGO_INCREMENTAL=0 command rustup run "${toolchain}" \
    cargo build "${cargo_flags[@]}" --no-default-features --features demo-kernel --release --target wasm32-unknown-unknown -j 4
  mkdir -p "${pkg_dir}"
  command wasm-bindgen --target web --out-name group_chat_kernel --out-dir "${pkg_dir}" \
    "${kernel_dir}/target/wasm32-unknown-unknown/release/desk_chat_kernel.wasm"

  # 2. Clean isolated offline verifier WASM (`pkg-verifier/`): `verifier-wasm` only — zero `warp-wasm`, `GroupChatKernel`, `GateABridge`, or `fault_bridge`!
  RUSTC="${rustc_bin}" CARGO_INCREMENTAL=0 command rustup run "${toolchain}" \
    cargo build "${cargo_flags[@]}" --no-default-features --features verifier-wasm --release --target wasm32-unknown-unknown -j 4
  mkdir -p "${pkg_verifier_dir}"
  command wasm-bindgen --target web --out-name group_chat_kernel --out-dir "${pkg_verifier_dir}" \
    "${kernel_dir}/target/wasm32-unknown-unknown/release/desk_chat_kernel.wasm"

  # 3. Optional isolated non-demo fault-bundle producer (`pkg-test-harness/`, never loaded by `index.html`).
  if [[ "${build_harness}" == "1" ]]; then
    RUSTC="${rustc_bin}" CARGO_INCREMENTAL=0 command rustup run "${toolchain}" \
      cargo build "${cargo_flags[@]}" --features test-fault-harness --release --target wasm32-unknown-unknown -j 4
    mkdir -p "${pkg_harness_dir}"
    command wasm-bindgen --target web --out-name group_chat_kernel --out-dir "${pkg_harness_dir}" \
      "${kernel_dir}/target/wasm32-unknown-unknown/release/desk_chat_kernel.wasm"
  fi
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
