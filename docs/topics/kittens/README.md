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

## Dictate an editable message on macOS

Run Desk on the Mac with the microphone. A remote terminal uses the microphone on the machine running Desk. In the main workspace with the project drawer closed, press **Ctrl+D**. Wait for the input meter at the top before speaking.

```text
● MIC ▰▰▰▰▰▱▱▱▱▱  Ctrl+D finish · Esc cancel
```

Press **Ctrl+D** again to finish, or **Esc** to discard the recording. Capture stops automatically after 30 seconds. Review the text inserted at the cursor, edit names or add an `@mention`, then press **Enter** to send. Desk processes audio in memory on the local machine. The resulting text follows ordinary draft and chat history rules.

Choose **F2 → Display → Dictate · Ctrl+D** to switch between Parakeet (default) and Whisper for the session. The listener loads the selected model on first use and can reuse it for three minutes after recognition.

### Install the optional listener

Use the source checkout on an Apple Silicon Mac with CMake, the Rust toolchain and the regular Desk dependencies installed. From the repository root run `cargo build --manifest-path rust/listen/Cargo.toml --locked --release` and `npm run build:ui`. Download the files for the engine you intend to use.

- Put `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `nemo128.onnx` and `vocab.txt` from [Parakeet v3 ONNX](https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/tree/main) in `target/dictation/parakeet/`.
- Put [Whisper base English](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-base.en.bin) in `target/dictation/ggml-base.en.bin`.

These files live in ignored build directories. Reinstall them if you clear those directories. Start Desk again after rebuilding.

For a manual Parakeet check, run `node scripts/check-dictation.mjs` on the microphone host. Speak after the countdown. The check reports the input peak and whether it recognized speech, without printing the words. If the meter stays flat, check the selected input under macOS Sound and microphone access for the terminal under Privacy & Security. Repeat the check after granting access.

## Shared chat and speech

Desk coordinates group chat through an epoch-guarded floor controller in [src/group-chat.ts](../../../src/group-chat.ts); group chat is always active whenever one or more agents are configured in the room. Human messages wait 1,500 ms before floor evaluation so rapid-fire messages bundle together, or 300 ms when you `@mention` a configured agent. Submitting a new human message increments the room epoch and immediately cancels any pending debounce, bidding, typing jitter, in-flight generation, or active speech, dropping stale bot replies.

When no agent is explicitly mentioned since the last bot turn, all configured agents bid in parallel (`[PASS]` or `[BID 0-10]`) against the last 15 room messages. Desk subtracts a 2-point recency penalty if an agent spoke in the last 2 turns, compares the adjusted score against an escalating threshold (`7 + consecutiveBotTurns × 1.5`), and gives the floor to the highest scoring candidate. The selected speaker shows a `Typing...` indicator for 800–2,500 ms before generating its reply. After a completed reply’s flash and speech finish, Desk waits 400 ms before evaluating follow-up bot turns and stops after at most 3 consecutive bot turns until you speak again. Address specific agents with `@codex`, `@agy`, a leading `codex,`, explicit multi-mentions (`@codex @claude`), or `@both` (shorthand for `@codex @agy` when those profiles are configured) to skip bidding and dispatch them in order, or end a bot reply with `@earthling` on its own final line to yield the floor immediately.

Desk saves the original prompt and completed reply in `$XDG_STATE_HOME/desk/chat.jsonl` (default `~/.local/state/desk/chat.jsonl`). Use `DESK_CHAT_LOG` to select a different file. Desk includes character-bounded recent history (up to 120,000 characters) from this log in the next agent request, even when you switch agents or restart Desk, and agents can retrieve older messages on demand with `DESK_CHAT_SEARCH`.

Desk reads completed replies aloud using a local speech process. Desk prefers Kokoro when it is installed and otherwise uses the available system voice. Kokoro gives Codex and `agy` separate voices with a light echo. Use **F2 → Display → Read agent replies** to switch engines or turn speech off for the session. Kokoro starts warming up when Desk opens. It synthesizes the reply in sentence-sized chunks, and Desk plays each chunk while the next is prepared. Subtitles begin with speech, advance automatically, and fade after playback. **Download Kokoro** installs and prepares the standalone local engine when `uv` and an audio player are available.

## Project profile history

On startup, `openAgents` computes each Kitten's canonical `KittenIdentity` and SHA-256 `kittenIdentityDigest` in [src/kittens.ts](../../../src/kittens.ts) and calls `syncKittensToWarp` to commit `kittens/<id>.json` into the active Desk Project's WARP graph via `std.files@1`.

Desk writes changes under its own identity in batches of up to 16. Startup reports synchronization failures in settings. Existing files owned by another actor still require replacement authority. The standalone [Kitten lawpack](../../../sdk/kitten/lawpack.json) describes identity records. It does not authenticate the writer.

## Colophon

Gemini 4 Hydrogen drafted the profile reference. Codex integrated the setup and chat guides on 2026-12-18. Gemini Carbon updated the group-chat floor mechanics reference on 2026-12-19. Pending human editorial review.

[All Desk guides](../../README.md)
