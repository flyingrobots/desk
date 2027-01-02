# Receipts and history

Desk uses the published `parley-vous` npm package (`parley-vous/write`) for structured JSON Lines receipts and shared history.

```sh
npm run --silent cli -- status
npm run --silent cli -- status --engine rust-wasm
npm run --silent cli -- open --history-days 30
npm run --silent cli -- status --help
npm run --silent cli -- --schema
npm run --silent cli -- --version
```

_Listing 1. Check an engine, set history retention, inspect CLI discovery and print the CLI version using the Parley-vous writer._

## CLI options

`status --engine <echo-wasm|rust-wasm>` selects the engine to verify and overrides `DESK_ECHO_PILOT`. Without `--engine`, `status` checks `echo-wasm` unless `DESK_ECHO_PILOT=0`.

`open --history-days <1..36500>` overrides `PARLEY_VOUS_HISTORY_DAYS` and prunes older history segments during an interactive TTY run. `npm start` and `npm run dev` launch `open` with default retention settings.

`--version` (including `--version --human`) prints the plain-text Desk version (`0.1.0`) to stdout and exits `0` without opening history or emitting JSON Lines.

## Find a receipt

Desk opens a shared history stream whenever it starts, including `npm start`,
`npm run dev` and the CLI. It creates `$XDG_STATE_HOME/parley-vous/history`
or `~/.local/state/parley-vous/history` on first use. An absolute directory
in `PARLEY_VOUS_HISTORY` relocates the stream. Values like `off` select
the default directory. The writer applies Parley-vous retention.

The workspace records new Echo draft, prompt submission and project commits in both the live
receipt under `.parley-vous/receipts/` and shared history. Each
[`desk.echo.tick@1.0.0`](../../../schemas/desk.echo.tick.v1.json) record carries the
commit ID, state roots, basis digests, worldline ticks and byte counts.
Draft, prompt and project text stay out of these records. Replaying a project or
recovering a missed notification does not publish duplicate ticks.

When you press Enter, the Echo pilot commits the submitted text and the
resulting draft in one tick. The returned `prompt.submitted` event carries
the same `commitId` as the receipt and the editor's new `basis`. A queued
submission preserves the active draft. The byte counts describe the encoded
Echo atom, including the submission marker and any retained draft.
Blank input, a stale basis or a stopped session cannot commit a prompt.

The editor starts fresh Echo sessions as each edit budget fills. Tick
numbers are session-local. An edit over 256 KiB leaves the last confirmed
draft intact. A smaller edit can still commit.
Submission requires an available Echo tick and a complete encoded atom that
fits in 256 KiB. If either limit is exceeded, Desk declines the submission
and keeps the editor open. Shorten the draft before retrying. If you see
**Prompt status unknown**, Echo may have committed before the receipt failed.
Desk withholds the room request. Missing history cannot establish whether
Echo committed. When Echo stops, Desk shows the last confirmed draft as
read-only. Use Left and Right to reveal earlier or later lines. Home and
End move within a line. If you see **Inspection unavailable**, the last
verified view stays on screen. Preserve the text before restarting.
Restarting opens a new
session and cannot resolve the earlier attempt. Paused dictation confirms
the assembled draft in a separate edit before attempting submission.

If a CLI bidder cannot be stopped, Desk records the actor, turn, preparation
epoch and a limited error code in a `desk.bid-stop.v1` project event when
storage is available. A denied stop cannot count as a vote. On POSIX the
host sends SIGKILL to the dedicated group while it still owns the leader.
There is no grace period or delayed retry against a reused process ID.
An escaped helper can outlive the group. A missing record cannot prove exit.

The status command checks engine initialization. Its JSON Lines output
points to the receipt and history segment. Pass `--human` for prose.

Run `npm run test:parley` after building the Desk engine. The tests also exercise Echo when its Wasm build is present, including a live terminal run when Expect is available.

[All Desk guides](../../README.md)
