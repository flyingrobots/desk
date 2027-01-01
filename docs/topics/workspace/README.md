# Workspace controls

Use `npm start` for the live Rune window or `npm run tui` for the standalone terminal. In the window, press `V` to switch presentations without interrupting the session. While typing, searching or browsing files, use `F4` so the editor can accept a literal `v`. For a disposable session with sample data and no audio, use `npm run preview`.

Desk starts on a boot screen, then an animated contour title screen. Press **Enter** to open **cosmos**, the workspace with the starfield, kittens, and prompt. `Ctrl+K` opens the command palette from the title screen or cosmos. `Ctrl+C` opens the quit confirm dialog from any of those screens.

## Open cosmos

Desk animates a contour field while loading the engine, agents, speech and meshes. Once the room is ready, the title shows **Enter Desk** in Rune and **Press Enter** in Bijou. Press `Esc` or `Ctrl+C` on the title screen to open a quit prompt; `Y` or Enter quits, and `N`, `Esc`, or `q` returns to the title screen. Press `Ctrl+K` to open **Commands**. After Enter, cosmos keeps the controls on this page.

## Commands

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

## Colophon

Updated for group-chat workspace controls and drawer shortcuts on 2026-12-20. Agent-updated documentation; pending human editorial review.

[All Desk guides](../../README.md)
