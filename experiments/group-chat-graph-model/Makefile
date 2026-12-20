PORT ?= 8787
HOST ?= 127.0.0.1
RUST_TOOLCHAIN ?= 1.100.1
CARGO_FLAGS ?= --locked

WASM_OUT := pkg/group_chat_kernel_bg.wasm
RUST_SOURCES := $(shell find rust-kernel/src rust-kernel/tests -type f -name '*.rs') \
                rust-kernel/Cargo.toml rust-kernel/Cargo.lock

.PHONY: all build vendor run serve test clippy headless traces verify clean

all: build

build: vendor $(WASM_OUT)

vendor: vendor/d3.min.js vendor/gsap.min.js

vendor/d3.min.js vendor/gsap.min.js:
	@if [ ! -f vendor/d3.min.js ] || [ ! -f vendor/gsap.min.js ]; then \
		npm install --no-audit --no-fund; \
		mkdir -p vendor; \
		cp node_modules/d3/dist/d3.min.js vendor/d3.min.js; \
		cp node_modules/gsap/dist/gsap.min.js vendor/gsap.min.js; \
	fi

$(WASM_OUT): $(RUST_SOURCES)
	CARGO_FLAGS="$(CARGO_FLAGS)" RUST_TOOLCHAIN="$(RUST_TOOLCHAIN)" bash ./build.sh

run serve: build
	@printf 'Serving Echo Group Chat Causal Debugger at http://%s:%s/index.html\n' "$(HOST)" "$(PORT)"
	python3 -m http.server "$(PORT)" --bind "$(HOST)"

test:
	rustup run "$(RUST_TOOLCHAIN)" cargo test $(CARGO_FLAGS) --release --manifest-path rust-kernel/Cargo.toml

clippy:
	rustup run "$(RUST_TOOLCHAIN)" cargo clippy $(CARGO_FLAGS) --all-targets --manifest-path rust-kernel/Cargo.toml -- -D warnings

headless:
	rustup run "$(RUST_TOOLCHAIN)" cargo run $(CARGO_FLAGS) --release --manifest-path rust-kernel/Cargo.toml --bin headless -- --human

traces:
	@mkdir -p traces
	rustup run "$(RUST_TOOLCHAIN)" cargo run $(CARGO_FLAGS) --release --manifest-path rust-kernel/Cargo.toml --bin headless -- --all > traces/headless.jsonl

verify: build test traces
	rustup run "$(RUST_TOOLCHAIN)" cargo build $(CARGO_FLAGS) --release --manifest-path rust-kernel/Cargo.toml --bin echo-presentation-verify
	node ./verify-browser.mjs

clean:
	rustup run "$(RUST_TOOLCHAIN)" cargo clean --manifest-path rust-kernel/Cargo.toml
	rm -f pkg/group_chat_kernel_bg.wasm pkg/group_chat_kernel_bg.wasm.d.ts \
	      pkg/group_chat_kernel.js pkg/group_chat_kernel.d.ts pkg/package.json pkg/.gitignore
	rm -f traces/headless.jsonl traces/browser-verification.json traces/manifest.json
	rm -f screenshots/01-refused-reply-provenance.png \
	      screenshots/02-causal-evidence-dag.png \
	      screenshots/02-negative-control-footprint-matrix.png \
	      screenshots/03-worldline-compare-w0-vs-w1.png
	rmdir pkg traces screenshots 2>/dev/null || true
