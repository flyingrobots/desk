<div align="center"><img alt="desk" src="https://github.com/user-attachments/assets/176d6c00-4445-48eb-8476-c3b6c816140a" /></div>

# Desk

Desk is an experimental workspace where you and several AI agents work on a project in one shared conversation. Bring CLI agents, local models, or both. Around here we call them Kittens.

Desk opens in a native Rune window. Press `V` to turn the cells over and see the same session in Bijou. Use `F4` while typing. You can also run Desk entirely in a terminal.

![Desk title in Bijou and Rune, with Studio and chat below](experiments/rune-block/preview.jpg)

Say you ask for a bass line. Halfway through the answer, you add “Wait, leave the first four bars empty.” What happens if the agent ignores the interruption and finishes anyway?

Desk rejects the late reply from the room history, so it is never posted. Both of your messages stay in the room, and the next speaker gets the correction without anyone pasting it into three other terminals. That guard keeps stale replies out of the room history rather than rolling back the local chat log: if an interruption lands while the live runner is already appending a finished reply, the post is still suppressed, though that written line can remain in `chat.jsonl` for later agent context.

The [group chat test](test/group-chat.test.mjs) exercises the floor controller by making an agent ignore cancellation. It checks that the stale answer never enters the room history and that the fresh answer responds to both messages.

## Who gets the floor?

Address a Kitten by profile ID with `@codex`, or ask the whole room. Kittens can bid to speak or pass. Recent speakers take a penalty, and after three consecutive agent turns the room waits for you.

The [floor controller](src/group-chat.ts) gives each round a number called an *epoch*. Sending a new message advances that number. Even if cancellation fails, an answer from the old round can’t take the floor.

That’s a concurrency protocol hiding in a conversation. It decides who can post a reply. Whether a tool can run and whether a project edit can land are separate questions.

## Run locally

Desk is still in *“Works on my machine™”* territory. Build from source with Git, Node.js and npm, and rustup. Cargo fetches the pinned Studio and Echo repositories automatically (you’ll need access to both), and npm installs the published `parley-vous` package.

Install the Rust tools from the root of a Desk checkout.

```sh
rustup toolchain install 1.100.1 --target wasm32-unknown-unknown
rustup run 1.100.1 cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

_Install the pinned compiler, Wasm target and Node binding generator._

Choose one setup path. Both use `npm ci`, which replaces `node_modules`.

- **[Just](docs/topics/development/README.md#use-just)** — Install Just 1.60 or later (`brew install just` on macOS). Run `just setup` to fetch missing Rune sources and build the window, audio players and both Wasm engines. Run `just` to list commands or `just preview` to try Desk offline.
- **npm** — Run `npm ci` and `npm run build`. For the native window, [set up the pinned Rune sources](experiments/rune-block/README.md#run-locally) once. `npm start` builds the window on first launch if needed. The standalone terminal works without the Rune checkout.

**Before starting**, check your active profile file if it exists: Desk reads `DESK_AGENTS_CONFIG` when set, otherwise `$XDG_CONFIG_HOME/desk/agents.json` when `XDG_CONFIG_HOME` is an absolute path, and `~/.config/desk/agents.json` otherwise. Keep only profiles and endpoints you trust with shared chat history in that file:

- Every configured profile joins automatically, and OpenAI-compatible (`openai`) profiles without an explicit `models` list query `GET ${baseUrl}/models` on startup.
- Bidding can send up to the last 15 room messages (including persisted `chat.jsonl` turns) to every configured profile — both on unmentioned prompts and during follow-up bidding after an `@mention`ed reply completes (unless that reply ends with `@earthling` on its own final line).
- Replying turns include recent `chat.jsonl` history (up to 120,000 characters, or the full newest entry if it exceeds that limit on `stdin` and `openai` profiles) and advertise `DESK_CHAT_SEARCH`, which lets a replying agent run up to 2 searches (up to 50 matches each) across the entire `chat.jsonl` log from line 1 to EOF. The history is shared by every project that uses the same log path—one global file by default; set a distinct `DESK_CHAT_LOG` per project to keep histories separate.

Choose a launch command from the repository root.

| Command | Initial view | Session |
| --- | --- | --- |
| `just run` | Native Rune window, last build | Live room with configured agents and media |
| `just dev` | Native Rune window, rebuild before launch | Live room with configured agents and media |
| `npm start` | Native Rune window, build if missing | Live room with configured agents and media |
| `just tui` or `npm run tui` | Standalone Bijou terminal | Live room using the same session code |
| `just preview` or `npm run preview` | Bijou cells inside the Rune window | Disposable offline sample with audio and agent calls disabled |

In the window, switching views preserves the draft, chat and active room. Starting another process opens a separate session.

## Try the editor

Desk boots to an animated contour title screen and waits for **Enter** to open **cosmos**, the workspace.

1. Press `Enter` on the title screen to open cosmos.
2. Press `i` and type a draft.
3. Press `Esc`, then `i` again. Your draft should still be there.
4. Press `Enter`. With no profiles, the submitted text flashes in the workspace. With agents connected, it goes to the room and chat turns are logged to `DESK_CHAT_LOG` when set, otherwise `$XDG_STATE_HOME/desk/chat.jsonl` when `XDG_STATE_HOME` is an absolute path, or `~/.local/state/desk/chat.jsonl`.
5. Press `Ctrl+C` to open the quit confirm, then `Y` or `Enter` to quit.

To try the interruption case without a model, run the [floor tests](test/group-chat.test.mjs) after building.

```sh
node --test test/group-chat.test.mjs
```

## Make something another Kitten can use

[Connect two agents](docs/topics/kittens/README.md) and [prepare the Ambyte toolchain](docs/topics/projects/README.md#prepare-the-local-toolchain). With profiles named `codex` and `agy`, try these prompts one turn at a time.

```text
@codex Build a reusable tool called focus-time. I have four hours and 75 minutes of meetings. How much time is free? Am I overbooked?
```

Once Codex publishes the tool, give the second Kitten a different schedule.

```text
@agy Use focus-time for 90 available minutes and two hours of meetings.
```

The first schedule leaves **165 minutes free**. The second is **30 minutes over budget**. To verify which release `@agy` ran, open the chat log with `Ctrl+L` or click **`[ agy · Project ]`** above `@agy`’s avatar (or check **F5 → Agent Output** or `F7` before pressing `F6`). Press `F6` to inspect retained releases and original authorship on the shared tool shelf; `F6` switches **Agent Output** to `Desk tools`, so check `@agy`’s run first. Desk checks the [Ambyte](https://github.com/ambyte-lang/ambyte) package, verifier report, runtime and release identity on reuse. The two schedules give you a way to check the math yourself.

## Why is there a synthesizer?

Because I’m trying to get the agents to jam together.

Audio playback in [Synth Studio](docs/topics/sdk-and-lawpacks/README.md) requires macOS with `/usr/bin/afplay` and native player binaries built separately from `npm run build` (`cargo build --locked --release --bin desk-ambient --bin desk-synth --bin desk-jam`); looping a saved track by project path also requires the [`std.files`](docs/topics/projects/README.md#prepare-the-local-toolchain) toolchain and an existing `.json` track in the project. Open Synth Studio with `F8` and ask a Kitten to loop a saved track by its project path. Desk reads the revision visible when the turn began. A stopped or failed turn can’t change playback. If you interrupt the bassist, you can hear whether the old groove keeps playing.

Here’s [an experiment I want to build](https://github.com/flyingrobots/desk/issues/142). At bar 16, the drummer drops out. Rewind to that moment, keep the drummer playing this time, and let the rest of the band respond. Keep both performances. Start listening at bar 15.

> You could listen to a counterfactual.

## What can you inspect today?

Desk is an **instrumented studio for deterministic collaboration with nondeterministic participants**. The models can surprise you. You can still check which project revision a change started from and what Desk committed.

Press `Ctrl+P` to open Records. For Echo draft and project commits, [Parley-vous receipts](docs/topics/records/README.md) write `desk.echo.tick@1.0.0` records with commit IDs, state roots and worldline ticks while omitting draft and project text. Those Parley-vous records are distinct from the per-project `tick.json` files under `projects/<project>` on the local pure-tools shelf (which store file attachment data) and from the separate chat log.

Desk’s Echo group-chat graph kernel now lives as a first-class Rust workspace crate at [`rust/chat-kernel/`](rust/chat-kernel/Cargo.toml) (`desk-chat-kernel`), providing both native binaries (`headless`, `echo-presentation-verify`) and WebAssembly targets (`demo-kernel` and isolated `verifier-wasm`). The browser causal debugger and verifier client at [`experiments/group-chat-graph-model/`](experiments/group-chat-graph-model/README.md) compiles directly against `rust/chat-kernel/` so you can inspect floor arbitration, counterfactual forks, and offline WAL bundle verification visually.

## Where to go next

- [Connect an agent](docs/topics/kittens/README.md) via CLI or an OpenAI-compatible server (like LM Studio).
- [Work with project files](docs/topics/projects/README.md) and share verified tools across agents.
- [Learn the workspace controls](docs/topics/workspace/README.md) for drafts, panels, and settings.
- [Inspect a receipt](docs/topics/records/README.md) to see which changes Echo committed.
- [Build and test Desk](docs/topics/development/README.md) or browse the [full documentation](docs/README.md).

---

Desk is licensed under [Apache 2.0](LICENSE).
