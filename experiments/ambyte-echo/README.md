# Desk Ambyte–Echo experiment results

**Gate 0 passed for one pure UTF-8 operation.** A fresh public Ambyte build emitted an executable package and verification report. Echo checked the report’s binding to the package and evaluated the unchanged package bytes. A second build produced identical files, and both files matched Echo’s independently retained fixture byte-for-byte.

| Check | Observed result |
| --- | --- |
| Valid UTF-8, `λ🙂` | `valid = true`, 46 steps, 1,190 allocated bytes |
| Invalid UTF-8, byte `ff` | `valid = false`, 35 steps, 1,047 allocated bytes |
| Repeat either evaluation | Identical canonical output and accounting |
| 1 MiB of ASCII with a 1,048,575-step budget | `StepBudgetExceeded` |
| Verifier report | `accepted`, bound to package digest `e0c6f66f78f302216de650127b6b35c8d9489f87c45a6d3da36714f8921fbf70` |
| Raw artifacts | [Executable package](artifacts/executable-operation-package.cbor) and [verification report](artifacts/verification-report.cbor) |
| Exact provenance | [Evidence](evidence.json) |

*Table 1. Fresh Ambyte compilation and direct Echo evaluation.*

The producer is Ambyte `0d43e29c8093dd86d5a077c3e8806530b9c3551a`. Both the checked provider components and the runtime come from Echo `d35b68a24e35fa89bec46b2b88e59d343d1e457e`. The standalone build used Homebrew Rust 1.100.1 on macOS and the two checked lockfiles. It supplied that Echo revision’s provider explicitly, keeping the components byte-for-byte intact. The source and lawpack came from Echo’s [public UTF-8 fixture](https://github.com/flyingrobots/echo/tree/d35b68a24e35fa89bec46b2b88e59d343d1e457e/crates/warp-core/tests/fixtures/edict-pure-utf8-helper). The checked-in provider selection from the earlier RFC 0005 preflight remains unverified as a pair.

The retained report establishes verifier acceptance for this package. The evaluator reports canonical output and resource accounting. Pure evaluation creates no Echo tick or causal receipt. The Gate 0 result supports wiring this operation into a Desk-owned tool port. MCP exposure and Gates 1–2 remain pending.

## Draft observation and historical readback

The [Wasm experiment](../echo-draft/pilot.integration.mjs) forced two failures at the boundary of a capacity-one asynchronous test subscriber. The overflow case committed A and B before the subscriber drained. The publication-failure case committed A and suppressed delivery without another edit to wake the subscriber. Each case recovered the current committed text and identity with a complete Wasm read and **zero additional proposals or ticks**, then received C normally. The queue and its fault injection live in the experiment harness. This establishes recovery across the tested boundary with the Desk Wasm bridge.

The historical probe committed A, then B. The pilot returned A’s original commit identity and showed B at the live head. The pinned Desk Wasm surface exposes current text and tick metadata. It has no historical text read at A’s coordinate, so the historical-readback acceptance case remains open. Dialogue rewind still needs that read path.

## Reproduction

Use the commits and SHA-256 pins in [evidence.json](evidence.json). Build the public `amblicit` binary from the pinned Ambyte checkout with `cargo build --locked --offline -p amblicit-cli --bin amblicit`. Copy `Utf8.edict` and `edict.lawpack.json` from the pinned Echo fixture into an isolated directory. Copy the same Echo revision’s `schemas/edict-provider/package/v1` tree to `provider/`, and use the retained [application document](edict.application.json).

From that directory, submit the two JSON Lines requests in order through the public Ambyte CLI.

```jsonl
{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"build","lawpack":"edict.lawpack.json"}
{"schema":"edict.compiler.settings/v1","type":"compilerSettings","operation":"build","application":"edict.application.json"}
```

*Listing 1. The lawpack build followed by the application build.*

Pass the contents of `application-output/` to [evaluate_fixture.rs](evaluate_fixture.rs), linked against the pinned Echo `warp-core` and `echo-edict-canonical` libraries and their pinned `hex` dependency. The harness verifies the report binding before evaluating both inputs twice. It then probes refusal at the tighter step budget. Independently, Echo’s native regression for the retained fixture is `utf8::public_utf8_source_helper_returns_literal_booleans_and_enforces_full_scan_bound` in `edict_pure_predicates_tests` with `trusted_runtime` enabled.

Run `node --test experiments/echo-draft/pilot.integration.mjs` from Desk after building its Echo pilot and TypeScript. The run here passed all nine tests, including the two recovery fault cases and the historical-port probe.

## Colophon

Codex ran the experiments and recorded the results for Desk. The witness used isolated build outputs, two Cargo jobs, a 360-second deadline per command, and a 1.3 GB monitored output ceiling. Peak sampled scratch usage was 1,256,161,280 bytes. No Docker worker was used for this standalone application build.
