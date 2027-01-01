# Bijou on Rune

The Desk window pairs a JavaScript surface presenter with a Rust crate.
Try the [Desk window](../../experiments/rune-block/README.md) to see the
same session in cells and native controls. Both packages are private to this
checkout.

## From an application frame to two faces

1. Install `createRunePresenter(output, semanticView)` as the Bijou TUI
   presenter. For each frame, `packSurface` captures background runs and
   graphemes with their column, width, foreground and bold flag. The callback
   adds the current scene and its receipt. Under backpressure the presenter
   keeps the newest complete frame.
2. Pass the application tree through `packBlock(root, bindings)`. Each node
   names a component and can declare a presentation role and a rectangle in
   its parent's cell coordinates. The adapter sends only currently bound
   command IDs. The standalone inspector uses `lowerRuneElements` for a
   single Wesley block with a cell source map.
3. Deserialize `rows` as `Vec<CellRow>`. Call `grid_rows` once per incoming
   frame. Reuse the returned rows for the Rune grid while animating.
4. Keep a `CellTurn` for the mounted view. Pass the selected face from the
   application's readback to `poll` each frame. In `present`, supply the
   grid pitch in logical points, the reduced-motion preference, and two
   closures that build full-size views of that same frame. See
   [Desk's window](../../experiments/rune-block/src/window.rs).

## Add a component

Desk's [application view](../../src/desk-application.ts) mounts the same
[Bijou blocks](../../src/blocks/view.ts) for both presentations. The
terminal calls `view`. The window calls `viewBlocks` once for the surface,
tree and local input bindings. Changing presentations preserves the model.

1. Wrap the painter in `component` with a block name, scale and summary.
   Pass its mount to nested blocks. Keep existing terminal callers working
   with `tui`. The [chat controls](../../src/ui/chat-drawer.ts) show both.
2. Expose visible values through `describe` and child blocks. A button
   binds an ID to Desk input. The window checks the current receipt before
   it dispatches that input. A modal calls `shield()` before adding its
   own controls. Only the external Jim buffer embeds a copied cell surface.
3. Use [BlockRenderer](src/blocks.rs) for controls, text, panels, meters and
   waveforms. Application graphics use the `graphics` callback. Desk uses
   it for [contours, outlines and geometry](../../experiments/rune-block/src/pages.rs).
   Leave editing, selection and side effects in the application.
4. Cover the semantic result, command and terminal surface in
   [block tests](../../test/ui-blocks.test.mjs). Verify focus and stale
   clicks through the [window host](../../experiments/rune-block/window.test.mjs).
   The [preview guide](../../experiments/rune-block/README.md) has the test
   commands and a Metal recording recipe.

## What turns

[The shader](src/cells.wgsl) samples the two live Rune subtrees. Each
fragment belongs to a cell with a fixed delay based on its position. The
cell turns about its horizontal axis, recedes, then comes forward with the
opposite face upright. A full wave takes 960 ms. Pressing the switch key
again reverses the same path. The GPU needs two layers regardless of how
many cells are visible.

The application owns selection and command validation. Only the selected
face is built at rest or with reduced motion. During the wave, both layers
are inert to pointer input. The host can still process the switch key.
Changing pages starts a new settled view. The interpolation clock is for
painting only. It neither writes graph events nor reissues application
commands.
