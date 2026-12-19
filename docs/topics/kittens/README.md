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

Choose a default under **F2 → Agents**. To override it for one prompt, start with the profile ID, such as `@codex Explain this test`. **Local preview** keeps ordinary prompts inside Desk. Agent Output streams the current run’s output. Press `Ctrl+X` to stop the current agent and speech and clear queued turns. Reopen process output from **F5 → Agent Output**. Pasting multiline text adds it to the editor as one draft. Press Enter when you want to send it. Desk runs one prompt at a time and keeps the most recent output in memory.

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

To use LM Studio, start its local server and load a model. The following profile makes that server the default. You can include CLI profiles in the same agents array.

```json
{
  "defaultAgent": "local",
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

## Shared chat and speech

Desk starts in **Bid & call** floor mode, where configured agents raise hands (`[HAND]` or `[PASS]`) and Desk calls on them one at a time, so an ordinary prompt can produce several sequential replies (up to 6 per prompt) while an agent is selected (**Local preview** keeps ordinary prompts inside Desk). Press `F4` to cycle floor modes: **Bid & call** (default), **Parallel queue**, **Call on hand**, and **Turn-taking**. In **Turn-taking** mode, ordinary prompts rotate through Codex, Agy and the LM Studio profile named `local` in that order, starting with the selected speaker and skipping missing profiles; selecting another profile outside this group keeps prompts with that profile, a direct request such as `@local hello` leaves the next turn unchanged, only one speaks by default, and a speaker can request a necessary handoff by putting the other agent’s handle alone on the last line. Address one with `@codex`, `@agy`, or its name followed by a comma. Use `@both` for replies from Codex and Agy in sequence. The second agent sees the first reply and can respond to it. Press Enter during work or speech to send your message to the queue. Desk submits queued messages in order after the current exchange.

Desk saves the original prompt and completed reply in `$XDG_STATE_HOME/desk/chat.jsonl` (default `~/.local/state/desk/chat.jsonl`). Use `DESK_CHAT_LOG` to select a different file. Desk includes character-bounded recent history (up to 120,000 characters) from this log in the next agent request, even when you switch agents or restart Desk, and agents can retrieve older messages on demand with `DESK_CHAT_SEARCH`.

Desk reads completed replies aloud using a local speech process. Desk prefers Kokoro when it is installed and otherwise uses the available system voice. Kokoro gives Codex and `agy` separate voices with a light echo. Use **F2 → Display → Read agent replies** to switch engines or turn speech off for the session. Kokoro starts warming up when Desk opens. It synthesizes the reply in sentence-sized chunks, and Desk plays each chunk while the next is prepared. Subtitles begin with speech, advance automatically, and fade after playback. **Download Kokoro** installs and prepares the standalone local engine when `uv` and an audio player are available.

## Project profile history

On startup, `openAgents` computes each Kitten's canonical `KittenIdentity` and SHA-256 `kittenIdentityDigest` in [src/kittens.ts](../../../src/kittens.ts) and calls `syncKittensToWarp` to commit `kittens/<id>.json` into the active Desk Project's WARP graph via `std.files@1`.

Desk writes changes under its own identity in batches of up to 16. Startup reports synchronization failures in settings. Existing files owned by another actor still require replacement authority. The standalone [Kitten lawpack](../../../sdk/kitten/lawpack.json) describes identity records. It does not authenticate the writer.

## Colophon

Gemini 4 Hydrogen drafted the profile reference. Codex integrated the setup and chat guides on 2026-12-18. Pending human editorial review.

[All Desk guides](../../README.md)
