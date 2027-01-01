# Switch between Bijou and native Desk in a Rune window

Desk opens in Rune by default. Keep Node on your PATH. The window title
identifies the live room or the offline preview.

## Join your live room

Read the [profile and history rules](../../README.md#run-locally) before
launch. Desk can query configured model servers at startup. A bid can share
recent conversation with every configured profile. Use the interactive
window on its own. Scripted captures run offline.

```sh
~/git/desk/target/desk-rune
```

From a prepared checkout, use `just run` to open the last build or
`just dev` to rebuild first. `npm start` builds the window if missing.
The native window opens on the title screen. Both views fill the window
as it resizes. On macOS, double-clicking the standard title bar follows
your system setting for that gesture.

Use `V` to switch to the Bijou grid or `F4` while typing.
Both views keep the same session. `npm run tui` opens a separate standalone
terminal session. The older `--live` flag still works.
Press `Enter` to start the workspace, then `i` to compose. `Enter` sends
immediately. `Ctrl+T` toggles automatic submission after a typing pause.
`Ctrl+L` opens chat history. Use `F2` for profiles, voice, music and key
sounds. The available controls depend on the installed audio tools.

The [live session](../../src/desk-terminal.ts) uses Desk's usual Echo draft
engine, Parley history, agents, project, chat log, typing synth, ambient
player, speech and dictation. See [shared chat and speech](../../docs/topics/kittens/README.md#shared-chat-and-speech)
for bidding and interruption. An `@mention` addresses the first reply.
Follow-up bids can still involve other profiles. If the file evaluator is
missing, Settings reports that Kitten sync is unavailable. Ordinary chat
can continue. This window shares the terminal app's current persistence
model, including `chat.jsonl`.

## Try the offline preview

Run `~/git/desk/target/desk-rune --offline` or `npm run preview` from
the checkout. This starts on the grid so you can see the first flip.

1. Press **V** on the title screen or click **Switch to Rune**. Each cell
   turns over to reveal its piece of the native screen. Press **V** again
   while the wave travels to reverse it. With Reduce Motion, the view
   changes immediately.
2. Choose **Enter Desk** or press **Enter**. The workspace keeps the chosen
   view. Switch again with **V**. Try **Compose** or **i** for text entry.
   In the composer, typing `v` inserts the letter. Use `F4` to switch while
   typing, searching or browsing files. Press `Esc` to return.
3. Choose **Project files** or press **F9** (on some Macs, **Fn+F9**).
   Press **g** on the sample file, then **[** to see revision 2.
4. Press **V** to reveal the native inspector. Check the revision and
   commit stay put. Choose **Newer**, then flip back. **Esc** returns
   to the files and another **Esc** returns to the workspace.

[The host](window.mjs) runs Desk's existing application with a Bijou
`SurfacePresenter`. The [Rune window](src/window.rs) draws the full grid and
forwards keyboard, click and resize events to the same session. The host
copies visible glyphs and background runs before Bijou reuses its buffers.
The offline preview uses disposable Echo sessions and a read-only sample
project. Closing the window discards the session. Live agents, audio,
dictation, Jim editing, paste, drag and wheel input are outside this preview.
Studio controls change the displayed mix in silence. An empty chat log
shows **No messages yet**.

![Bijou and native titles above Studio and the chat composer on Metal](preview.jpg)

## Explore the native blocks

| From the workspace | What to look for |
| --- | --- |
| `Ctrl+L` or **Chat** | **Compose** opens the draft above the log. Switch views with `F4` while the cursor is visible. |
| `F2` | Select a setting on the left, then activate it to change its value. |
| `F8` | Adjust **SPACE** with the mixer buttons. The track rows, waveform and mix share the Studio drawer. |
| `F5` | Type `syn` to filter the debug commands. `Esc` dismisses the palette. |
| `Ctrl+K` | Open the commands for the current screen. Covered controls stay inactive until dismissal. |

The title uses the [contour shader](src/contours.wgsl) and a vector outline
from Desk's pinned Space Grotesk font. [Rune draws the stage](src/stage.rs)
from projected triangles and stars. The offline preview reads Geordi's
`fixtures/render-everywhere/assets/stanford-bunny/bun_zipper_res3.ply` under
`~/git/geordi` when available and falls back to Desk's Utah teapot.
Both views use Desk's current pose, lighting inputs and clock. The native
canvas sorts triangles by depth, so edges can differ from the terminal
rasterizer at intersections.

## Standalone block demo

Click **Switch to Rune** or press **V**. Click **Older** or **Newer**, or press
`[` and `]`. Switch back. The file, revision, commit and content key should stay
the same across each switch. The example holds three sample revisions in memory.
Closing the window discards the example.

## Run locally

From Desk's root with the Desk dependencies and Echo pilot already built, put
the pinned [Rune source](https://github.com/anomalyco/rune/tree/c606c0cb1a8fb2109b02699f285276c30c37e753)
in an unused `target/rune` directory. The terminal build is independent
of this checkout.

```sh
git init target/rune
git -C target/rune fetch --depth=1 https://github.com/anomalyco/rune.git c606c0cb1a8fb2109b02699f285276c30c37e753
git -C target/rune switch --detach FETCH_HEAD
npm run build:window
```

This installs the executable at `target/desk-rune`. Use `npm run dev` to
rebuild and start the live window after changing TypeScript or Rust. Use
`npm run spike:rune` for the standalone inspector demo.

For a new Desk checkout, first run `npm ci` and `npm run build:echo-pilot`.
Use `npm run compile:ui` only when changing the GraphQL source. The generated
scene is included. To capture and test the views headlessly, run

```sh
npm run spike:rune -- --snap target/bijou.png --scene middle
npm run spike:rune -- --snap target/native.png --scene middle-native
cargo test --locked --manifest-path experiments/rune-block/Cargo.toml
node --test test/ui-blocks.test.mjs experiments/rune-block/window.test.mjs experiments/rune-block/live.test.mjs
```

The live test uses disposable state and local test agents. It checks
audio requests at the device boundary without playing sound.

With FFmpeg on the path, record the GPU views, a mid-turn reversal and
inspector navigation using Rune's scripted input.

```sh
target/desk-rune --script experiments/rune-block/flip.json \
  --video target/desk-wave.mp4 --duration 11.9 --fps 60 --crf 16
```

You can also use `npm start --` in place of `target/desk-rune`. The application runs in a separate process, so individual frame
numbers can vary between captures.

## Where the switch happens

- [Desk's block tree](../../src/blocks/view.ts) supplies the rectangles,
  labels, graphics and current commands to the [Bijou adapter](../../packages/bijou-rune/README.md).
  [Welcome](../../src/ui/welcome.graphql) and the [launchpad](../../src/ui/launchpad.graphql)
  bind the entry and workspace shortcuts. A switch requests a
  `desk.presentation.v1` write in a disposable Echo draft session. The host verifies the receipt before
  presenting the selected face. The inspector uses its own cursor instead.
- [The Wesley UI block](../../src/ui/inspector.graphql) declares labels, state
  bindings, commands, keys and terminal coordinates. [Desk](../../src/ui/inspector.ts)
  binds the selected revision. Bijou lowers the scene to a surface and a map
  from node IDs to cells.
- [The bridge](bridge.mjs) sends the surface and resolved labels to one Rune
  window. [The renderer](src/main.rs) maps cells to `GridRow`, places hit
  targets at the mapped rectangles, and maps action labels to Rune Kit
  `Button` controls in the native view. Window chrome stays in Rune.
- A human action proposes a cursor change or a presentation switch against
  the last inspector receipt. [The inspector](../../src/node-project.ts)
  verifies the selected path and commits `project.inspect.v1` through the
  in-memory Echo draft pilot before returning the next view. History navigation
  stays on the selected branch. A switch advances the inspector receipt while
  preserving the selected project commit. Neither renderer writes project data.

Desk's regular terminal file list also opens this block with **F9** then **g**
on an existing file. Press **Esc** to return. Switching presentations requires
one of the Rune windows.

The standalone block demo covers one fixed-size text and action block. It uses a synchronous
local request per input with a bounded reply wait. It has no PTY, durable
inspector journal, general Rune compiler target, or live connection to a running
Desk session. A production adapter should move I/O off Rune's UI thread, reuse
unchanged rows, and test focus, resizing and text input before expanding scope.
