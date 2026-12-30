# What we reproduced

**Scope · December 18, 2026.** Node v24.24.0 on Linux. The input files came directly from [Desk 5f9ab796](https://github.com/flyingrobots/desk/tree/5f9ab796f9dee1589e70b4343fc82d1abded9dd1) and [Studio a400deeb](https://github.com/flyingrobots/studio/tree/a400deeb57a8e39b369f0f6afc2163c09d8bb2cb). The nine files listed in `input-files.sha256` were checked against their Git blob IDs. Each probe runs against the indicated source files. No installed Desk workspace, account, model, compiler, speakers or private audio files were used.

| Probe | Result | Limit |
| --- | --- | --- |
| `desk-probe.mjs` | Five gain inputs produced 0, 1, 0.002, 0.65 and 1. A null patch and note produced middle C. 140 notes shrank to 64. An invalid replacement left its stop. Prose plus a fence passed the parser and failed the app predicate. Control JSON survived speech cleanup. | Runs the real parser and speech helper and checks a copied gate against its source. The full reducer and speech backend were inactive. |
| `jam-probe.mjs` | The isolated wrapper reported running with no player. Status was false 150 ms later. | Uses the real script under a temporary root without a player. The timing is a characterization of this run. |
| `probe-capabilities.mjs` | Missing SDK asked for source while requiring an expression. File authoring advice survived an absent SDK or a full shelf. One of two named files was implicitly read. Advice to shrink an empty selection persisted with 1,002 entries. | Actual method excerpts, synthetic kit files and stub catalog. No real compilation. |
| `studio/probe.mjs` | The accepted 12 kHz, 0.2 patch drives a JavaScript transcription of the 44.1 kHz filter to its first nonfinite sample at index 1,483. The 1.2 kHz control stays finite through 4,096 samples. | Real TypeScript bridge, binary64 model of the Rust recurrence. Native regression included and unexecuted. |
| `studio/host.mjs` | Missing synth silently returns. Child exits 0 and 1 lead to the same end callback. Late telemetry from A can appear during B. | Real Node wrapper with simulated macOS environment and fake children. |
| [WARP Drive model](drive-model/README.md) | Six checks pass, including two writers racing for one name and a crash after publication. | Real Linux filesystem, simulated history and grants. A product release still requires W00 and W04. |

*Table 1. The JavaScript assertions characterize old behavior. Replace them with the corresponding acceptance expectations in new product tests.*

## Reproduce locally

Use clean, trusted checkouts of the two pins above. Keep `evidence/` outside the `5f9ab796` `desk/` checkout, because that pin does not include `evidence/` and later `main` checkouts diverge on the pinned source files. From the directory containing `desk/` and `studio/`, set `KIT` to an absolute path to the separate evidence directory (for example, `KIT="$PWD/evidence"` or `/path/to/desk-main/evidence`). `KIT` must be an absolute path so `(cd desk && node "$KIT/desk-probe.mjs" && node "$KIT/jam-probe.mjs")` still resolves both probes after changing into `desk/`. The checksum command is for Linux. The Node scripts require Node 24.

```sh
KIT="$PWD/evidence"
sha256sum -c "$KIT/input-files.sha256"
(cd desk && node "$KIT/desk-probe.mjs" && node "$KIT/jam-probe.mjs")
node "$KIT/probe-capabilities.mjs" "$PWD/desk"
node "$KIT/studio/probe.mjs" "$PWD/desk" "$PWD/studio"
node "$KIT/studio/host.mjs" "$PWD/desk"
python3 -B "$KIT/drive-model/drive_model.py"
```

To run only the RFC 0014 capability probe from a Desk repository root without setting `KIT`, specify the `evidence/` path: `node evidence/probe-capabilities.mjs /path/to/trusted/desk` (or run `node probe-capabilities.mjs /path/to/trusted/desk` from `evidence/`). RFC 0014’s reproduction appendix omits the `evidence/` prefix; its reviewed bytes remain unmodified to preserve its ADR SHA-256 binding.

The bundled files ending in `results.txt` or `results.json` preserve observed output. See the [native regression instructions](studio/README.md) for the separate Rust case. The Linux model requires a supported local filesystem. Its byte fixture is deliberately small and does not purport to be a compilable score.

## History and incident limits

The December 17 [project-file change](https://github.com/flyingrobots/desk/commit/732a50a3636888b888e7bbebfa48fc09375dceea) predates December 18’s [DSP and drawer](https://github.com/flyingrobots/desk/commit/6839c4cb88ce764746e5b0b733ac2f39a4b3d70c), [failure tests](https://github.com/flyingrobots/desk/commit/c55088fe048d1679d0e949997043e681f8bf2fb2) and [Studio pin](https://github.com/flyingrobots/desk/commit/245e35f17854dddbf413e820e5f1885e87275ee3). The filter code in the original Desk DSP file and the extracted Studio DSP file is identical. Splitting repositories retained that behavior. The captures do not contain a checkout identity, full ordered control trace, player events or audio capture. None of these tests establishes the historical cause of silence.
