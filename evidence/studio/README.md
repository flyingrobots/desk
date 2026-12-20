# Studio probes

Use Node 24 and local checkouts of [Desk 5f9ab79](https://github.com/flyingrobots/desk/commit/5f9ab796f9dee1589e70b4343fc82d1abded9dd1) and [Studio a400dee](https://github.com/flyingrobots/studio/commit/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb). The probes check source hashes before importing the original TypeScript. Run the scripts as separate processes from this directory.

```sh
node probe.mjs /path/to/desk /path/to/studio
node host.mjs /path/to/desk
```

The recorded runs used Node v24.24.0 and the exact files fetched from those revisions. See `results.txt` and `host-results.txt`. The assertions pin the old failures for reproduction. They are expected to break on changed code. For release tests, replace them with the required outcomes from RFC 0013.

- `probe.mjs` calls Desk’s bridge, then separately computes the filter recurrence from Studio in JavaScript binary64. It does not execute Rust or synthesize audio.
- `host.mjs` imports the actual Desk host module with simulated platform, executable availability and child processes. It never invokes a real player. It tests callback behavior and a possible ordering of late telemetry.
- `studio_filter.rs` is an unexecuted native regression. In a disposable Studio checkout, place it under `tests/studio_filter.rs` and run `cargo test --locked --test studio_filter`. The old filter should fail. If the fix rejects invalid settings before the filter, also test that rejection at the public entry point and restrict this impulse test to the supported domain.

A successful test of the model or host wrapper cannot establish why a given playback session was silent.
