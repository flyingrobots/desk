set minimum-version := '1.60.0'
set default-list

rune_rev := 'c606c0cb1a8fb2109b02699f285276c30c37e753'

# Open the last live build immediately, without compiling
[group('development')]
run:
    @test -x target/desk-rune && test -f dist/desk-terminal.js || { echo 'Run just dev to build Desk first.' >&2; exit 1; }
    @RUNE_PERF_WARN="${RUNE_PERF_WARN:-0}" ./target/desk-rune

# Build and launch the live Rune window (V switches views)
[arg('verbose', long, value='1', help='Show full Rune warnings and startup timings')]
[group('development')]
dev verbose='0': (build verbose)
    @RUNE_PERF_WARN="${RUNE_PERF_WARN:-{{ verbose }}}" ./target/desk-rune

# Launch the live standalone Bijou terminal without Rune
[group('development')]
tui: wasm audio
    npm run dev:tui

# Open a disposable window without agents or audio
[group('development')]
preview: window
    @RUNE_PERF_WARN="${RUNE_PERF_WARN:-0}" ./target/desk-rune --offline

# Explore the offline Echo room transcript with Left, Right and F4
[group('development')]
chat-replay: window
    @make -C experiments/group-chat-graph-model pkg/group_chat_kernel_bg.wasm
    @test -f experiments/group-chat-graph-model/pkg/group_chat_kernel.js || bash experiments/group-chat-graph-model/build.sh
    @DESK_CHAT_REPLAY=1 RUNE_PERF_WARN=0 ./target/desk-rune --offline

# Check the native toolchain and report optional capture support
[group('development')]
doctor: _tools _check-rune
    @test -x node_modules/.bin/tsc && test -f target/desk-echo/index.cjs || { echo 'Run just setup to prepare Desk' >&2; exit 1; }
    @command -v ffmpeg || echo 'Optional: install FFmpeg for just record'

_tools:
    git --version
    node --version
    npm --version
    cargo --version
    rustup run 1.100.1 rustc --version
    @rustup target list --installed --toolchain 1.100.1 | grep -Fx wasm32-unknown-unknown || { echo 'Install the wasm32-unknown-unknown target for Rust 1.100.1' >&2; exit 1; }
    @test "$(wasm-bindgen --version)" = 'wasm-bindgen 0.2.130' || { echo 'Install wasm-bindgen-cli 0.2.130' >&2; exit 1; }

# Fetch missing Rune sources, reinstall npm dependencies and build Desk
[group('development')]
setup: _tools _fetch-rune _check-rune _install build

_fetch-rune:
    if [ ! -e target/rune ]; then git clone --depth=1 --revision={{ rune_rev }} https://github.com/anomalyco/rune.git target/rune; fi

_install:
    npm ci

_check-rune:
    @test -f target/rune/crates/rune/Cargo.toml || { echo 'Missing Rune sources. Run just setup.' >&2; exit 1; }
    @test "$(git -C target/rune rev-parse HEAD)" = '{{ rune_rev }}' || { echo 'Expected target/rune at {{ rune_rev }}. Existing checkout left intact.' >&2; exit 1; }

# Build the project host, Wasm engines, audio players, TypeScript and the Rune window
[arg('verbose', long, value='1', help='Show full Rune warnings')]
[group('build')]
build verbose='0': _check-rune (project-host verbose) (wasm verbose) (audio verbose) (window verbose)

# Build the native Echo project lifecycle host
[arg('verbose', long, value='1', help='Show Cargo progress')]
[group('build')]
project-host verbose='0':
    @cargo build {{ if verbose == '1' { '' } else { '--quiet' } }} --locked --manifest-path rust/project-host/Cargo.toml

# Compile TypeScript and the checked-in Wesley UI scenes
[arg('verbose', long, value='1', help='Show npm script banners')]
[group('build')]
ui verbose='0':
    @npm {{ if verbose == '1' { '' } else { '--silent' } }} run build:ui

# Rebuild the native window and its Node application
[arg('verbose', long, value='1', help='Show full Rune warnings')]
[group('build')]
window verbose='0': _check-rune (ui verbose)
    @node scripts/build-window.mjs {{ if verbose == '1' { '--verbose' } else { '' } }}

# Build the release synth, ambient player and jam tool
[arg('verbose', long, value='1', help='Show Cargo progress')]
[group('build')]
audio verbose='0':
    @cargo build {{ if verbose == '1' { '' } else { '--quiet' } }} --locked --release --bins --target-dir target

# Rebuild the Desk and Echo Node bindings
[arg('verbose', long, value='1', help='Show Cargo progress and the Echo export count')]
[group('build')]
wasm verbose='0':
    @{{ if verbose == '1' { '' } else { 'CARGO_TERM_QUIET=true' } }} sh scripts/build-wasm.sh
    @{{ if verbose == '1' { '' } else { 'CARGO_TERM_QUIET=true DESK_QUIET_BUILD=1' } }} sh scripts/build-wasm.sh --echo-pilot

# Regenerate the shared scenes from GraphQL
[arg('bijou', long, help='Bijou checkout (defaults to BIJOU_ROOT)')]
[arg('wesley', long, help='Wesley UI checkout (defaults to WUI_ROOT)')]
[group('rendering')]
scenes wesley=env('WUI_ROOT', '') bijou=env('BIJOU_ROOT', ''):
    WUI_ROOT={{ quote(wesley) }} BIJOU_ROOT={{ quote(bijou) }} npm run compile:ui

# Capture the same inspector state in target/bijou.png and target/native.png
[group('rendering')]
compare: _check-rune ui
    node scripts/rune-cargo.mjs run -- --snap target/bijou.png --scene middle
    node scripts/rune-cargo.mjs run -- --snap target/native.png --scene middle-native

# Record the offline cell flip with FFmpeg (see just record --help)
[arg('fps', long, pattern='[1-9][0-9]{0,4}|100000', help='Frames per second')]
[arg('quality', long, pattern='[0-9]|[1-4][0-9]|5[01]', help='H.264 CRF, 0–51. Lower gives higher quality.')]
[arg('name', long, pattern='[A-Za-z0-9][A-Za-z0-9_-]*', help='Write target/NAME.mp4, replacing an existing capture')]
[group('rendering')]
record fps='60' quality='16' name='desk-wave': window
    ./target/desk-rune --script experiments/rune-block/flip.json \
        --video target/{{ name }}.mp4 --duration 11.9 --fps {{ fps }} --crf {{ quality }}

# Check TypeScript and the Rust core without starting Desk
[group('verification')]
check:
    npm run build:ui -- --noEmit
    cargo check --locked --workspace

# Run the application, Rust workspace and Rune suites
[group('verification')]
test: test-ts test-rust test-rune

# Run the Node and window bridge tests
[group('verification')]
test-ts:
    npm test

# Run the Rust workspace tests
[group('verification')]
test-rust:
    cargo test --locked --workspace
    cargo test --locked --manifest-path rust/project-host/Cargo.toml

# Test both native binaries using the window build cache
[group('verification')]
test-rune: _check-rune
    node scripts/rune-cargo.mjs test

# Build Desk and run the main suites plus the Echo and Parley integrations
[group('verification')]
verify: build test
    node --test experiments/echo-draft/pilot.integration.mjs test/parley.integration.mjs
