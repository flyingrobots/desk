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

## Prepare the local toolchain

Use the pinned [Ambyte compiler and Echo runtime revisions](../../../experiments/ambyte-echo/README.md).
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

_Listing 2. Prepare a fresh operator-controlled kit._

The setup command installs both the Desk SDK and the file operations. For
a compatible legacy kit, run `node scripts/prepare-desk-sdk.mjs KIT ECHO_RUST_DEPS`
if it lacks the SDK and `node scripts/prepare-files.mjs KIT ECHO_RUST_DEPS`
if it lacks file operations. Use the kit directory and the matching Echo
`debug/deps` directory for those arguments. See [SDKs and lawpacks](../sdk-and-lawpacks/README.md)
for the optional Studio bundles.

Desk discovers the default folder automatically. Set `DESK_PURE_TOOLCHAIN` to an
absolute path for a different installation. A runtime-only kit can consume
retained tools verified with the same runtime. Authoring also requires the
compiler, provider and built lawpack. Releases live in
`$XDG_STATE_HOME/desk/pure-tools` or `~/.local/state/desk/pure-tools`.

[All Desk guides](../../README.md)
