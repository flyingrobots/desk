---
title: "RFC 0001: Schema-driven Desk settings"
summary: "Generate one settings contract for Rust and TypeScript and use it from the settings drawer and command line."
type: rfc
status: proposed
visibility: private
created: 2026-12-16T17:17:00-08:00
---

# RFC 0001: Schema-driven Desk settings

**Status: Proposed for review**

Define Desk’s settings in GraphQL and generate the Rust and TypeScript models with Wesley. Rust owns effective values. The terminal UI and command line use the same commands to change them. Start with appearance and editor settings so the design works across more than one part of the app.

## Schema and tools

Keep the settings model and the command-line interface as separate GraphQL inputs to the build. Compose the CLI input with the shared settings enums so a value such as `DeskTheme` has one definition.

| Piece | Responsibility |
| --- | --- |
| Settings GraphQL | Define grouped setting names and value types. Start with `appearance.theme` and `editor.cursorVisibility`. |
| Wesley Rust and TypeScript emitters | Generate the settings models from the same SDL. Check in the generated sources and verify regeneration in development. |
| Wesley CLI | Generate parsers and help for launch options. The Node host uses the TypeScript parser. A Rust host can generate a compatible parser from the same CLI schema when one is needed. |
| Wesley JSON Schema | Emit a machine-readable settings contract from Wesley IR when Desk adds a JSON config file or another untyped consumer. |
| Wesley UI and Bijou | Describe the editor’s view and render the active settings in the terminal. |

_Table 1. Each Wesley target generates an artifact for a specific consumer._

The settings prototype generated Rust and TypeScript models successfully. A separate CLI prototype generated both parsers from one input with matching canonical fingerprints. The JSON Schema role is based on its documented emitter contract and hasn’t been run for Desk.

## Runtime flow

Rust supplies defaults and owns the validated settings for one Desk instance. When a settings command changes a value, Rust publishes a revisioned settings event through Wasm. The TypeScript bus replays the latest settings to new subscribers, just as the draft channel does today.

App code can request a typed value by group and name, for example `settings.get('appearance', 'theme')` or `settings.get('editor', 'cursorVisibility')`. The TypeScript lookup reads the latest event. Rust code reads the typed settings model directly. TypeScript still owns Normal mode, Insert mode, and the settings drawer’s visibility.

Use **Bijou Dark** and a **visible cursor** as the first defaults. Both settings should have visible effects. Theme changes apply to the workspace, editor, and settings drawer. Cursor visibility controls the cursor inside the editor.

## Command line and persistence

Keep launching Desk without arguments. Add a generated `open` command with optional per-session overrides. The proposed invocation is illustrative.

```sh
npm start -- open --theme LIGHT --cursor HIDE
```

_Listing 1. A proposed launch that starts this Desk session in light mode with the editor cursor hidden._

Apply explicit launch options after Rust initializes its defaults and before the first frame. Later drawer edits update the running session. If persistence is approved later, the startup precedence is defaults, saved preferences, then explicit CLI overrides. A saved configuration and a launch override should remain distinguishable so temporary launch options never silently rewrite user preferences.

## Acceptance and approval

Verify that regeneration produces matching Rust and TypeScript models, invalid CLI values fail before the terminal opens, both settings are readable by name, and only changed values publish events. In Rex, check that a launch override affects the first frame and a drawer edit updates the active view without a restart.

The proposed first implementation is the schema, two settings, typed lookup, settings events, and generated session overrides. The decision for review is whether settings should also survive a restart in this first slice. The proposal keeps them session-scoped while the settings contract is still taking shape.

## Appendices

### Colophon

Drafted on December 16, 2026 by Codex for human review. The document distinguishes verified generator prototypes from proposed runtime behavior.
