---
title: "RFC 0001: Schema-driven Desk settings"
summary: "Author each setting once and project it into Rust, TypeScript, the CLI, and the workspace."
type: rfc
status: accepted
visibility: private
created: 2026-12-16T17:17:00-08:00
---

# RFC 0001: Schema-driven Desk settings

**Accepted in part.** The [F2 settings decision](adr-desk-settings-echo-boundary.md) governs ownership, the canonical schema, startup precedence and persistence. It supersedes the original two-setting scope and session-only proposal. The diagrams, flags and generator layout below remain illustrative.

Give Desk one authored GraphQL file, `schema/desk.graphql`. Inside it, each setting has one canonical field. The CLI exposes that field, the workspace displays or applies it, and Rust owns its effective value. Theme and cursor visibility are the first two examples.

```mermaid
flowchart TD
    subgraph GraphQL["1. GraphQL · single authored source"]
        Source["schema/desk.graphql<br/>One declaration for appearance.theme"]
    end

    subgraph Compilers["2. Wesley · compile and generate"]
        Project["Desk build adapter<br/>Projects the shared graph into compiler inputs"]
        Models["Wesley Rust and TypeScript emitters"]
        CLI["Wesley CLI"]
        WUI["Wesley UI"]
        Project --> Models
        Project --> CLI
        Project --> WUI
    end

    subgraph Frontend["3. TypeScript interface · CLI and UI"]
        Types["Generated settings types"]
        Parser["Generated CLI parser"]
        Scene["Generated Scene IR"]
        Interface["Desk host and Bijou views"]
        Bridge["Wasm bridge and settings channel"]
        Types --> Interface
        Parser --> Interface
        Scene --> Interface
        Interface -->|Commands| Bridge
        Bridge -->|Effective values| Interface
    end

    subgraph Engine["4. Rust · application state"]
        Handler["Settings command handler"]
        State["Effective settings"]
        RustTypes["Generated Rust settings types"]
        Handler --> State
        RustTypes --> State
    end

    Source --> Project
    Models --> Types
    CLI --> Parser
    WUI --> Scene
    Models --> RustTypes
    Bridge -->|Dispatch command| Handler
    State -->|Publish settings event| Bridge
```

_Figure 1. Desk’s four layers from top to bottom. Every generated artifact starts at the same GraphQL source. At runtime, commands flow into Rust and settings events flow back to TypeScript._


## Start at the setting

`AppearanceSettings.theme` is the field in GraphQL. `appearance.theme` is the path through `DeskSettings` that Desk uses to refer to that field. The field owns its type, default, and CLI exposure. A workspace control references the path, and a command carries the path or its generated typed equivalent. A second view can bind to the same path.

```graphql
enum DeskTheme {
  CHARCOAL
  PORCELAIN
}

type AppearanceSettings {
  theme: DeskTheme! @deskSetting(defaultValue: "CHARCOAL", flag: "--theme")
}
```

_Listing 1. Illustrative Desk SDL. The proposed Desk directive records the default and CLI flag on the canonical field. The projection step checks that the default belongs to the field’s declared enum._

The relationship diagram follows that exact field into its consumers. The workspace can also contain UI-specific bindings, such as the editable draft, whose data comes from a different channel.

```mermaid
erDiagram
    DESK_SETTINGS ||--|| APPEARANCE_SETTINGS : contains
    DESK_SETTINGS ||--|| EDITOR_SETTINGS : contains
    APPEARANCE_SETTINGS ||--|| THEME_FIELD : defines
    EDITOR_SETTINGS ||--|| CURSOR_FIELD : defines
    THEME_FIELD ||--|| THEME_FLAG : exposes
    THEME_FIELD ||--o{ THEME_BINDING : supplies
    CURSOR_FIELD ||--|| CURSOR_FLAG : exposes
    CURSOR_FIELD ||--o{ CURSOR_BINDING : supplies
```

_Figure 2. Each setting field supplies its CLI flag and any workspace bindings. Extra views can bind to it by path._

## Build from one GraphQL file

One authored SDL file can describe the settings, CLI, and workspace as a single graph. Each existing tool still needs input in the dialect it accepts. A small Desk projection step will verify field references and produce those inputs. This is a proposed compatibility boundary to prove before implementation. The prototypes to date generated the settings models and CLI parsers from separate inputs, and the current workspace already compiles through Wesley UI.

```mermaid
flowchart LR
    Source["schema/desk.graphql"] --> Project["scripts/compile-desk-schema.mjs"]
    Project --> Models["target/desk-schema/settings.graphql"]
    Project --> CLI["target/desk-schema/cli.graphql"]
    Project --> UI["target/desk-schema/workspace.graphql"]
    Models --> Wesley["Wesley emit"]
    Wesley --> Rust["rust/src/generated/settings.rs"]
    Wesley --> TypeScript["src/generated/settings.ts"]
    CLI --> WesleyCLI["Wesley CLI"]
    WesleyCLI --> Parser["src/generated/cli/"]
    UI --> WUI["Wesley UI"]
    WUI --> Scene["src/ui/workspace.scene.ts"]
    Models -.-> JSON["Wesley JSON Schema when persistence lands"]
```

_Figure 3. One authored GraphQL file feeds three generated compiler inputs. Settings, commands, and presentation share field identities._

The file map shows where the work begins and where the output is consumed. Paths are relative to the Desk repo.

| Path | Role |
| --- | --- |
| `schema/desk.graphql` | Proposed authored source. Includes `DeskSettings`, setting metadata, CLI command names, and the workspace and its bindings. The existing `src/ui/workspace.graphql` moves here during migration. |
| `scripts/compile-desk-schema.mjs` | Proposed build adapter. Validates unique flag names, setting paths, and defaults, then projects the three compiler inputs under `target/desk-schema/`. |
| `rust/src/generated/settings.rs` | Generated by Wesley. Proposed `rust/src/settings.rs` uses these types for defaults and updates. |
| `src/generated/settings.ts` | Generated by Wesley. Proposed `src/settings.ts` uses these types for lookup over the settings channel. |
| `src/generated/cli/` | Generated by Wesley CLI. `cli.parser.ts`, `cli.types.ts`, `cli.schemas.ts`, and `cli.provenance.json` support parsing before existing `src/main.ts` starts Bijou. |
| `src/ui/workspace.scene.ts` | Generated scene from Wesley UI. Existing `src/ui/bijou-workspace.ts` renders it and supplies effective settings to blocks. |

_Table 1. Proposed and existing paths for the first implementation._

Existing `rust/src/wasm.rs` moves commands and events across the Wasm boundary. Existing `src/desk-engine.ts` publishes events, `src/ui/settings.ts` renders the controls, and `src/desk-app.ts` connects the active settings to terminal views. The first slice runs the generated TypeScript CLI parser in Node. A future native CLI can project the same command definitions to the Wesley CLI Rust emitter.

## Follow a setting at runtime

A launch flag and a drawer choice both request a settings change. Rust commits the mutation to the settings model. [RFC 0004](0004-model-observation-and-projections.md#5-publish-one-committed-change-at-a-time) is normative for observation. **The mutation determines the unit of atomicity. The subscription determines the scope of visibility.**

Observation produces one logical change set per committed mutation. A subscription to `/settings/desk/appearance/theme` selects theme, while `/settings/desk` selects the instance’s changed fields. Observation unions overlapping selectors and filters before admitting the result to that subscriber’s delivery queue or serializing it for an adapter. Each matching subscription gets at most one change set with the original commit attribution. Empty matches send nothing.

TypeScript applies all selected fields together to its read-only projection, which answers lookups such as `settings.get('appearance', 'theme')`. A failed delivery invalidates only the affected subscriptions when their scope is known. Recovery reads a fresh snapshot and resumes observation without re-executing the mutation.

```mermaid
sequenceDiagram
    participant CLI as Generated CLI parser
    participant UI as Settings drawer
    participant Bridge as TypeScript Wasm bridge
    participant Rust as Rust settings handler
    participant Bus as TypeScript settings channel
    alt Launch with a theme override
        CLI->>Bridge: Set appearance.theme to PORCELAIN
    else Change theme in the drawer
        UI->>Bridge: Set appearance.theme to PORCELAIN
    end
    Bridge->>Rust: Dispatch settings command
    Rust->>Rust: Validate field and value
    opt Effective settings changed
        Rust-->>Bridge: Emit one committed change set
        Bridge->>Bus: Deliver filtered change set
        Bus-->>UI: Apply selected fields atomically
    end
    Note over Bus,UI: New subscribers receive the latest settings
```

_Figure 4. The same theme setting travels through the same command handler from either entry point._

The status of the settings store describes when Rust accepts an update. Desk’s Normal and Insert views are TypeScript presentation state and can switch independently of a setting change.

```mermaid
stateDiagram-v2
    [*] --> Effective: Load defaults at startup
    Effective --> Validating: Settings command
    Validating --> Effective: Reject invalid value
    Validating --> Effective: Value is already effective
    Validating --> Publishing: Commit revised settings
    Publishing --> Effective: Emit settings event
```

_Figure 5. Rust’s settings lifecycle. An invalid or repeated command leaves the effective settings and revision in place._

For callers, the generated types connect the setting name and its allowed value to application code. The following class diagram describes responsibilities rather than requiring TypeScript classes.

```mermaid
classDiagram
    class DeskSettings {
        appearance
        editor
    }
    class SettingsCommand {
        settingPath
        requestedValue
    }
    class SettingsChangeSet {
        model
        instanceId
        selectedFields
        commitAttribution
        revision
    }
    class SettingsProjection {
        get(group, key)
        subscribe(handler)
    }
    SettingsCommand --> DeskSettings : updates through Rust
    SettingsChangeSet --> DeskSettings : reports change to
    SettingsProjection --> SettingsChangeSet : applies
```

_Figure 6. The generated settings model is the value contract shared by the command handler and the TypeScript projection._

## Use cases and persistence

The first slice gives the same preference three entry points. A person can set it at launch, change it from the settings drawer, or let Desk use its default. App code reads the resulting value through typed lookup.

```mermaid
flowchart LR
    Person["Desk user"] --> Launch(["Launch with overrides"])
    Person --> Drawer(["Change a running session"])
    Launch --> Flags["Generated CLI parser"]
    Drawer --> Controls["Bijou settings controls"]
    Flags --> Command["Shared settings command"]
    Controls --> Command
    Command --> Effective["Effective settings"]
    App["Desk app code"] --> Read(["Look up a setting"])
    Read --> Effective
```

_Figure 7. The user’s launch and drawer use cases converge on one command, and app code reads the resulting value._

Keep launching Desk without arguments. Use Desk Charcoal and a visible cursor as defaults. Explicit flags change the running session and apply before the first frame. The proposed syntax is illustrative.

```sh
npm start -- open --theme PORCELAIN --cursor HIDE
```

_Listing 2. Proposed launch options for a light session with the editor cursor hidden._

Saved participant preferences survive restart. Explicit launch flags override saved values for the session only. See the [startup rules](adr-desk-settings-echo-boundary.md#what-survives-restart) for scope and recovery.

## Acceptance and approval

The decision covers the single authored SDL and the full F2 inventory. Verify that every CLI flag and UI binding resolves to its canonical field, generation is repeatable, invalid CLI values fail before opening the terminal, and the effective value reaches the first frame and updates after a drawer edit.

```mermaid
requirementDiagram
    requirement shared_field {
        id: "DESK-SET-1"
        text: "One authored field supplies all consumers."
        risk: medium
        verifymethod: test
    }
    requirement updates {
        id: "DESK-SET-2"
        text: "The UI follows the authoritative settings event."
        risk: medium
        verifymethod: demonstration
    }
    element generation_check {
        type: "Projection and regeneration checks"
    }
    element rex_check {
        type: "Rex launch and drawer walkthrough"
    }
    generation_check - verifies -> shared_field
    rex_check - verifies -> updates
```

_Figure 8. Generation checks prove field identity. The Rex walkthrough verifies that the delivered UI follows the effective value._

The remaining technical proof is to feed projections of the shared SDL to the three compilers and verify both example settings from launch through rendering.

## Appendices

### Shared glossary

Use these terms to distinguish what we author from what happens when Desk runs.

| Term | Meaning in Desk |
| --- | --- |
| Model | The domain representation of an object. Rust owns its state and publishes committed change sets for models connected to the event stream. |
| Setting field | The one GraphQL declaration of a preference and its value type. |
| Setting path | The name used to reach the field, such as `appearance.theme`. |
| Projection | A derived view of the source. A build projection feeds a compiler. The runtime settings projection is TypeScript’s copy of the latest effective settings. |
| Binding | A reference from a view to an application value, such as a field in the settings projection. |
| Effective value | The value Desk uses for the current session after applying defaults and overrides. |
| Launch override | An explicit CLI value for this run. |
| Command | A request sent to Rust, such as changing the theme. |
| Change set | The selected field changes from one committed model mutation, delivered and applied together with their original commit attribution. |
| Subscription path | A slash-separated address for a model type, one instance, or a field on that instance. |
| Channel | The TypeScript subscription point that publishes events and replays the latest value. |
| Scene IR | Wesley UI’s intermediate view description and bindings. |
| Block | A reusable interface element rendered by Bijou, such as Desk’s text-entry editor. |

_Table 2. Shared terms for talking about the schema, runtime, and views._

The setting path is the common reference across those conversations.

### Colophon

Drafted on December 16, 2026 by Codex for human review. The document distinguishes verified generator prototypes from proposed runtime behavior.
