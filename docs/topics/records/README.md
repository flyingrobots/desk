# Receipts and history

The normal build bundles the Parley-vous writer from the local checkout with Bun. The build uses `~/git/parley-vous` by default. Set `PARLEY_VOUS_ROOT` to select a different checkout. The integration was verified with Parley-vous at `7007ee0f`.

```sh
npm run build:parley
npm run --silent cli -- status
npm run --silent cli -- status --engine rust-wasm
npm run --silent cli -- open --history-days 30
npm run --silent cli -- status --help
npm run --silent cli -- --schema
npm run --silent cli -- --version
```

_Listing 1. Check an engine, set history retention, inspect CLI discovery and print the CLI version using the bundled writer._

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

The workspace records new Echo draft and project commits in both the live
receipt under `.parley-vous/receipts/` and shared history. Each
[`desk.echo.tick@1.0.0`](../../../schemas/desk.echo.tick.v1.json) record carries the
commit ID, state roots, basis digests, worldline ticks and byte counts.
Draft and project text stay out of these records. Replaying a project or
recovering a missed notification does not publish duplicate ticks.

The editor starts fresh Echo sessions as each edit budget fills. Tick
numbers are session-local. Drafts larger than 256 KiB stay editable locally.
Recording resumes with the next nonempty edit that fits the budget.

The status command checks engine initialization. Its JSON Lines output
points to the receipt and history segment. Pass `--human` for prose.

Run `npm run test:parley` after building both the writer and the standard Desk engine. The tests also exercise Echo when its Wasm build is present, including a live terminal run when Expect is available.

[All Desk guides](../../README.md)
