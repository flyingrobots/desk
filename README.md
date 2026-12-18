# Desk

Desk is a terminal workspace for working with agents. Its initial screen
opens to a workspace with a slowly moving starfield.

The TypeScript UI uses Bijou. A Rust library compiled to WebAssembly owns
the application state. The terminal keeps cursor position and layout local.

## Run locally

Use Node.js, npm, Bun, a local Parley-vous checkout, rustup, and `wasm-bindgen` CLI 0.2.130 on your PATH.
The project’s Rust toolchain file selects the compiler and WebAssembly target.

```sh
npm ci
npm run build
npm start
```

For TypeScript development, run `npm run dev` after the initial build. Run
`npm run build:wasm` again when the Rust source changes.

Press `i` to slide open the `::` prompt. Press `Enter` to submit it through Rust and briefly display it with one cell of padding in the starfield. Use `Shift+Enter` for a new line, or `Ctrl+O` in terminals that send the same key for both Enter combinations. The composer opens three rows tall, with a blank row above and below the text. It grows to show up to six editable rows, plus the padding. Press `Esc` to close it and retain the draft.

Press `F2` to slide open Settings from the left. Cycle **Cursor Appearance** options. Set the blink rate from 0 (solid) to 1 (fastest), choose bar, box or underscore, and pick alpha ease-in or ease-out. Press `F2` or `Esc` to close settings. Toggle the workspace FPS meter with `~` or **Display → FPS meter** in Settings. Use `Ctrl+C` to quit.

Press `F5` to open the debug command palette. Choose **Theme Playground** to browse the active theme’s colors and token names. Scroll with the arrow keys or Page Up and Page Down. Press `Esc` to return to the workspace.

Under **Torus Knot** in Settings, use `↑`/`↓` to pick a control and `←`/`→` to adjust it. Distance moves the knot closer or farther away. Yaw, pitch and tilt set the orientation relative to the idle motion. Mesh color sets the base tint, light color affects the highlights, and glow color tints the breathing rim and halo.

Press `Tab` to move focus to the previous open view and `Shift+Tab` to cycle the other way. This preserves open panels and drafts. Opening a panel gives it keyboard focus.

Press `Ctrl+P` to toggle the Parley-vous Records panel next to the workspace. You can also open it from the debug palette. Click a card to select it, or move the selection with `J`/`K`, Up/Down, or Page Up/Page Down. The mouse wheel scrolls the viewport while preserving the selected card. Use `H`/`L` or Left/Right to pan across the selected payload. Press `Enter` to expand the selected record into a scrollable JSON view. Press `Esc` to return to the list at the same position, or press it again to close the panel. Opening and closing this panel only changes its visibility. Desk records history throughout the session. Desk reads up to 512 KiB of recent history and keeps up to 256 records in the panel.

The [Echo draft pilot](experiments/echo-draft/README.md) runs the editor against a pinned Echo host through Node/Wasm.

## Agent profiles

Add profiles to `$XDG_CONFIG_HOME/desk/agents.json` (default `~/.config/desk/agents.json`) and restart Desk. Set `DESK_AGENTS_CONFIG` to read a different file. For a CLI profile, set the executable and arguments. Desk starts a process in its working directory for each prompt. It passes the prompt on stdin by default, or as a single final argument when `input` is `"argument"`.

For an OpenAI-compatible server such as LM Studio, set `transport` to `"openai"`. Desk streams replies over HTTP. The default base URL is `http://127.0.0.1:1234/v1`. Choose a server you trust with the prompt and shared chat history. See [Kitten profiles](docs/topics/kittens/README.md) for model and appearance settings.

```json
{
  "agents": [
    { "id": "codex", "command": "codex", "args": ["exec", "-"] },
    { "id": "claude", "command": "claude", "args": ["--print"] },
    { "id": "echo", "command": "cat" }
  ]
}
```

_Listing 1. Example profiles for locally installed Codex and Claude CLIs, plus a local echo profile._

Choose a default under **F2 → Agents**. To override it for one prompt, start with the profile ID, such as `@codex Explain this test`. **Local preview** keeps ordinary prompts inside Desk. Agent Output streams the current run’s output. Press `Ctrl+X` to stop the current agent and speech and clear queued turns. Reopen process output from **F5 → Agent Output**. Pasting multiline text adds it to the editor as one draft. Press Enter when you want to send it. Desk runs one prompt at a time and keeps the most recent output in memory.

## Projects and shared tools

Click **Project** above either avatar or press **F7**. The left drawer
shows that agent’s live output, tool progress and receipts. Choose **Files**
to inspect any revision. Click a numbered line to comment or choose **Fork**
and enter a new name. Press Enter to save or Esc to cancel. The drawer offers **Edit** when the
local human owns the file. Fork a revision to create a copy you own.
The author shown beside a revision is the person or agent who wrote it.
Comments stay on their original revision.

The default project is `desk`. Set `DESK_PROJECT=planning` before launching
to select or start another project. Project names start with a lowercase
letter and use up to 32 lowercase letters, digits and hyphens. The tool
shelf and chat log are shared across projects. Use `DESK_CHAT_LOG` for a
separate conversation. Project names provide organization, not isolation.

Ask in ordinary chat. For example, try these in separate turns.

```text
@codex Build a reusable tool called focus-time. I have four hours and 75 minutes of meetings. How much time is free? Am I overbooked?
@agy Use focus-time for 90 available minutes and two hours of meetings.
```

_Listing 2. The first agent can write and test a program. The second can run the same release without recompiling._

Desk provides the catalog, a fresh call prefix and the Desk Ambyte skill.
Each agent can request one action per reply. Name a file in your request to
include its current source and comments. Agents can fork, comment, edit their
own files or publish a revision under a fresh release name. Desk saves the
source before compilation so even a rejected program is available to inspect.
Edits leave existing releases unchanged. **F6** opens the shelf. Direct
`/tool create <name> <goal>` and `/tool use <request>` prompts omit chat history.

The compiler receives the agent’s full Ambyte source under the pinned
`desk.sdk@1` lawpack. The current pure Echo target accepts one intent,
helper functions and typed inputs and results. The SDK provides text, task
pages with coverage, tool references, claims, documents and reports over
supplied data. Pure tools cannot access live Taskalisk, Think, host files
or interactive UI effects. Project file operations use a separate
[`std.files@1` lawpack](sdk/files/lawpack.json). Desk checks the package, verifier report, runtime and
release identity on reuse. Tool verification does not validate an answer.

### Project history and trust

The editor and agents use the same [project transaction path](src/node-project.ts).
Desk turns a save into a create or replace operation. A fork names its
source revision and destination. Echo evaluates the compiled file operations.
A replacement requires ownership or an explicit grant. A delegated edit
records the new author and preserves the creator and owner. Comments and
activity use the [project operation](sdk/project.ambyte).

Desk commits the event through Echo’s trusted text host and checks the
receipt and readback before publishing a numbered directory under
`projects/<project>` in the shelf. Its `tick.json` contains the event,
including attachment data for file writes. On restart, Desk replays the
events, checks the receipts and restores each revision. Only legacy ticks
require separate `.ambyte` source copies. Each segment of 128 events links
to its predecessor by commit ID.

The project records turn and response digests, source revisions, comments,
verification, run requests and results. Live terminal chunks, drawer motion
and audio are local views. The text host commits event records. It does not
atomically transact with the filesystem or run the compiler. The application
trusts the installed tools, local storage and configured profiles. Profile
IDs enforce Desk’s editing rules within the application. Processes with
direct filesystem access can bypass them. The ticks do not authenticate
invocations or independently attest to host behavior.

### Prepare the local toolchain

Use the pinned [Ambyte compiler and Echo runtime revisions](experiments/ambyte-echo/README.md).
Build Ambyte with its locked `amblicit-cli` package. Build `warp-core` from
the pinned Echo checkout with `--locked --features trusted_runtime`, using
a clean Cargo target directory. Use the same Rust compiler to build the Desk
native evaluator. The setup command installs a compatible provider and built
lawpack alongside the compiler and evaluator in an operator-controlled folder.

```sh
install -d "${XDG_DATA_HOME:-$HOME/.local/share}/desk"
node scripts/prepare-pure-tools.mjs \
  "${XDG_DATA_HOME:-$HOME/.local/share}/desk/pure-toolchain" \
  /path/to/amblicit /path/to/echo /path/to/echo-target/debug/deps
npm start
```

_Listing 3. Prepare a fresh operator-controlled kit._

The setup command installs both the Desk SDK and the file operations. For
a compatible legacy kit, run `node scripts/prepare-desk-sdk.mjs KIT ECHO_RUST_DEPS`
if it lacks the SDK and `node scripts/prepare-files.mjs KIT ECHO_RUST_DEPS`
if it lacks file operations. Use the kit directory and the matching Echo
`debug/deps` directory for those arguments. See [SDKs and lawpacks](docs/topics/sdk-and-lawpacks/README.md)
for the optional Studio bundles.

Desk discovers the default folder automatically. Set `DESK_PURE_TOOLCHAIN` to an
absolute path for a different installation. A runtime-only kit can consume
retained tools verified with the same runtime. Authoring also requires the
compiler, provider and built lawpack. Releases live in
`$XDG_STATE_HOME/desk/pure-tools` or `~/.local/state/desk/pure-tools`.

## Shared chat and speech

Codex and Agy alternate on unaddressed prompts when both are configured and one is selected. Only one speaks by default. A speaker can request a necessary handoff by putting the other agent’s handle alone on the last line. Address one with `@codex`, `@agy`, or its name followed by a comma. Use `@both` for two replies in sequence. The second agent sees the first reply and can respond to it. Press Enter during work or speech to send your message to the queue. Desk submits queued messages in order after the current exchange.

Desk saves the original prompt and completed reply in `$XDG_STATE_HOME/desk/chat.jsonl` (default `~/.local/state/desk/chat.jsonl`). Use `DESK_CHAT_LOG` to select a different file. Desk includes the previous 15 messages from this log in the next agent request, even when you switch agents or restart Desk.

Desk reads completed replies aloud using a local speech process. Desk prefers Kokoro when it is installed and otherwise uses the available system voice. Kokoro gives Codex and `agy` separate voices with a light echo. Use **F2 → Display → Read agent replies** to switch engines or turn speech off for the session. Kokoro starts warming up when Desk opens. It synthesizes the reply in sentence-sized chunks, and Desk plays each chunk while the next is prepared. Subtitles begin with speech, advance automatically, and fade after playback. **Download Kokoro** installs and prepares the standalone local engine when `uv` and an audio player are available.

## Parley-vous command-line output

The normal build bundles the Parley-vous writer from the local checkout with Bun. The build uses `~/git/parley-vous` by default. Set `PARLEY_VOUS_ROOT` to select a different checkout. The integration was verified with Parley-vous at `7007ee0f`.

```sh
npm run build:parley
npm run --silent cli -- status
npm run --silent cli -- status --help
npm run --silent cli -- --schema
```

Desk opens a shared history stream whenever it starts, including `npm start`,
`npm run dev` and the CLI. It creates `$XDG_STATE_HOME/parley-vous/history`
or `~/.local/state/parley-vous/history` on first use. An absolute directory
in `PARLEY_VOUS_HISTORY` relocates the stream. Values like `off` select
the default directory. The writer applies Parley-vous retention.

The workspace records new Echo draft and project commits in both the live
receipt under `.parley-vous/receipts/` and shared history. Each
[`desk.echo.tick@1.0.0`](schemas/desk.echo.tick.v1.json) record carries the
commit ID, state roots, basis digests, worldline ticks and byte counts.
Draft and project text stay out of these records. Replaying a project or
recovering a missed notification does not publish duplicate ticks.

The editor starts fresh Echo sessions as each edit budget fills. Tick
numbers are session-local. Drafts larger than 256 KiB stay editable locally.
Recording resumes with the next nonempty edit that fits the budget.

The status command checks engine initialization. Its JSON Lines output
points to the receipt and history segment. Pass `--human` for prose.

Run `npm run test:parley` after building both the writer and the standard Desk engine. The tests also exercise Echo when its Wasm build is present, including a live terminal run when Expect is available.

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

## Commands and events

TypeScript pushes the text-entry layer onto Bijou’s input stack when the
editor opens and removes it when the editor closes. View selection and cursor
movement stay in the terminal UI.

A draft edit sends a `draft.replace` command through Wasm to Rust. Rust queues
a revisioned event, and the TypeScript bridge publishes it on the draft channel.
The terminal subscribes to that channel and renders the authoritative text.
New subscribers receive the latest event immediately, including the initial
empty draft at revision zero.
