# Projects and shared tools

Click **Project** above an avatar or press **F7**. The left drawer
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
separate conversation. Changing projects leaves shared history visible.

## Explore files and edit with Jim

Press **F9** to list the latest project attachments. Use **↑** and **↓** to select a file, **r** to refresh and **Enter** to open the selected revision in [Jim](https://github.com/flyingrobots/jim). The editor needs a built Jim checkout at `~/git/jim` or an absolute path in `DESK_JIM_ROOT`. Run `npm ci` and `npm run build` in Jim if its build is missing.

Files owned by a Kitten open read-only. In the explorer, press **f**, enter a new project path and press **Enter** to fork the selected revision. When the prompt supplies the `.ambyte` suffix, enter just the name.

Jim edits one in-memory copy. Press **i** to insert and **Esc** to return to normal mode. **F10** or **Ctrl+S** publishes the draft through Echo against the revision you opened. Jim’s own `:w` cannot publish a Desk revision. A conflicting save keeps the draft open. **F9** returns to the explorer and asks for a second press before discarding changes. Press **F9** again to return to Desk. This integration accepts keyboard input only and does not support bracketed paste.

## Share a tool

[Prepare the local toolchain](#prepare-the-local-toolchain) and [configure both agents](../kittens/README.md). Ask in ordinary chat. For example, try these in separate turns.

```text
@codex Build a reusable tool called focus-time. I have four hours and 75 minutes of meetings. How much time is free? Am I overbooked?
@agy Use focus-time for 90 available minutes and two hours of meetings.
```

_Listing 1. The first agent can write and test a program. The second can run the same release without recompiling._

The first schedule leaves 165 minutes free. The second is 30 minutes over budget. Press **F6** to check which release the agents used.

Desk provides the catalog, a fresh call prefix and the Desk Ambyte skill.
Each agent can request one action per reply. Name a file in your request to
include its current source and comments. Agents can fork, comment, edit their
own files or publish a revision under a fresh release name. Desk saves the
source before compilation so even a rejected program is available to inspect.
Edits leave existing releases unchanged. Direct
`/tool create <name> <goal>` and `/tool use <request>` prompts omit chat history.

The compiler receives the agent’s full Ambyte source under the pinned
`desk.sdk@1` lawpack. The current pure Echo target accepts one intent,
helper functions and typed inputs and results. The SDK provides text, task
pages with coverage, tool references, claims, documents and reports over
supplied data. Pure tools cannot access live Taskalisk, Think, host files
or interactive UI effects. Project file operations use a separate
[`std.files@1` lawpack](../../../sdk/files/lawpack.json). Desk checks the package, verifier report, runtime and
release identity on reuse. Tool verification does not validate an answer.

## Project history and trust

For native attachment snapshots, see the [Project Echo WARP lifecycle](../workspace/README.md#project-echo-warp-lifecycle). Those snapshots have a separate history from the editor transactions below.

The editor and agents use the same [project transaction path](../../../src/node-project.ts).
Desk turns a save into a create or replace operation. A fork names its
source revision and destination. Echo evaluates the compiled file operations.
A replacement requires ownership or an explicit grant. A delegated edit
records the new author and preserves the creator and owner. Comments and
activity use the [project operation](../../../sdk/project.ambyte).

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

Human room posts are also committed as `event.change.room.fact` in the
numbered `tick.json` files. The fact includes normalized prompt text and
mentions. The separate `chat.jsonl` copy can be absent even when the project
event is committed. Excluding the chat log from an archive therefore does not
exclude human prompts from that archive. A stop can prevent a response while
leaving the committed prompt in project history. Parley-vous receipts record
the project commit ID and remain separate from prompt content.

## Prepare the local toolchain

Build Ambyte’s `ambyte-cli` with Rust 1.100.1 and its lockfile.
Use an Echo checkout containing commit `845b53191fa487233b6e99f51af0c02551cdb06b`.
The [installer](../../../scripts/prepare-pure-tools.mjs) takes the provider
from the same commit that Cargo locks for the draft host and native tools.
It builds both native evaluators and checks a create, read, replace and fork
transaction before publishing the kit.

```sh
install -d "${XDG_DATA_HOME:-$HOME/.local/share}/desk"
node scripts/prepare-pure-tools.mjs \
  "${XDG_DATA_HOME:-$HOME/.local/share}/desk/pure-toolchain" \
  /path/to/ambyte /path/to/echo
npm start
```

_Listing 2. Install into a new directory so existing releases retain their original runtimes._

For an upgrade, choose a fresh output directory and set `DESK_PURE_TOOLCHAIN`
to it. Keep the previous kit for releases pinned to its binaries. Select that
kit again to run those releases. See [SDKs and lawpacks](../sdk-and-lawpacks/README.md)
for the optional Studio bundles.

Desk discovers the default folder automatically. Set `DESK_PURE_TOOLCHAIN` to an
absolute path for a different installation. A runtime-only kit can consume
retained tools verified with the same runtime. Authoring also requires the
compiler, provider and built lawpack. Releases live in
`$XDG_STATE_HOME/desk/pure-tools` or `~/.local/state/desk/pure-tools`.

[All Desk guides](../../README.md)
