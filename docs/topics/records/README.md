# Receipts and history

The normal build bundles the Parley-vous writer from the local checkout with Bun. The build uses `~/git/parley-vous` by default. Set `PARLEY_VOUS_ROOT` to select a different checkout. The integration was verified with Parley-vous at `7007ee0f`.

```sh
npm run build:parley
npm run --silent cli -- status
npm run --silent cli -- status --help
npm run --silent cli -- --schema
```

_Listing 1. Check the engine and inspect the CLI schema using the bundled writer._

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
