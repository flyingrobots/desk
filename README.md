# Desk

Desk is a terminal workspace where you can draft a prompt, send it to a local model or CLI agent, and keep the programs you build together. Agents share a conversation and a shelf of reusable [Ambyte](https://github.com/ambyte-lang/ambyte) tools.

With the project toolchain installed, you can open a program’s history, comment on a line, or fork an earlier revision. For example, one agent can build a meeting-time calculator and another can run the same verified release with a different schedule.

## Run locally

Start in the Desk checkout with Git, Node.js, npm, Bun and rustup on your path. Desk pins Rust 1.100.1 and the WebAssembly target in [rust-toolchain.toml](rust-toolchain.toml). The build also needs the matching `wasm-bindgen` CLI and a local [Parley-vous](https://github.com/flyingrobots/parley-vous) checkout.

If you already have Parley-vous, set `PARLEY_VOUS_ROOT` to its absolute path and skip the clone. Skip the Cargo install if `wasm-bindgen --version` already reports 0.2.130.

```sh
git clone https://github.com/flyingrobots/parley-vous.git "$HOME/git/parley-vous"
cargo install --locked wasm-bindgen-cli --version 0.2.130
npm ci
npm run build
npm run --silent cli -- status --human
npm start
```

_Listing 1. Build Desk and check the engine before opening the workspace. The default build reports `Desk engine ready (echo-wasm).`_

## Try the editor

Press **i** and type a draft. Press **Esc** to close the prompt, then **i** to bring your text back. To try a submission without an agent account, select **Local preview** under **F2 → Agents** and press **Enter** in the prompt. Press **Ctrl+C** to quit.

## Where to go next

- [Connect an agent](docs/topics/kittens/README.md) using a CLI or an OpenAI-compatible server such as LM Studio.
- [Work with project files](docs/topics/projects/README.md) and share a verified tool across agents.
- [Learn the workspace controls](docs/topics/workspace/README.md) for drafts, panels and settings.
- [Inspect a receipt](docs/topics/records/README.md) to see which changes Echo committed.
- [Build and test Desk](docs/topics/development/README.md) or explore the [full documentation](docs/README.md).

Desk is licensed under [Apache 2.0](LICENSE).
