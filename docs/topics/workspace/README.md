# Workspace controls

Use `npm start` for the live Rune window or `npm run tui` for the standalone terminal. In the window, press `V` to switch presentations without interrupting the session. While typing, searching or browsing files, use `F4` so the editor can accept a literal `v`. For a disposable session with sample data and no audio, use `npm run preview`.

Desk starts on a boot screen, then a rotating title screen. Press **Enter** to open **cosmos**, the workspace with the starfield, kittens, and prompt. `Ctrl+K` opens the command palette from the title screen or cosmos. `Ctrl+C` opens the quit confirm dialog from any of those screens.

## Open cosmos

Desk animates a contour field while loading the engine, agents, speech and meshes. Once the room is ready, the title shows **Enter Desk** in Rune and **Press Enter** in Bijou. Press `Esc` or `Ctrl+C` on the title screen to open a quit prompt; `Y` or Enter quits, and `N`, `Esc`, or `q` returns to the title screen. Press `Ctrl+K` to open **Commands**. After Enter, cosmos keeps the controls on this page.

## Commands

Leave the title open for one minute to see all five backgrounds. Every 12 seconds the backdrop changes, starting with Desk’s contours. The four experimental prints draw on [Light and Sound](https://observablehq.com/@pearmini/light-and-sound) for paired waves, [Inside Out](https://observablehq.com/@xoolive/30-day-map-challenge-2026-day-15-inside-out) for a spiral through an imaginary city, [Variación](https://observablehq.com/@eesur/variacion) for overlapping inks, and [Radial Gradient + Turbulence](https://observablehq.com/d/63c769e0177e52c9) for grainy circles. Rune draws the prints with a shader. Bijou samples them at two colors per cell. Press Enter during any print to continue.

Press `Ctrl+K` to open the Bijou command palette as a modal titled **Commands**. On the title screen it offers **Quit Desk**. In cosmos it offers **Return to title screen** first, then **Quit Desk**. Choose **Return to title screen** to open a confirm dialog; `Y` or Enter leaves cosmos and shows the title screen, and `N`, `Esc`, or `q` stays in cosmos. Enter on the title screen then restores the workspace. Choose **Quit Desk** to open the quit confirm dialog. `Ctrl+P` still toggles Records in cosmos. Press `Esc` to close the palette without running a command. In idle cosmos, `Esc` opens the same return-to-title confirm dialog. If the prompt, a focused panel, an alternate view, or the project drawer is open, `Esc` closes it first.

## Write a draft

Press **i** to open the prompt. Use **Shift+Enter** for a new line or **Ctrl+O** if your terminal sends the same key for both Enter combinations. Press **Esc** to keep the draft and return to the workspace. **Enter** submits your message to the group chat room.

The composer starts three rows tall and grows to six editable rows with padding above and below.

## Settings and appearance

Press `F2` to slide open Settings from the left. Cycle **Cursor Appearance** options. Set the blink rate from 0 (solid) to 1 (fastest), choose bar, box or underscore, and pick alpha ease-in or ease-out. Press `F2` or `Esc` to close settings. Toggle the workspace FPS meter with `~` or **Display → FPS meter** in Settings. Use `Ctrl+C` to open the quit confirm dialog.

Press `F5` to open the debug command palette. Choose **Theme Playground** to browse the active theme’s colors and token names. Scroll with the arrow keys or Page Up and Page Down. Press `Esc` to return to the workspace.

Under **Torus Knot** in Settings, use `↑`/`↓` to pick a control and `←`/`→` to adjust it. Distance moves the knot closer or farther away. Yaw, pitch and tilt set the orientation relative to the idle motion. Mesh color sets the base tint, light color affects the highlights, and glow color tints the breathing rim and halo.

## Panels and records

Press `Tab` to move focus to the previous open view and `Shift+Tab` to cycle the other way. This preserves open panels and drafts. Opening a panel gives it keyboard focus.

Use **F6** for the tool shelf, **F7** for the [project drawer](../projects/README.md), **F8** for [Synth Studio](../sdk-and-lawpacks/README.md#playback), and **F9** for the project file editor (`Files`). Press `Ctrl+L` (or click `▴ Chat` on the bottom bar) to toggle the scrollable Chat log drawer.

Press `Ctrl+P` to toggle the Parley-vous Records panel next to the workspace. You can also open it from the debug palette. Click a card to select it, or move the selection with `J`/`K`, Up/Down, or Page Up/Page Down. The mouse wheel scrolls the viewport while preserving the selected card. Use `H`/`L` or Left/Right to pan across the selected payload. Press `Enter` to expand the selected record into a scrollable JSON view. Press `Esc` to return to the list at the same position, or press it again to close the panel. Opening and closing this panel only changes its visibility. Desk records history throughout the session. Desk reads up to 512 KiB of recent history and keeps up to 256 records in the panel.

See [receipts and history](../records/README.md) for the data behind the Records panel.

## Project Echo WARP lifecycle

Build the native bridge with `npm run build:project-host` from the repository root. The normal npm build and test commands also build it. Desk selects the newest debug or release binary in `CARGO_TARGET_DIR` (default `rust/project-host/target`). To pin a specific build, set `DESK_PROJECT_HOST_BIN` to its absolute path.

Desk’s `Project` runtime binds agent-produced WARP attachments directly to Echo’s authoritative worldline WAL through the native `desk-project-host` bridge (`rust/project-host/`), with zero standalone `warp-receipts.jsonl` sidecar.

- **Explicit lifecycle states (`unopened | ready | refused`):** Call `open()` to open and cryptographically verify Echo’s filesystem WAL (`.echo-warp-wal/`) before invoking `attachWarpRevision()`, `readWarpProjection()`, or read-only `echo.warp@1` / `echo.warp.atom@1` lawpack reads. Pre-open calls fail closed with `NotReady` instead of returning an empty tick-0 view.
- **Corruption invalidation:** If `open()`, `verify()`, or any subsequent read or write detects corrupted Echo WAL or provenance history, the `Project` transitions to `refused`, clears all cached projection state, and blocks both reads and writes until explicit `recover()` succeeds against valid Echo history.
- **Exclusive writer-head ownership:** Echo’s filesystem WAL holds an exclusive OS writer lease per project root. Competing handles or processes fail closed with `WriterHeadBusy` rather than interleaving conflicting commits.
- **Teardown.** Always `await project.close()` in a `finally` block, including after an unsuccessful operation. The child process keeps Node running and holds the writer lease while ready. Closing a refused handle leaves it refused.
- **Recovery.** Stop writers and preserve the damaged directory for diagnosis. Restore the complete `.echo-warp-wal/` from a verified backup containing the latest acknowledged commit. Keep the segments, writer epochs and `desk-verified-floor` together. The floor holds only the last verified tick and commit hash and cannot reconstruct the history. A missing or older commit fails verification. Do not truncate a segment to silence an error. After restoring the files, call `await project.recover()`, confirm the expected tick and state root, and close the handle. For an unexpected host exit with intact storage, try verified recovery directly.
- **Separate stores.** `attachWarpRevision()` writes the native Echo WAL. The existing PureTools path still uses `std.files@1` and numbered `<root>/<n>/tick.json` files. Neither store automatically mirrors the other. To publish a snapshot explicitly, pass `warpAttachmentRequestForFile(file)` to `attachWarpRevision()` after opening the project. Back up both stores.
- **Compatibility:** Existing `std.files@1` workflows (`read()`, `transact()`, `change()`) remain non-breaking while healthy and fail closed if the handle enters `refused`.

## Colophon

Updated the native build, storage and recovery instructions on 2027-01-01. Agent-updated documentation; pending human editorial review.

[All Desk guides](../../README.md)
