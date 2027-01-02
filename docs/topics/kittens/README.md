# Connect an agent

Desk models each configured agent as a **Kitten** with unified transport, model, TTS voice, visual appearance, and a versioned profile synchronized to the active Desk Project.

## Set up a profile

Add profiles to `$XDG_CONFIG_HOME/desk/agents.json` (default `~/.config/desk/agents.json`) and restart Desk. Set `DESK_AGENTS_CONFIG` to read a different file. For a CLI profile, set the executable and arguments. Desk starts a process in its working directory for each prompt. It passes the prompt on stdin by default, or as a single final argument when `input` is `"argument"`.

For an OpenAI-compatible server such as LM Studio, set `transport` to `"openai"`. Desk streams replies over HTTP. The default base URL is `http://127.0.0.1:1234/v1`. Choose a server you trust with the prompt and shared chat history.

```json
{
  "agents": [
    { "id": "codex", "command": "codex", "args": ["exec", "-"] },
    { "id": "claude", "command": "claude", "args": ["--print"] },
    { "id": "echo", "command": "cat" }
  ]
}
```

_Listing 1. Example profiles for locally installed Codex and Claude CLIs, plus a local echo profile._

> [!IMPORTANT]
> `Local preview` and `F4` single-speaker floor modes are removed: **every** profile listed in `agents` joins the group-chat room on startup and receives parallel `[BID]` subprocess or HTTP requests carrying up to the last 15 room messages whenever you submit an unmentioned prompt. Keep only profiles and endpoints in `agents.json` that you intend to invoke and trust with shared chat history.

Every configured profile joins the group chat room automatically on startup. An optional top-level `"defaultAgent": "<profile-id>"` key selects the fallback profile for Ambyte tool commands and `F7` project actions without restricting room chat (if `"defaultAgent"` names a removed profile, Desk warns in **F2 → Agents** while keeping valid profiles active). To override floor bidding and address a specific agent directly, mention its profile ID, such as `@codex Explain this test`. Open **F2 → Agents** to see the active room agents and switch models on multi-model profiles. Agent Output streams the current run’s output. Press `Ctrl+X` to stop active speech, typing, bidding, or generation. Reopen process output from **F5 → Agent Output**. Pasting multiline text adds it to the editor as one draft. Press Enter when you want to send it. Desk runs one speaker at a time and keeps the most recent output in memory.

## Profile settings

Every entry in `~/.config/desk/agents.json` (or `DESK_AGENTS_CONFIG`) accepts both execution transport settings (`cli` or `openai` for LM Studio) and Kitten appearance fields parsed by [src/node-agents.ts](../../../src/node-agents.ts).

| Field | Applies to | Default | Purpose |
| --- | --- | --- | --- |
| `id` | All | Required | Unique lowercase Kitten identifier (`desk` is reserved) (`codex`, `agy`, `local`) |
| `transport` | All | `'cli'` | `'cli'` subprocess or `'openai'` HTTP/SSE endpoint |
| `command` | CLI | Required | Executable for the profile |
| `args` | CLI | `[]` | Arguments passed to the executable |
| `input` | CLI | `stdin` | Use `argument` to pass the prompt as the last argument |
| `model` | HTTP | Optional | Model name to request |
| `models` | HTTP | Optional | Explicit model list. Desk skips discovery when this list is supplied |
| `baseUrl` | `openai` | `'http://127.0.0.1:1234/v1'` | OpenAI-compatible server URL (auto-discovers `/models`) |
| `pronunciationAliases` | All | `[]` | Up to 12 alternate spoken names, unique across the room |
| `voice` | All | `'af_heart'` (`agy`), `'am_michael'` (others) | Kokoro TTS voice identifier |
| `color` | All | `'success'` (`agy`), `'accent'` (others) | UI accent token (`'accent'` or `'success'`) |
| `shape` | All | `'trefoil'` (`codex`), `'cinquefoil'` (`agy`), `'figure8'` (others) | Workspace torus knot geometry |
| `mesh` | All | `''` | Optional `.glb`/`.ply`/`.obj`/`.stl` flyby mesh path |

_Table 1. Unified Kitten profile fields in `agents.json`._

To use LM Studio, start its local server and load a model. You can include CLI and HTTP profiles together in the same `agents` array, and all of them participate in the room simultaneously.

```json
{
  "agents": [
    {
      "id": "local",
      "transport": "openai",
      "baseUrl": "http://127.0.0.1:1234/v1",
      "voice": "af_bella",
      "color": "success",
      "shape": "figure8"
    }
  ]
}
```

_Listing 2. Example local LM Studio Kitten profile in `~/.config/desk/agents.json`._

## Send a message on pause

Press **i** to open the composer. By default, Desk sends ordinary chat text after **2 seconds** without another edit. The composer stays open for the next message. **Enter** sends immediately and closes the composer. **Esc** cancels the timer and closes the composer.

Press **Ctrl+T** in the composer to switch between automatic and manual sending for the session. Use manual mode before drafting text you want to review. Pasted text, multiline drafts, slash commands and project edits require explicit submission.

## Dictate a message on macOS

Run Desk on the Mac with the microphone. A remote terminal uses the microphone on the machine running Desk. In the main workspace with the project drawer closed, press **Ctrl+D**. Wait for the input meter at the top before speaking.

```text
● MIC ▰▰▰▰▰▱▱▱▱▱  Ctrl+D finish · Esc cancel
```

In automatic mode, 500 ms of quiet after sustained sound ends the recording and sends the recognized message. The detector uses audio level, so background noise can affect timing. Press **Ctrl+D** again before the pause to review instead, or **Esc** to discard. In manual mode, press **Ctrl+D** to finish and **Enter** to send. Reaching the 30-second capture limit leaves the transcript for review. Start each recording explicitly. Desk processes audio in memory on the local machine. The resulting text follows ordinary draft and chat history rules.

Choose **F2 → Display → Dictate · Ctrl+D** to switch between Parakeet (default) and Whisper for the session. The listener loads the selected model on first use and can reuse it for three minutes after recognition.

Whisper receives the active names as a recognition hint. The current Parakeet adapter uses the recognized words directly. With either engine, Desk checks the opening address against the active profiles before submitting it. For example, “Groc what do you think?” reaches `grok` when that profile is present. To recognize “Grow K” too, add `"pronunciationAliases": ["Grow K"]` to the Grok profile. Ordinary references such as “how do you spell Groc?” stay unchanged.

### Install the optional listener

Use the source checkout on an Apple Silicon Mac with CMake, the Rust toolchain and the regular Desk dependencies installed. From the repository root run `cargo build --manifest-path rust/listen/Cargo.toml --locked --release` and `npm run build:ui`. Download the files for the engine you intend to use.

- Put `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `nemo128.onnx` and `vocab.txt` from [Parakeet v3 ONNX](https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/tree/main) in `target/dictation/parakeet/`.
- Put [Whisper base English](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-base.en.bin) in `target/dictation/ggml-base.en.bin`.

These files live in ignored build directories. Reinstall them if you clear those directories. Start Desk again after rebuilding.

For a manual Parakeet check, run `node scripts/check-dictation.mjs` on the microphone host. Speak after the countdown. The check reports the input peak and whether it recognized speech, without printing the words. If the meter stays flat, check the selected input under macOS Sound and microphone access for the terminal under Privacy & Security. Repeat the check after granting access.

## Shared chat and speech

Desk coordinates group chat through the [floor controller](../../../src/group-chat.ts). When agents are configured, each submitted message starts floor evaluation on the next scheduler tick. A new human message increments the room epoch and cancels pending bids, generation or speech. Stale replies cannot take the floor.

Address a speaker directly with `@grok` or “Grok what do you think?” Invite two in order with `@grok @local` or “Grok and Local, compare notes.” `@both` uses the first two active profiles in configuration order. `@all` addresses the roster. The room allows up to three consecutive bot replies. A speaker can yield with `@earthling` on its own final line. Any remaining human invitations go first.

Otherwise, agents bid in parallel on the last 15 messages. Desk subtracts 2 points if a bidder spoke in the last two turns. The highest adjusted score at or above `7 + consecutiveBotTurns × 1.5` wins. Bidding closes after one second or when everyone answers. If nobody qualifies on a human turn, Desk rotates among the agents still waiting on a bid. With no pending bids, everyone stays silent. After speech and captions finish, Desk waits 400 ms before evaluating follow-ups.

The **Room ledger** shows the latest bids, timeouts, passes, speaker decisions, replies and playback outcomes. It sits to the left of the captions in a wide window and near the top in a narrow one. A chat reply can exist even if speech was interrupted or failed.

Desk saves the routed prompt and completed reply in `$XDG_STATE_HOME/desk/chat.jsonl` (default `~/.local/state/desk/chat.jsonl`). Use `DESK_CHAT_LOG` to select a different file. Desk includes character-bounded recent history (up to 120,000 characters) from this log in the next agent request, even when you switch agents or restart Desk, and agents can retrieve older messages on demand with `DESK_CHAT_SEARCH`.

The project’s numbered `tick.json` files also retain normalized human prompt
text and mentions in `event.change.room.fact`. That event is committed before
Desk copies the prompt to `chat.jsonl`, so excluding the chat log from an
archive can still leave prompts in the project archive. Stop can prevent a
response while a committed prompt remains. The Parley-vous receipt is a
separate project commit record that carries no prompt text.

To investigate a turn, match the `turn` in the chat log to `event.change.room.turn` in the project’s numbered `tick.json` files. The default root is `~/.local/state/desk/pure-tools/projects/desk/`. Each room fact carries a session ID and a host timestamp in milliseconds. Match `tick.commitId` to the separate Parley-vous receipt in `.parley-vous/receipts/`. Older sessions lack the new bidding and audio facts. Embedded Echo records project activity even when the optional Ambyte tool kit is missing. A CLI profile may also have separate tools and permissions.

On interactive launch with configured agents, Desk silently synthesizes a short sample in the same Kokoro worker used for replies. It sends a single one-token “Hi” probe per distinct loopback server and selected model on OpenAI-compatible profiles. These background requests use no room history, create no chat messages and never invoke CLI agents. They can load models into memory. The ledger reports readiness or failure and elapsed time. Offline previews skip both probes.

Desk can preview plain prose as it arrives. For structured replies Desk waits for a complete valid turn and records the reply before showing its sentences. Desk prefers Kokoro when it is installed and otherwise uses the available system voice. Kokoro gives Codex and `agy` separate voices with a light echo. Use **F2 → Display → Read agent replies** to switch engines or turn speech off for the session. Kokoro synthesizes the reply in sentence-sized chunks, and Desk plays each chunk while the next is prepared. Subtitles advance during speech and fade after playback. **Download Kokoro** installs and prepares the standalone local engine when `uv` and an audio player are available.

### Kitten reply protocol

Return one JSON object per nonblank line. The [CLI and speech test](../../../test/agent-jsonl.test.mjs) uses this turn.

```jsonl
{"type":"reply","display":"**Four.**","spoken":"Two plus two.","subtitles":"4"}
{"type":"message","to":"agy","body":"private"}
{"type":"reply","display":"Next.","spoken":"Next up!"}
```

Desk displays the two `display` values on separate lines and speaks “Two plus two. Next up!” The message stays out of the public reply and speech. The adapter validates message, handoff and context records. Delivery, changes to the floor and context updates are unavailable. A structured tool request rejects the turn with `Structured Desk tools unavailable.` until an independent grant and release path exists.

The [wire validator](../../../src/agent-protocol.ts) accepts at most 64 records, 16,384 UTF-8 bytes per nonblank line and 96,000 bytes per turn. CLI stdout has a separate 256,000-byte ceiling for legacy replies. Text limits below count UTF-16 code units. Text must contain a non-whitespace character. Use LF or CRLF. A single enclosing Markdown fence with no language, `json` or `jsonl` is accepted. Unknown tags, extra fields, duplicate keys, non-finite numbers, nesting beyond 16 levels and mixed prose and directives invalidate the turn. The error `Invalid Desk JSONL turn.` carries no model output.

| `type` | Fields and behavior |
| --- | --- |
| `reply` | One sentence in `display`. Optional `spoken` defaults to plain speech from the display. Optional `subtitles` defaults to the speech text. Each field has an 8,192-unit limit. The terminal event carries subtitles. The current player still times captions from speech. |
| `bid` | During preparation return just one bid with integer `score` from 1 to 10 and a complete `reply` of up to 4,096 units. |
| `pass` | No other fields. Ends a turn without a reply. A direct invitation requires a reply. |
| `handoff`, `message` | Use `to` with a lowercase profile ID of up to 64 characters and either `reason` for a handoff (512 units) or `body` for a message (4,096). |
| `context` | Specify `lookback` (integer 0–256), `query` or both. A query contains `agent`, `contains` (256 units) or both. Alternatively use `op` of `eject` with `ids` and `label` (256), `fetch` with `handle` and `purpose` (512), or `pin` with `ids` and integer `turns` (1–32). Supply 1–32 IDs. IDs and handles take up to 128 ASCII letters, digits, underscores, periods, colons or hyphens. |
| `tool` | Supply a `name` matching `[a-z][a-z0-9-]{0,31}`, an `args` object and a `when` value. In the [controlled timing tests](../../../test/agent-protocol.test.mjs), `before_reply` precedes publication, `after_reply` requires successful publication and `immediate` follows its position relative to the first reply record. Requests retain their order within each phase. |

Ordinary prose, `---DESK SPEECH---`, `[PASS]`, legacy prepared answers and separate `DESK_TOOL` and `DESK_CHAT_SEARCH` calls remain supported. Do not combine those formats with JSONL.

## Project profile history

On startup, `openAgents` computes each Kitten's canonical `KittenIdentity` and SHA-256 `kittenIdentityDigest` in [src/kittens.ts](../../../src/kittens.ts) and calls `syncKittensToWarp` to commit `kittens/<id>.json` into the active Desk Project's WARP graph via `std.files@1`.

Desk writes changes under its own identity in batches of up to 16. Startup reports synchronization failures in settings. Existing files owned by another actor still require replacement authority. The standalone [Kitten lawpack](../../../sdk/kitten/lawpack.json) describes identity records. It does not authenticate the writer.

## Colophon

Gemini 4 Hydrogen drafted the profile reference. Codex integrated the setup and chat guides on 2026-12-18. Gemini Carbon updated the group-chat floor mechanics reference on 2026-12-19. Pending human editorial review.

[All Desk guides](../../README.md)
