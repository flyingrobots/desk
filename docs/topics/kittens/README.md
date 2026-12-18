# Desk Kitten Identity System

Desk models each configured agent as a **Kitten** with unified transport, model, TTS voice, visual appearance, and a permanent content-addressed identity stored in the Desk Project's WARP graph.

## Configuration in `agents.json`

Every entry in `~/.config/desk/agents.json` (or `DESK_AGENTS_CONFIG`) accepts both execution transport settings (`cli` or `openai` for LM Studio) and Kitten appearance fields parsed by [src/node-agents.ts](../../../src/node-agents.ts).

| Field | Applies to | Default | Purpose |
| --- | --- | --- | --- |
| `id` | All | Required | Unique lowercase Kitten identifier (`codex`, `agy`, `local`) |
| `transport` | All | `'cli'` | `'cli'` subprocess or `'openai'` HTTP/SSE endpoint |
| `baseUrl` | `openai` | `'http://127.0.0.1:1234/v1'` | OpenAI-compatible server URL (auto-discovers `/models`) |
| `voice` | All | `'af_heart'` (`agy`), `'am_michael'` (others) | Kokoro TTS voice identifier |
| `color` | All | `'success'` (`agy`), `'accent'` (others) | UI accent token (`'accent'` or `'success'`) |
| `shape` | All | `'trefoil'` (`codex`), `'cinquefoil'` (`agy`), `'figure8'` (others) | Workspace torus knot geometry |
| `mesh` | All | `''` | Optional `.glb`/`.ply`/`.obj`/`.stl` flyby mesh path |

_Table 1. Unified Kitten profile fields in `agents.json`._

An LM Studio Kitten can be configured alongside CLI Kittens with zero wrapper scripts.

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

_Listing 1. Example local LM Studio Kitten profile in `~/.config/desk/agents.json`._

## Permanent WARP Graph Identity (`desk.kitten@1`)

On startup, `openAgents` computes each Kitten's canonical `KittenIdentity` and SHA-256 `kittenIdentityDigest` in [src/kittens.ts](../../../src/kittens.ts) and calls `syncKittensToWarp` to commit `kittens/<id>.json` into the active Desk Project's WARP graph via `std.files@1`.

The companion Ambyte lawpack [sdk/kitten/lawpack.json](../../../sdk/kitten/lawpack.json) (`desk.kitten@1`, manifest digest `sha256:42e2b2d261cb216a308097352e496b33b15389a751ec14ad7dde17ea5bbc257a`) exports `KittenIdentity` and `KittenAttestation` so Ambyte programs can attest and inspect Kitten identities deterministically.

## Colophon

Agent-written documentation (`Gemini 4 Hydrogen`, 2026-12-18) — ready for human editorial review.
