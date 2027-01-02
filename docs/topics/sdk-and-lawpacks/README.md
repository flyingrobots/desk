# Desk SDKs and lawpacks

Desk compiles agent tools with `desk.sdk@1` and project operations with `std.files@1`. The [compiler adapter](../../../src/node-pure-tools.ts) selects those profiles. Saving an audio program as a project attachment does not run it.

## Studio integration

[Studio](https://github.com/flyingrobots/studio) owns `studio.synth@1`, `studio.instrument@1`, `studio.ambient@1` and the Rust renderer. [Cargo.toml](../../../Cargo.toml) pins one revision for both the native players and the Ambyte bundle installer. Desk owns [drawer controls](../../../sdk/studio/lawpack.json) and [Kitten descriptions](../../../sdk/kitten/lawpack.json).

With Cargo, Node.js and the local Ambyte toolchain installed, run these commands from Desk.

```sh
cargo build --locked --release --bin desk-ambient --bin desk-synth --bin desk-jam
node scripts/prepare-audio-sdks.mjs "${XDG_DATA_HOME:-$HOME/.local/share}/desk/pure-toolchain"
```

_Listing 1. Build the players and prepare a complete generation of five standalone bundles._

The installer switches `desk-audio.current` after every bundle builds. Existing generations and legacy bundles remain available for old imports. A new coordinate requires a new digest and verification. Follow [Studio’s build instructions](https://github.com/flyingrobots/studio#start-with-an-ambyte-program) to compile standalone examples.

## Playback

Open Synth Studio with F8. Ask a Kitten to loop a saved track by its exact project path, such as `cosmic-drift.json`. Desk reads the revision visible at the start of the turn through Echo’s `std.files` under the Kitten’s identity. The attachment must contain a JSON track with `patches` and `notes`. Desk never treats that path as a host filename.

Send one standalone control block as the entire successful reply to use the legacy Studio adapter. Putting prose before or after the fence makes the request inert. Failed, stopped, declined and tool-result turns cannot operate the player. Control material stays out of narration, including malformed examples.

```desk-studio
{"op":"synth.play","path":"cosmic-drift.json","loop":true}
```

_Listing 2. Request a loop of a project attachment._

To stop ambient and open the drawer, send one ordered array.

```desk-studio
[
  {"op":"ambient.stop"},
  {"op":"studio.configure","spec":{"visible":true,"title":"Session Studio"}}
]
```

_Listing 3. Stop ambient and set the drawer title in the same request._

### Structured proposals

The JSONL form uses a `studio` tool record with one `args.actions` array and a separate conversational reply. The following illustrative turn proposes the same batch as Listing 3.

```jsonl
{"type":"tool","name":"studio","args":{"actions":[{"op":"ambient.stop"},{"op":"studio.configure","spec":{"visible":true,"title":"Session Studio"}}]},"when":"immediate"}
{"type":"reply","display":"Ready."}
```

Desk validates the complete turn first, including records after an `immediate` request. A valid structured request displays “Ready.” and reports “Verified Studio release unavailable.” The drawer and transport retain their previous state. Structured playback awaits the project's intent and attempt dispatcher. A malformed tail or a pass discards the entire proposal.

### Migrate existing controls

Move drawer fields into `spec` on `studio.configure`. For an unsaved score, put track fields inside `track` on `synth.play`. Keep saved project paths in `path` as shown in Listing 2. Use 1–16 actions per batch. Each score needs 1–8 patches and 1–64 notes. Supply an object with recognized fields for each patch and note. Omitted optional fields in a legacy score retain their existing defaults.

Desk validates the complete batch before applying any action. An invalid member or unavailable playback route leaves the drawer and transport alone. The Studio notification identifies the first invalid field and zero-based action index when applicable. After an action starts, the player can still report an operational failure.

The request’s `loop` flag overrides the saved track’s flag. Both default to one play when omitted. A loop ends at the final note’s end tick. Desk mixes the release and effects tail into the next pass. On macOS, loops and ambient music use a continuous Core Audio stream. One-shot playback uses `afplay`.

Press **F8** to focus Studio. **Tab** changes focus without closing the drawer. **Esc** closes the focused drawer. Click the transport button or press **Space** to toggle ambient playback or stop a custom track. An agent can also request `synth.stop`.

For ambient music, click a mixer bar to set its level or use **←** and **→** to select a control and **↑** and **↓** to change it by five percentage points. The channel rows are visual guides. Playback runs locally. It does not save changes to the track.

## Native score input and compatibility

Build the current player and render the silent fixture from the repository root.
Choose an unused output path because `--out` replaces the named file.

```sh
cargo build --locked --release --bin desk-synth
target/release/desk-synth --track-stdin --out silent.wav < tests/silent.track
```

_Listing 3. The command exits 0 and writes a silent stereo WAV without starting playback._

**Compatibility change for #75.** Select `--demo` explicitly to request the
bundled demo. The TypeScript bridge now starts each score with
`DESK-TRACK/1 patches=P notes=N`, where the counts must match the records.
Complete legacy scores may omit that header. Both formats require the ordered
`TRACK`, `DELAY`, `REVERB`, `PATCH` and `NOTE` records shown in
[the fixture](../../../tests/silent.track), followed by `END`, LF and EOF.
Each field must appear once in serializer order. Repeated musical events
are separate records. Close stdin after sending the frame.

The bridge wire uses normalized decimal controls from 0 to 1. Resonance
tops out at 0.9, delay feedback at 0.85 and delay damping at 0.92.
Reverb damping spans 0.05 to 0.9. Use integer milliseconds, cents, BPM,
ticks and hertz. At 44,100 Hz the cutoff range is 40–8,820 Hz.
See the [numerical limits](../../rfcs/0013-studio-numerical-contract.md).
This framing change retains legacy normalized controls until the separate
integer profile migration.

Input refusals exit 2 before rendering, file creation or player launch.
Read the code after `desk-synth: ` on stderr.

| Code | Cause |
| --- | --- |
| Source | Missing or conflicting score selector, unknown option or missing output path |
| Io | Failed stdin read |
| ByteLimit | More than 8,192 bytes including LF delimiters |
| LineLimit | More than 512 bytes on a line excluding LF |
| RecordLimit | More than 8 patches or 64 notes |
| Incomplete | Missing terminator, required data or mismatched counts |
| Malformed | Bad encoding, unexpected record, missing or duplicate key, invalid token or trailing data |
| Range | Unsupported value, nonfinite control or missing patch channel |
| FrameLimit | More than 16,777,215 frames including release and effects tail |

A runtime output or playback failure exits 1. A valid silent WAV is a
successful render.
