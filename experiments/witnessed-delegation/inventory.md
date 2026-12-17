# Existing contracts and dependency pins

| Owner and pin | Contract inspected | Reuse and limit |
| --- | --- | --- |
| Desk `646d7ee10818145a5bbb12868d9af2996d5e4543` | `src/invocation-capture.ts`, `src/node-agents.ts:47`, RFC 0007 and 0008 | Subprocess capture witnesses prompt and returned bytes within its boundary. The fixture never starts the live adapter. |
| Remit `f9c4e17388470bf4ed795ae57301053ab8e689e9` | `portable/contract.md`, `portable/consume.py:29,378` | Run the pinned evaluator, packet and fixture roster offline. Verdicts apply to its fixed question. SQLite host gates apply additional fixture scope and reservation checks. |
| Echo `d35b68a24e35fa89bec46b2b88e59d343d1e457e` | `crates/warp-core/src/admission.rs`, `causal_receipt.rs:20`, Desk `src/echo-draft-engine.ts:60` | Echo receipts bind a committed history position. Desk's draft bridge exercises draft mutation. No lifecycle service or Echo tick is used here. |
| Keep `27d5c38c1d13858d60ec0750d72bccfd6d8c2ab9` | `README.md`, `docs/invariants/authenticated-reconstruction/README.md` | Keep supplies authenticated reconstruction and durable segments. SQLite provides fixture storage and transactions. No Keep identity, retention, or power-loss claim. |
| Ambyte `39345636c8b8fed4043ccff73382a8f68b5b526a` | `docs/topics/admission/README.md`, accepted typed pipeline ADR, original witness | Artifacts constrain executable semantics. The receiving host still enforces authority. This uses a synthetic operation and leaves Ambyte evidence untouched. |

_Table 1. Contracts inventoried before implementation._

Runtime is CPython 3.13.15 with SQLite 3.53.1 on Darwin arm64.
No packages are installed. [Remit input hashes](remit.sha256)
