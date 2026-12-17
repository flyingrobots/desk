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

The build has two sources of application semantics. The settings and CLI schemas define values and commands. The UI schema defines the view that presents them.

```mermaid
flowchart LR
    Settings["schema/settings.graphql"] --> Core["Wesley"]
    Core --> RustTypes["rust/src/generated/settings.rs"]
    Core --> TSTypes["src/generated/settings.ts"]
    Core -.-> JsonSchema["Wesley JSON Schema for saved config"]
    Settings -->|Shared enums| CLI["Wesley CLI"]
    CLISDL["schema/desk-cli.graphql"] --> CLI
    CLI --> Parser["src/generated/cli/"]
    UISDL["src/ui/workspace.graphql"] --> WUI["Wesley UI"]
    WUI --> IR["src/ui/workspace.scene.ts"]
    IR --> Bijou["src/ui/bijou-workspace.ts"]
```

_Figure 1. Proposed build-time generation. The dashed edge marks the JSON Schema work associated with saved configuration._

The generated models, parser, and scene are inputs to Desk’s runtime. Desk starts from three GraphQL files with distinct jobs.

### File map

Paths are relative to the Desk repository. **New** means proposed by this RFC. **Existing** means the file is already in Desk.

| Starts at | Build step and outputs | Ends at |
| --- | --- | --- |
| `schema/settings.graphql` **New** | Wesley emits `src/generated/settings.ts` and `rust/src/generated/settings.rs`. The SDL defines `DeskSettings`, its appearance and editor groups, and the `DeskTheme` and `CursorVisibility` enums. | Proposed `rust/src/settings.rs` owns defaults and updates. Proposed `src/settings.ts` exposes typed lookup over the latest settings event. |
| `schema/desk-cli.graphql` **New** | Compose the CLI SDL with the enums from `schema/settings.graphql`. Wesley CLI emits `cli.parser.ts`, `cli.types.ts`, `cli.schemas.ts`, and `cli.provenance.json` under proposed `src/generated/cli/`. | Existing `src/main.ts` will call the generated parser before starting Bijou and pass supplied overrides to Rust. |
| `src/ui/workspace.graphql` **Existing** | Wesley UI emits scene IR, which Desk packages in existing `src/ui/workspace.scene.ts`. | Existing `src/ui/bijou-workspace.ts` mounts the text-entry block. The block will read cursor visibility from the settings projection supplied by the terminal app. |

_Table 2. Exact source and destination paths for the first implementation._

Existing `rust/src/wasm.rs` carries settings commands into Rust and events back out. Existing `src/desk-engine.ts` publishes those events to TypeScript subscribers. Existing `src/ui/settings.ts` renders the controls, and `src/desk-app.ts` connects the active settings to the terminal views.

The first slice uses the generated TypeScript CLI parser in the Node host. The Rust settings types are used inside the Wasm engine. A future native CLI can use Wesley CLI’s Rust emitter on the same CLI input, and a future saved JSON config can use Wesley JSON Schema on `schema/settings.graphql`.

## Runtime flow

Rust supplies defaults and owns the validated settings for one Desk instance. When a settings command changes a value, Rust publishes a revisioned settings event through Wasm. The TypeScript bus replays the latest settings to new subscribers, just as the draft channel does today.

App code can request a typed value by group and name, for example `settings.get('appearance', 'theme')` or `settings.get('editor', 'cursorVisibility')`. The TypeScript lookup reads the latest event. Rust code reads the typed settings model directly. TypeScript still owns Normal mode, Insert mode, and the settings drawer’s visibility.

A drawer edit and a CLI override enter through the same command boundary. Rust supplies the effective value that subscribers render or read.

```mermaid
sequenceDiagram
    participant CLI as Generated CLI parser
    participant UI as Bijou settings drawer
    participant Bridge as TypeScript Wasm bridge
    participant Rust as Rust settings handler
    participant Bus as TypeScript settings channel
    alt Startup override
        CLI->>Bridge: Send settings command from parsed flags
    else Live drawer edit
        UI->>Bridge: Send settings command from selected value
    end
    Bridge->>Rust: Dispatch command through Wasm
    Rust->>Rust: Validate and apply change
    opt Effective settings changed
        Rust-->>Bridge: Emit revisioned settings event
        Bridge->>Bus: Publish authoritative values
        Bus-->>UI: Update subscribed view
    end
    Note over Bus,UI: New subscribers receive the latest event
```

_Figure 2. Proposed runtime flow. Commands go into Rust, and revisioned events carry authoritative state back to subscribers._

Use **Desk Charcoal** and a **visible cursor** as the first defaults. Both settings should have visible effects. Theme changes apply to the workspace, editor, and settings drawer. Cursor visibility controls the cursor inside the editor.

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

### Shared glossary

Use these terms when discussing which part of Desk should own a change.

| Term | Meaning in Desk |
| --- | --- |
| Setting | A named preference such as `appearance.theme`. Its effective value is what Desk uses now. |
| Schema | The GraphQL source that declares names, groups, and allowed types. |
| Generated model | Rust or TypeScript types emitted from the settings schema. These describe values that can cross the boundary. |
| Launch override | An explicit CLI value for this run, applied after defaults and any future saved preferences. |
| Command | A request sent into Rust, such as changing the theme. |
| Settings event | Rust’s report of the authoritative settings after a change, with a revision number. |
| Channel | The TypeScript subscription point that distributes events and replays the latest value to new subscribers. |
| Settings projection | The latest settings as seen by the UI. Typed lookup reads this view of Rust’s state. |
| Scene IR | The intermediate UI description produced by Wesley UI. It describes the view and its bindings. |
| Block | A reusable interface element rendered by Bijou, such as Desk’s text-entry editor. |

_Table 3. Shared terms for the settings contract, runtime, and UI._

This vocabulary gives us separate names for the authored contract, the action that changes it at runtime, and the view that displays its result.

### Colophon

Drafted on December 16, 2026 by Codex for human review. The document distinguishes verified generator prototypes from proposed runtime behavior.
