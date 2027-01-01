PORT ?= 8787
HOST ?= 127.0.0.1
RUST_TOOLCHAIN ?= 1.100.1
CARGO_FLAGS ?= --locked
KERNEL_DIR := ../../rust/chat-kernel

WASM_OUT := pkg/group_chat_kernel_bg.wasm pkg-verifier/group_chat_kernel_bg.wasm
RUST_SOURCES := $(shell find $(KERNEL_DIR)/src $(KERNEL_DIR)/tests -type f -name '*.rs') \
                $(KERNEL_DIR)/Cargo.toml $(KERNEL_DIR)/Cargo.lock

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

pkg/group_chat_kernel_bg.wasm pkg-verifier/group_chat_kernel_bg.wasm: $(RUST_SOURCES)
	CARGO_FLAGS="$(CARGO_FLAGS)" RUST_TOOLCHAIN="$(RUST_TOOLCHAIN)" bash ./build.sh

run serve: build
	@printf 'Serving Echo Group Chat Causal Debugger at http://%s:%s/index.html\n' "$(HOST)" "$(PORT)"
	python3 -m http.server "$(PORT)" --bind "$(HOST)"

test:
	rustup run "$(RUST_TOOLCHAIN)" cargo test $(CARGO_FLAGS) --release --manifest-path $(KERNEL_DIR)/Cargo.toml
	rustup run "$(RUST_TOOLCHAIN)" cargo test $(CARGO_FLAGS) --release --lib --tests --no-default-features --features verifier-wasm --manifest-path $(KERNEL_DIR)/Cargo.toml
	rustup run "$(RUST_TOOLCHAIN)" cargo test $(CARGO_FLAGS) --release --features test-fault-harness --manifest-path $(KERNEL_DIR)/Cargo.toml

clippy:
	rustup run "$(RUST_TOOLCHAIN)" cargo fmt --manifest-path $(KERNEL_DIR)/Cargo.toml --all -- --check
	rustup run "$(RUST_TOOLCHAIN)" cargo clippy $(CARGO_FLAGS) --all-targets --manifest-path $(KERNEL_DIR)/Cargo.toml -- -D warnings
	rustup run "$(RUST_TOOLCHAIN)" cargo clippy $(CARGO_FLAGS) --lib --tests --no-default-features --features verifier-wasm --manifest-path $(KERNEL_DIR)/Cargo.toml -- -D warnings
	rustup run "$(RUST_TOOLCHAIN)" cargo clippy $(CARGO_FLAGS) --all-targets --features test-fault-harness --manifest-path $(KERNEL_DIR)/Cargo.toml -- -D warnings

headless:
	rustup run "$(RUST_TOOLCHAIN)" cargo run $(CARGO_FLAGS) --release --manifest-path $(KERNEL_DIR)/Cargo.toml --bin headless -- --human

traces:
	@mkdir -p traces
	rustup run "$(RUST_TOOLCHAIN)" cargo run $(CARGO_FLAGS) --release --manifest-path $(KERNEL_DIR)/Cargo.toml --bin headless -- --all > traces/headless.jsonl

verify: vendor traces
	@VERIFY_RUN_NONCE="gate-a1-$$(date -u +%Y%m%dT%H%M%SZ)-$$$$"; \
	rm -f traces/verify-run-manifest.json traces/bundles/honest.bundle.cbor \
	      traces/bundles/gate-a-session-1.bundle.cbor \
	      traces/bundles/gate-a-session-1-four-click.bundle.cbor \
	      traces/bundles/honest/bundle.cbor traces/bundles/honest-time-first/bundle.cbor \
	      traces/bundles/lying-permissive/bundle.cbor traces/bundles/truncated/bundle.cbor \
	      traces/bundles/agy-control/bundle.cbor traces/trusted/*.cbor traces/verdicts/*.json; \
	BUILD_TEST_HARNESS=1 CARGO_FLAGS="$(CARGO_FLAGS)" RUST_TOOLCHAIN="$(RUST_TOOLCHAIN)" bash ./build.sh && \
	rustup run "$(RUST_TOOLCHAIN)" cargo build $(CARGO_FLAGS) --release --manifest-path $(KERNEL_DIR)/Cargo.toml --bin echo-presentation-verify && \
	VERIFY_RUN_NONCE="$$VERIFY_RUN_NONCE" node ./verify-browser.mjs && \
	test -s traces/verify-run-manifest.json && \
	test -s traces/bundles/honest.bundle.cbor && \
	test -s traces/bundles/lying-permissive/bundle.cbor && \
	REQUIRE_BROWSER_FIXTURES=1 VERIFY_RUN_NONCE="$$VERIFY_RUN_NONCE" $(MAKE) test

clean:
	rustup run "$(RUST_TOOLCHAIN)" cargo clean --manifest-path $(KERNEL_DIR)/Cargo.toml
	rm -f pkg/group_chat_kernel_bg.wasm pkg/group_chat_kernel_bg.wasm.d.ts \
	      pkg/group_chat_kernel.js pkg/group_chat_kernel.d.ts pkg/package.json pkg/.gitignore
	rm -f pkg-verifier/group_chat_kernel_bg.wasm pkg-verifier/group_chat_kernel_bg.wasm.d.ts \
	      pkg-verifier/group_chat_kernel.js pkg-verifier/group_chat_kernel.d.ts pkg-verifier/package.json pkg-verifier/.gitignore
	rm -f pkg-test-harness/group_chat_kernel_bg.wasm pkg-test-harness/group_chat_kernel_bg.wasm.d.ts \
	      pkg-test-harness/group_chat_kernel.js pkg-test-harness/group_chat_kernel.d.ts pkg-test-harness/package.json pkg-test-harness/.gitignore
	rm -f traces/headless.jsonl traces/*.json traces/trusted/*.cbor traces/bundles/*.cbor \
	      traces/bundles/honest/bundle.cbor traces/bundles/honest-time-first/bundle.cbor \
	      traces/bundles/lying-permissive/bundle.cbor traces/bundles/truncated/bundle.cbor \
	      traces/bundles/agy-control/bundle.cbor traces/verdicts/*.json
	rm -f screenshots/*.png recordings/gate-a1-lying-bridge.webm
	rmdir pkg pkg-verifier pkg-test-harness \
	      traces/bundles/honest traces/bundles/honest-time-first traces/bundles/lying-permissive \
	      traces/bundles/truncated traces/bundles/agy-control traces/bundles traces/trusted traces/verdicts \
	      traces screenshots recordings 2>/dev/null || true
