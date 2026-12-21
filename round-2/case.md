<!-- case-input-sha256: d58eb77ee1f05c8b03a92fdb50e345bd889a37f485d6f134e0dd856224d1e9d2 -->

# Case desk-pr-140-2026-12-21-r3

Decision: READY.

## Case header

```json
{
  "acceptance_criteria": [
    "Diff isolation: three-dot PR diff (db3f8996115cb257c8b17857d8246d3492778922...11c8e0613ea1963374afef7108530f318ea0d6ff, merge-base 3f00cc2b72c61622d38e066042c741e8c8b07aaa, 112 files) and repair delta (0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff, 38 files) touch exclusively experiments/group-chat-graph-model/** (zero production Desk or shared Echo edits).",
    "Earning the release sentence ('The lie replays perfectly. Echo still rejects it.'): frozen browser-produced traces/bundles/lying-permissive/bundle.cbor demonstrates completed non-vacuous replay (16/16 W_chat + 2/2 W_director ticks, wrong focus 'agy' committed and reproduced, replay_self_consistent == true) and Check 7 semantic rejection (expected 'codex' vs observed 'agy') identically in native CLI and isolated pkg-verifier WASM, paired with P02 comparator control (replay_self_consistent == false), P05 live guard refusal, and durable tracked documentation/visual proofs in experiments/group-chat-graph-model/README.md.",
    "Non-suppressing 9-check verifier control flow (Echo-Gate-A1-Repair-Editors-Edition.md §3): Check 2 runs pure structural WAL + manifest-tip recovery (zero semantic parent lookup or derive_floor_award, and zero trailing frames after RuntimeStateDeltaRecorded) so Clean-WAL semantic/parent faults run Check 4/5 replay (replay_self_consistent == true) before Check 6/7 rejection.",
    "All 10 exact probes P01..P10 (§4), 32 normative invariants INV-01..INV-32, and Round 2 regressions P2-1..P2-6 pass across demo-kernel (39/39), verifier-wasm (8/8), and test-fault-harness (59/59) with zero #[ignore] attributes, zero self-attestation, and binary WASM export isolation across pkg/ (37 exports), pkg-verifier/ (12 exports), and pkg-test-harness/ (41 exports).",
    "Interactive browser Scene 04 rehearsal exports (both 2-click gate-a-session-1.bundle.cbor and 4-click gate-a-session-1-four-click.bundle.cbor) verify VERIFIED (exit 0) end-to-end through echo-presentation-verify and pkg-verifier WASM.",
    "Compliance of code, tests, CLI JSONL schemas/output, PR #140 governance disclosures/Footprint/review threads, and README.md with repository engineering standards (AGENTS.md, WORKFLOW.md, RUST.md, TESTING_STANDARDS.md, CLI_OUTPUT.md, DOCUMENTATION_STANDARDS.md, MARKDOWN.md)."
  ],
  "audience": [
    "maintainer (flyingrobots/desk)",
    "operator/verifier running echo-presentation-verify, pkg-verifier WASM, and verify-browser.mjs",
    "consumer/reader of experiments/group-chat-graph-model/"
  ],
  "authorized_actions": [
    "Inspect git ancestry, delta hunks, sealed WASM/CBOR/JSONL artifacts, and GitHub PR #140 metadata read-only",
    "Execute cargo fmt --check, 3-profile cargo clippy, 3-profile release cargo test (using isolated external --target-dir), wide-md --check, and CLI/WASM bundle parity checks",
    "Write machine-path-free CASE_FILE.md, REPORT.md, DECISION_CHECK.md, and case_post.json in the assigned case store"
  ],
  "authorized_tools": [
    "read_file",
    "write_file (case store only)",
    "run_command (strictly read-only on subject worktree)",
    "invoke_subagent (FRESH_AGENT Decision Checker)"
  ],
  "budget": {
    "stop_condition": "Stop when every Round 2 finding F-1..F-10, new delta surface, P01..P10 probe, and INV-01..INV-32 invariant is verified at 11c8e0613ea1963374afef7108530f318ea0d6ff and audited by a fresh Decision Checker.",
    "tier_reason": "Focused DELTA_ANCESTOR remediation re-examination of 9 bounded Round 2 findings (F-1..F-9) and 6 regression probes (P2-1..P2-6) with isolated 3-profile Cargo verification, CLI/WASM parity checks, and a FRESH_AGENT Decision Check."
  },
  "capabilities": {
    "bounded_execution": "SUPPORTED locally via isolated read-only CLI, Node v26 ESM WASM, cargo fmt, cargo clippy, and 3-profile release cargo test runs",
    "fresh_contexts": "SUPPORTED via invoke_subagent (used for FRESH_AGENT Decision Check)",
    "remote_operations": "Read-only GitHub REST/GraphQL inspection permitted; remote writes disabled",
    "same_agent_continuation": "SUPPORTED",
    "separate_worktrees": "Read-only subject checkout isolated from review case store and external Cargo target directory"
  },
  "case_id": "desk-pr-140-2026-12-21-r3",
  "evidence_locations": {
    "governing_spec_r2": "Echo-Gate-A1-Repair-Editors-Edition.md (sha256:0768043bb14160ae0db69c443faf8cf4334dd64044945e545d9d7a8be960b896)",
    "governing_spec_v2": "Echo-Gate-A1-Editors-Edition-v2.md (sha256:3a7a2b1ce03b051184542a0ad8c0845448844ed028995f43dcbf8cf069a3944f)",
    "round1_case": "desk-pr-136-2026-12-20-r1",
    "round2_case": "desk-pr-140-2026-12-20-r2",
    "subject_repo": "flyingrobots/desk (experiments/group-chat-graph-model/)"
  },
  "execution": {
    "isolation_limits": "Local POSIX user process directing all compiler and probe outputs to external case-owned scratch directories",
    "network_policy": "Read-only GitHub API metadata queries only; zero remote mutations",
    "shell_safety": "Use \\ls instead of ls; set -euo pipefail on scripts; literal paths only for any scratch cleanup",
    "subject_checkout_policy": "STRICTLY READ-ONLY (byte-for-byte retention of tracked sources and gitignored traces/, pkg*/, and rust-kernel/target/)"
  },
  "phase": "decision_check",
  "plain": true,
  "prior_case": {
    "case_id": "desk-pr-140-2026-12-20-r2",
    "reviewed_head": "0cd031284cc1e5ad82a88c20505180ca087c537b"
  },
  "requested_decision": "Determine under DELTA_ANCESTOR review_basis (0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff) against post-flyingrobots/desk#139 origin/main (db3f8996115cb257c8b17857d8246d3492778922, merge-base 3f00cc2b72c61622d38e066042c741e8c8b07aaa) whether repaired pull request flyingrobots/desk#140 at HEAD 11c8e0613ea1963374afef7108530f318ea0d6ff resolves all nine blocking Round 2 findings (F-1 through F-9, including HIGH finding F-2), graduates regression probes P2-1 through P2-6 without regressions across P01..P10 and INV-01..INV-32, earns 'The lie replays perfectly. Echo still rejects it.' without remaining code or documentation qualifications, and satisfies all recorded repository engineering standards.",
  "review_basis": {
    "from_head": "0cd031284cc1e5ad82a88c20505180ca087c537b",
    "method": "DELTA_ANCESTOR",
    "to_head": "11c8e0613ea1963374afef7108530f318ea0d6ff"
  },
  "review_series": "github:flyingrobots/desk/pull/136",
  "reviewer_basis": "FRESH_AGENT",
  "round": 3,
  "round_budget": 2,
  "scope": {
    "exclusions": [
      "Strictly read-only examination: zero mutations to the subject worktree, sealed traces/, or compiled target/",
      "No automated GitHub comments, formal reviews, pushes, or merges executed inside this subagent",
      "Production Desk floor mechanics merged separately in flyingrobots/desk#139 at db3f8996115cb257c8b17857d8246d3492778922"
    ],
    "in_scope": [
      "DELTA_ANCESTOR diff 0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff (38 files, 2972 insertions, 737 deletions under experiments/group-chat-graph-model/**)",
      "Full PR diff confinement check db3f8996115cb257c8b17857d8246d3492778922...11c8e0613ea1963374afef7108530f318ea0d6ff (112 files under experiments/group-chat-graph-model/**, 0 production Desk paths)",
      "Sealed compiled WASM packages (pkg/, pkg-verifier/, pkg-test-harness/), frozen browser bundles/traces (traces/), tracked visual proofs (docs/assets/*.png), and 3-profile release test suites",
      "PR #140 description, review threads, Footprint comment, and companion PR #139 merge boundary"
    ]
  },
  "sealed_basis": {
    "base": "db3f8996115cb257c8b17857d8246d3492778922",
    "companion_floor_pr_139_merge_commit": "db3f8996115cb257c8b17857d8246d3492778922",
    "gitignored_build_and_trace_artifacts_examined": {
      "live_rehearsal_2click_bundle_sha256": "6b9b96f8cb6fdb2322fbd78c1b7a93d03e7d229acf1cdd3c5023ad3bdba08118",
      "live_rehearsal_4click_bundle_sha256": "af2e11b6351112cd030defde5a4a4a1f7a9e86ac7c0556051076a93b5d74af82",
      "lying_permissive_bundle_sha256": "66b389badbeddf29fbbc547bb659ef72332702fccda24e43090acb3cb7aca7a2",
      "pkg_test_harness_wasm_sha256": "d25817769014dd22f5a0f68d7d70cfcb25e2413ff54cd18e4ea1bc1358290ee6",
      "pkg_verifier_wasm_sha256": "17fbbd1f15eb87c68a4020d954724c6f1b94e29148a1173d8846819710fcbd74",
      "pkg_wasm_sha256": "28488c8efe095d0f7004dee04d3789d00f1aa2cd6a2b2d41ae252a69f07c4763",
      "verify_run_manifest_sha256": "c3d70c240d074f0a9b1942f7cf86594021bce78093ca55257dc04453d27f2764",
      "verify_run_nonce": "gate-a1-20261221T002823Z-27378"
    },
    "governing_specs": {
      "editors_edition_v2_sha256": "3a7a2b1ce03b051184542a0ad8c0845448844ed028995f43dcbf8cf069a3944f",
      "repair_editors_edition_sha256": "0768043bb14160ae0db69c443faf8cf4334dd64044945e545d9d7a8be960b896"
    },
    "head": "11c8e0613ea1963374afef7108530f318ea0d6ff",
    "lockfiles": {
      "desk_package_lock_sha256": "8112ae76ed76675faa79e9890935992c94e656e60473c8d51b03568a76bc715e",
      "experiment_cargo_lock_sha256": "c279aaae4be2dd189262a66326214b1cb9605f4875cd014b6111d45bb6798f04",
      "experiment_cargo_toml_sha256": "56712c06a22b5254f30da9730b2703048d8ac827b1005e1526088feca8e31a9c"
    },
    "merge_base": "3f00cc2b72c61622d38e066042c741e8c8b07aaa",
    "pr_140_snapshot": {
      "body_sha256": "cbae31c37c2300dbfc3e901b076ade63cab6007b785666cd4f24e7fc29137a4d",
      "footprint_evaluated_head": "11c8e0613ea1963374afef7108530f318ea0d6ff",
      "title": "feat(group-chat): Echo WASM causal debugger, director worldline, and Gate A.1 9-check verifier"
    },
    "prior_reviewed_head": "0cd031284cc1e5ad82a88c20505180ca087c537b",
    "prior_reviewed_head_is_ancestor": true,
    "repository": "github.com/flyingrobots/desk",
    "round_budget_authorization": "Explicit in-session authorization from coordinator to run a strictly read-only DELTA_ANCESTOR re-review of 0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff after repairing Round 2 HIGH finding F-2 and MODERATE/LOW findings F-1, F-3..F-9.",
    "runtime_identities": {
      "cargo": "cargo 1.100.1 (3acc79c0c 2026-11-05)",
      "node": "v26.13.1",
      "python3": "Python 3.13.15",
      "rustc": "rustc 1.100.1 (20ddd0171 2026-11-25)"
    },
    "untracked_non_ignored_inputs": "NONE",
    "working_tree_dirty": "NONE (git status --porcelain=v1 empty)"
  },
  "separation": {
    "author_overlap": "NONE",
    "context_isolation": "Front-office DELTA_ANCESTOR verification audited independently by a fresh subagent Decision Checker (FRESH_AGENT) with zero author overlap."
  },
  "target": {
    "base_branch": "origin/main@db3f8996115cb257c8b17857d8246d3492778922",
    "delta_range": "0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff",
    "github_pr": "flyingrobots/desk#140",
    "merge_base": "3f00cc2b72c61622d38e066042c741e8c8b07aaa",
    "pr_three_dot_range": "db3f8996115cb257c8b17857d8246d3492778922...11c8e0613ea1963374afef7108530f318ea0d6ff",
    "repository": "github.com/flyingrobots/desk"
  },
  "tier": "focused",
  "timestamp": "2026-12-21T00:46:00Z",
  "write_directory": "case-store:desk-pr-140-2026-12-21-r3"
}
```

## Findings reckoning

- CRITICAL: 0
- HIGH: 1
- MODERATE: 6
- LOW: 4
- INFORMATIONAL: 0
- UNKNOWN: 0

## Why READY is withheld

```json
[]
```

## Findings

```json
[
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-1",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): PresentationEvidenceBundleV1::decode_and_recover_structural_for_verifier (portable_bundle.rs#L211-L239) and Check 2 (verifier/check_compatibility.rs#L384-L386) now perform pure structural WAL + manifest-tip recovery without running cross-worldline parent lookup or derive_floor_award; restore_host.rs#L133-L141 enforces state_delta_idx + 1 == tx.frames.len() against trailing SchedulerTick frames; and fault_bridge/interventions.rs (Rows 3, 4, 5c, 9) invokes verify_bundle_against_policy directly. Verified by p2_2 and p2_4 in round2_gate_a1_repairs.rs.",
    "raised_by": "blind_pass",
    "severity": "MODERATE",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/portable_bundle.rs#L211-L239@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/restore_host.rs#L133-L141@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/verifier/check_compatibility.rs#L384-L386@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/fault_bridge/interventions.rs#L238-L563@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs#L148-L247@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-2",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally HIGH / REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): GateARehearsalSession::deliver_evidence (kernel/rehearsal.rs#L112-L115) defaults request_id to 'req-scene-04-verify'; TrustedVerificationPolicyV1::mint_scene_04_with_trajectory (verifier/policy.rs#L165-L371) and echo-presentation-verify mint-policy (src/bin/echo-presentation-verify.rs#L115-L138,#L243-L270) support --request-id and --director-clock-ms; and both frozen browser exports traces/bundles/gate-a-session-1.bundle.cbor (2-click) and traces/bundles/gate-a-session-1-four-click.bundle.cbor (4-click) verify VERIFIED (exit 0) identically in CLI and pkg-verifier WASM (verify-browser.mjs#L2331-L2356 and p2_1 / p2_5 in round2_gate_a1_repairs.rs#L118-L146,#L976-L1024).",
    "raised_by": "blind_pass",
    "severity": "HIGH",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/kernel/rehearsal.rs#L112-L115@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/verifier/policy.rs#L165-L371@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/bin/echo-presentation-verify.rs#L115-L138@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/verify-browser.mjs#L2331-L2356@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs#L118-L146@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-3",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): recover_chain::assemble_four_property_report (portable_bundle/recover_chain.rs#L180-L230,#L306-L319,#L404-L454) decodes DirectorObserveAwardVars and BoundFloorAwardEnvelopeV1, filters by cue_id and ObservationSlot mutation, enforces DirectorRequestBindingV1, RoundSelectorV1 ordinal (via is_applied_resolve_bids_with_floor_mutation) and consecutive_bots_before, BoundFloorAwardEnvelopeV1::canonical_digest, and full canonical FloorAwardV1 CBOR byte equality. Verified by p2_3 in round2_gate_a1_repairs.rs#L249-L319.",
    "raised_by": "moriarty",
    "severity": "MODERATE",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/recover_chain.rs#L180-L454@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs#L249-L319@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-4",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): Check 6 (verifier/check_parent_entry.rs#L148-L185), Check 8 (verifier/check_director_reexec.rs#L472-L480), and live causal projection (trusted_causal/wal_restore.rs#L305-L368) filter OP_DIRECTOR_OBSERVE_AWARD envelopes by expected cue_id and obs_node attachment write, and paginate past 32 director ticks. Verified by p2_4 and p2_6 in round2_gate_a1_repairs.rs#L324-L693,#L1196-L1228.",
    "raised_by": "blind_pass",
    "severity": "MODERATE",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/verifier/check_parent_entry.rs#L148-L185@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/verifier/check_director_reexec.rs#L472-L480@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/trusted_causal/wal_restore.rs#L305-L368@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs#L324-L693@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-5",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): headless.rs#L218 serializes cut_index via U64Str with additionalProperties: false in schemas/headless-step.schema.json#L6 (99/99 lines of headless --all and traces/headless.jsonl validate); headless --help and echo-presentation-verify --help (top-level and subcommands) emit descriptions, subcommand-accurate flags, and output/error schemas; --json/--human work in any position; empty args and verify --policy --help exit 2; and non-BrokenPipe stdout write failures (EFBIG) exit 1. Verified by p2_5 in round2_gate_a1_repairs.rs#L788-L1084.",
    "raised_by": "watson",
    "severity": "MODERATE",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/bin/headless.rs#L26-L303@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/bin/echo-presentation-verify.rs#L34-L780@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/schemas/headless-step.schema.json#L1-L45@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/schemas/headless-help.schema.json#L1-L24@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/schemas/presentation-verify-help.schema.json#L1-L28@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs#L788-L1084@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-6",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): experiments/group-chat-graph-model/README.md#L1-L205 presents the Gate A.1 release sentence, Table 1 (Honest vs P01 vs P02 vs P05), embedded Git-tracked visual proofs docs/assets/10-echo-cross-worldline-verifier-p01.png and docs/assets/11-live-consumer-guard-refusal.png, a pre-command [!WARNING] alert on destructive make verify / make clean targets, NODE_PATH / PLAYWRIGHT_MODULE prerequisites, and Listing 2–4 CLI workflows covering 2-click, 4-click (--director-clock-ms), and time-first (--arrival-order) policies.",
    "raised_by": "watson",
    "severity": "MODERATE",
    "sources": [
      "desk:experiments/group-chat-graph-model/README.md#L1-L205@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/docs/assets/10-echo-cross-worldline-verifier-p01.png@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/docs/assets/11-live-consumer-guard-refusal.png@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "REPORTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-7",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): PR flyingrobots/desk#140 body (sha256:cbae31c37c2300dbfc3e901b076ade63cab6007b785666cd4f24e7fc29137a4d) uses full flyingrobots/desk#126..#139 references, includes WORKFLOW.md §§103, 139, 142 multi-issue and human-maintainer merge-gate disclosures, accounts for all 11 Round 1 production-floor items merged in flyingrobots/desk#139 (db3f8996115cb257c8b17857d8246d3492778922), documents P01 vs P02 + P05 live guard refusal and minimal package.json dependencies, resolves all 5 Round 2 inline review threads, refreshes the Footprint comment to 11c8e0613ea1963374afef7108530f318ea0d6ff, and updates INV-07 in traces/invariant-evidence-ledger.json (note: PR body Table 1's parenthetical abridgment gloss says Checks #1/#3/#9 pass on all three runs, whereas Check #9 passes on Honest Execution and fails on P01/P02 against the honest director anchor, as shown accurately in README.md Table 8 and docs/assets/10-echo-cross-worldline-verifier-p01.png).",
    "raised_by": "watson",
    "severity": "MODERATE",
    "sources": [
      "github:flyingrobots/desk/pull/140 (body sha256:cbae31c37c2300dbfc3e901b076ade63cab6007b785666cd4f24e7fc29137a4d)",
      "github:flyingrobots/desk/pull/140#issuecomment-7896025543"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-8",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): Makefile#L39 enforces cargo fmt --all -- --check (verified exit 0); bridge.rs#L74-L99,#L433-L439 introduces SubjectCutBinding and AckDeliveryMode enums; lib.rs#L170-L185 takes arrival_order: &str ('evidence-first' | 'time-first'); and verify-browser.mjs#L3085,#L3095,#L3307-L3318 updates R2/R3 ledger commands to --test regressions_r1_to_r5 with an automated filesystem existence check across all --test targets.",
    "raised_by": "holmes",
    "severity": "LOW",
    "sources": [
      "desk:experiments/group-chat-graph-model/Makefile#L38-L42@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/bridge.rs#L74-L99@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/lib.rs#L170-L185@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/verify-browser.mjs#L3082-L3318@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-9",
    "mechanism": "REPAIRED AND VERIFIED AT 11c8e0613ea1963374afef7108530f318ea0d6ff (originally REQUIRED_REPAIR at 0cd031284cc1e5ad82a88c20505180ca087c537b): experiments/group-chat-graph-model/README.md#L5,#L41-L205 uses ISO-8601 datetime frontmatter (2026-12-20T00:00:00Z), sequential numbered captions (Tables 1–8, Figures 1–2, Listings 1–4) with takeaway sentences, separate command and JSON output blocks (Listings 2 and 3), a complete ## Colophon, and passes wide-md --check (0 would change, 1 unchanged, 0 failed).",
    "raised_by": "watson",
    "severity": "LOW",
    "sources": [
      "desk:experiments/group-chat-graph-model/README.md#L1-L205@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-10",
    "mechanism": "Retained Round 2 non-blocking follow-up: portable_bundle/cbor_codec.rs#L316-L381 (bounded upfront by 4 MiB MAX_PRESENTATION_BUNDLE_BYTES) runs validate_caps() after CanonicalValueV1 -> serde_json::Value -> Struct allocation and omits count caps on participant_seeds and the 3 acknowledgment_boundary vectors; bootstrap_room_engine (bootstrap.rs#L258-L285) accepts duplicate ParticipantSeed entries without altering W_chat state_root; schemas/presentation-verify-report.schema.json#L52 omits a description explaining bridge_diagnostics_stripped=false on pre-stripped bundles and omits additionalProperties: false on nested objects; and .badge { white-space: nowrap; } clips the right edge of the posture pill in docs/assets/11-live-consumer-guard-refusal.png.",
    "raised_by": "moriarty",
    "severity": "LOW",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/cbor_codec.rs#L316-L381@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/bootstrap.rs#L258-L285@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/schemas/presentation-verify-report.schema.json#L52@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/docs/assets/11-live-consumer-guard-refusal.png@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "CONFIRMED"
  },
  {
    "basis": [
      "SOURCE"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-11",
    "mechanism": "Pre-existing UI-inspector KernelPort::observe adapter edge case in rust-kernel/src/kernel/observe.rs#L31-L38 and #L251-L252 (also flagged in post-push bot review threads PRRT_kwDOWWiE1M7GyKyD and PRRT_kwDOWWiE1M7GyKyF; untouched by Gate A.1 TrustedGateA1Host, PresentationEvidenceBundleV1, echo-presentation-verify, or pkg-verifier WASM): when a direct programmatic caller of GroupChatKernel::observe supplies an unknown WorldlineId, resolve_worldline_name falls back to active_u.cursor.0 rather than returning INVALID_WORLDLINE, and evaluate_query_bytes resolves cut-scoped queries via CutQueryVars rather than binding or cross-checking request.coordinate when CutQueryVars are empty (shipping browser caller transport.js always supplies existing branch names, ObservationAt::Frontier, and populated CutQueryVars).",
    "raised_by": "front_office",
    "severity": "LOW",
    "sources": [
      "desk:experiments/group-chat-graph-model/rust-kernel/src/kernel/observe.rs#L31-L38@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/kernel/observe.rs#L251-L252@11c8e0613ea1963374afef7108530f318ea0d6ff",
      "desk:experiments/group-chat-graph-model/rust-kernel/src/observation.rs#L139-L152@11c8e0613ea1963374afef7108530f318ea0d6ff"
    ],
    "status": "CONFIRMED"
  }
]
```

## Rulings

```json
[
  {
    "finding_id": "F-1..F-9",
    "ruling": "All nine blocking Round 2 findings (HIGH finding F-2, MODERATE findings F-1 and F-3..F-7, and LOW findings F-8 and F-9) are verified resolved and WITHDRAWN at 11c8e0613ea1963374afef7108530f318ea0d6ff. Regression tests p2_1..p2_6 in experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs pass in release mode (59/59 test-fault-harness, 39/39 demo-kernel, 8/8 verifier-wasm, 0 ignored), cargo fmt --all -- --check and 3-profile cargo clippy -D warnings exit 0, wide-md --check exits 0, and both 2-click and 4-click interactive rehearsal bundles verify VERIFIED identically in native CLI and pkg-verifier WASM.",
    "ruling_id": "RUL-R3-1",
    "topic": "DELTA_ANCESTOR remediation verification across 0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff"
  },
  {
    "finding_id": "SENTENCE",
    "ruling": "EARNED WITHOUT REMAINING CODE OR DOCUMENTATION QUALIFICATIONS: Both Round 2 qualifications (F-1 Check 2 suppression on Clean-WAL non-award/invented-parent/self-parent bundles, and F-6 README.md narrative/visual-proof omission) are resolved at 11c8e0613ea1963374afef7108530f318ea0d6ff. Frozen browser-produced traces/bundles/lying-permissive/bundle.cbor (413,078 B, sha256:66b389ba...) produces deepStrictEqual VerificationReportV1 JSON across echo-presentation-verify CLI and isolated pkg-verifier WASM (Check 4 16/16 PASS, Check 5 2/2 PASS with wrong focus 'agy', replay_self_consistent=true, Check 6 PASS, Check 7 FAIL expected='codex' observed='agy', verdict=REJECTED), paired with P02 (replay_self_consistent=false) and P05 live guard refusal.",
    "ruling_id": "RUL-R3-2",
    "topic": "Unqualified earning of 'The lie replays perfectly. Echo still rejects it.' at 11c8e0613ea1963374afef7108530f318ea0d6ff"
  },
  {
    "finding_id": "F-10,F-11",
    "ruling": "F-10 (pre-allocation CBOR vector caps inside the 4 MiB outer limit, duplicate ParticipantSeed rejection, schema description polish, and minor badge clipping in figure 2) and F-11 (pre-existing UI-inspector GroupChatKernel::observe unknown-worldline cursor fallback and CutQueryVars coordinate resolution in kernel/observe.rs#L31-L38,#L251-L252, raised in post-push bot threads PRRT_kwDOWWiE1M7GyKyD and PRRT_kwDOWWiE1M7GyKyF outside Gate A.1 verifier/bundle scope) are both LOW / FOLLOW_UP items that violate no acceptance criterion and do not prevent scoped READY under records.md. Repository merge-gate handling of open GitHub review threads remains with the maintainer.",
    "ruling_id": "RUL-R3-3",
    "topic": "Classification of remaining LOW follow-ups and post-push bot review threads on kernel/observe.rs"
  }
]
```

## Path to READY

```json
[]
```

## Batched follow-ups

```json
[
  "F-10",
  "F-11"
]
```

## Probe triage

```json
[
  {
    "contract": "2-click and 4-click interactive browser rehearsal exports (gate-a-session-1) pass echo-presentation-verify and pkg-verifier WASM with VERIFIED (exit 0)",
    "disposition": "PROMOTE",
    "id": "P2-1",
    "linked_repairs": [
      "R-2"
    ],
    "origin": "Round 2 BP-A-1 interactive rehearsal export probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs (p2_1, p2_5) & verify-browser.mjs",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff (RED at 0cd031284cc1e5ad82a88c20505180ca087c537b -> GREEN at 11c8e0613ea1963374afef7108530f318ea0d6ff in CLI, pkg-verifier WASM, and Cargo tests)"
  },
  {
    "contract": "Clean-WAL non-award (§7 Row 4), invented-parent (§7 Row 5c), and W_director self-parent (§4.5) bundles pass Check 2 and Checks 4–5 (replay_self_consistent=true) and reject at Check 6/7",
    "disposition": "PROMOTE",
    "id": "P2-2",
    "linked_repairs": [
      "R-1"
    ],
    "origin": "Round 2 BP-A-2 Clean-WAL semantic/parent non-suppression probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs (p2_2) & src/fault_bridge/interventions.rs",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff (RED at 0cd031284cc1e5ad82a88c20505180ca087c537b -> GREEN at 11c8e0613ea1963374afef7108530f318ea0d6ff)"
  },
  {
    "contract": "Standalone decode_and_recover_read_only rejects Round 2 'agy' cross-round substitution and non-winner FloorAwardV1 metadata tampering",
    "disposition": "PROMOTE",
    "id": "P2-3",
    "linked_repairs": [
      "R-3"
    ],
    "origin": "Round 2 M-A-3 standalone decode_and_recover_read_only cross-round & metadata forgery probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs (p2_3)",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff (RED at 0cd031284cc1e5ad82a88c20505180ca087c537b -> GREEN at 11c8e0613ea1963374afef7108530f318ea0d6ff)"
  },
  {
    "contract": "Same-tick disjoint-cue unapplied decoy passes Checks 6 and 8 while trailing SchedulerTick frames after RuntimeStateDeltaRecorded fail Check 2",
    "disposition": "PROMOTE",
    "id": "P2-4",
    "linked_repairs": [
      "R-4",
      "R-1"
    ],
    "origin": "Round 2 BP-A-3 same-tick disjoint-cue decoy & trailing WAL frame probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs (p2_4)",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff (RED at 0cd031284cc1e5ad82a88c20505180ca087c537b -> GREEN at 11c8e0613ea1963374afef7108530f318ea0d6ff)"
  },
  {
    "contract": "100% of headless and echo-presentation-verify JSONL lines validate against schemas/*.schema.json; flag ordering, missing-value exit 2, and EFBIG stdout exit 1 hold",
    "disposition": "PROMOTE",
    "id": "P2-5",
    "linked_repairs": [
      "R-5"
    ],
    "origin": "Round 2 H-A-5 / M-A-9 / BP-A-4 CLI JSONL schema & EFBIG stdout error probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/round2_gate_a1_repairs.rs (p2_5)",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff (RED at 0cd031284cc1e5ad82a88c20505180ca087c537b -> GREEN at 11c8e0613ea1963374afef7108530f318ea0d6ff)"
  },
  {
    "contract": "Makefile clippy runs cargo fmt --check; gate-a1-ledger.json verifies --test targets; no-op OP_RESOLVE_BIDS cannot shift ordinals; live projection paginates >32 ticks; KernelPort::observe preserves refusal commit_hash and resolves ObservationAt::Tick by Echo tick",
    "disposition": "PROMOTE",
    "id": "P2-6",
    "linked_repairs": [
      "R-8"
    ],
    "origin": "Round 2 H-A-6 / BP-A-5 / M-F-1 / M-F-5 / EjD / EjH regressions",
    "suite": "experiments/group-chat-graph-model/Makefile, verify-browser.mjs, & rust-kernel/tests/round2_gate_a1_repairs.rs (p2_6)",
    "validation": "VALIDATED at 11c8e0613ea1963374afef7108530f318ea0d6ff"
  },
  {
    "contract": "Pre-allocation &CanonicalValueV1 collection-cap enforcement and duplicate ParticipantSeed rejection",
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P2-7",
    "linked_repairs": [
      "R-10"
    ],
    "origin": "Round 2 M-A-10 pre-allocation CBOR vector cap & duplicate ParticipantSeed probe",
    "suite": "experiments/group-chat-graph-model/rust-kernel/tests/portable_bundle_tests.rs (FOLLOW_UP)",
    "validation": "PROPOSED (batched with non-blocking FOLLOW_UP F-10)"
  }
]
```

## Coverage matrix

```json
[
  {
    "asserted_property": "Paginated causal_receipt_history cursor traversal (>32 ticks and page_size=1), PendingAck bridge retry/halt lifecycle, duplicate WAL submission deduplication, and same-tick cue_id decoy filtering all terminate and hold",
    "attempt_ids": [
      "M-A-2",
      "M-A-8",
      "BP-A-3",
      "p2_4",
      "p2_6"
    ],
    "code_or_log_reference": "desk:experiments/group-chat-graph-model/rust-kernel/src/verifier/check_parent_entry.rs#L148-L185@11c8e0613ea1963374afef7108530f318ea0d6ff; src/trusted_causal/wal_restore.rs#L305-L368; tests/round2_gate_a1_repairs.rs#L324-L693,#L1196-L1228",
    "material_untested_cases": "Browser requestAnimationFrame shot-playback cancellation under rapid tab visibility switches",
    "outcome": "PASSED (F-4 and M-F-5 verified resolved)",
    "row": "Polling or retry loops",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Frozen browser exports (honest, honest-time-first, agy-control, 2-click gate-a-session-1, and 4-click gate-a-session-1-four-click) verify VERIFIED across CLI and pkg-verifier WASM; gate-a1-ledger.json --test targets exist on disk",
    "attempt_ids": [
      "H-A-2",
      "BP-A-1",
      "p2_1",
      "p2_5"
    ],
    "code_or_log_reference": "desk:experiments/group-chat-graph-model/verify-browser.mjs#L2331-L2356,#L3307-L3318@11c8e0613ea1963374afef7108530f318ea0d6ff; tests/round2_gate_a1_repairs.rs#L118-L146,#L976-L1024",
    "material_untested_cases": "Real OS filesystem fsync power-loss recovery (inapplicable to InMemoryWalStore)",
    "outcome": "PASSED (F-2 and F-8 verified resolved)",
    "row": "Saved positive evidence",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Check 2 pure structural WAL recovery never suppresses Check 4/5 replay on semantic/parent faults; standalone decode_and_recover_read_only enforces selector ordinals and canonical FloorAwardV1 equality; 0 rules execute during WAL recovery; 3 WASM packages maintain symbol isolation",
    "attempt_ids": [
      "H-A-2",
      "H-A-3",
      "M-A-1",
      "M-A-3",
      "BP-A-2",
      "p2_2",
      "p2_3",
      "p2_6"
    ],
    "code_or_log_reference": "desk:experiments/group-chat-graph-model/rust-kernel/src/portable_bundle.rs#L211-L239@11c8e0613ea1963374afef7108530f318ea0d6ff; src/portable_bundle/recover_chain.rs#L180-L454; tests/round2_gate_a1_repairs.rs#L148-L319",
    "material_untested_cases": "In-place Playwright rerun skipped during read-only review to preserve sealed traces/verify-run-manifest.json",
    "outcome": "PASSED (F-1, F-3, and M-F-1 verified resolved)",
    "row": "Identity, switch, or readiness decisions",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Every JSONL line from headless and echo-presentation-verify validates against schemas/*.schema.json; leading --json/--human, missing flag values (exit 2), empty args (exit 2), BrokenPipe (exit 0), and EFBIG stdout write failures (exit 1) conform to CLI_OUTPUT.md",
    "attempt_ids": [
      "H-A-5",
      "M-A-9",
      "BP-A-4",
      "p2_5"
    ],
    "code_or_log_reference": "desk:experiments/group-chat-graph-model/rust-kernel/src/bin/echo-presentation-verify.rs#L34-L780@11c8e0613ea1963374afef7108530f318ea0d6ff; src/bin/headless.rs#L26-L303; tests/round2_gate_a1_repairs.rs#L788-L1084",
    "material_untested_cases": "Production Desk TUI commands outside experiments/group-chat-graph-model/",
    "outcome": "PASSED (F-5 verified resolved)",
    "row": "CLI and recovery commands",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "112-file PR diff confined 100% to experiments/group-chat-graph-model/**; cargo fmt --all -- --check, 3-profile cargo clippy -D warnings, 39/8/59 release tests (0 #[ignore]), wide-md --check, and WORKFLOW.md PR #140 disclosures pass",
    "attempt_ids": [
      "H-A-1",
      "H-A-6",
      "p2_5",
      "p2_6"
    ],
    "code_or_log_reference": "desk:experiments/group-chat-graph-model/Makefile#L38-L42@11c8e0613ea1963374afef7108530f318ea0d6ff; experiments/group-chat-graph-model/README.md#L1-L205@11c8e0613ea1963374afef7108530f318ea0d6ff; github:flyingrobots/desk/pull/140",
    "material_untested_cases": "Human editorial review of experiments/group-chat-graph-model/README.md (disclosed as pending)",
    "outcome": "PASSED with two non-blocking LOW follow-ups (F-10, F-11)",
    "row": "Repository conventions",
    "status": "EXERCISED"
  }
]
```

## Notes

```json
{
  "earning_the_sentence_assessment": {
    "release_sentence": "The lie replays perfectly. Echo still rejects it.",
    "summary": "Frozen browser-exported traces/bundles/lying-permissive/bundle.cbor (413,078 B, sha256:66b389ba..., blake3:18e56285...) re-executes 16/16 W_chat ticks and 2/2 W_director ticks with 0 discrepancies (reproducing wrong focus 'agy' on w0-lease-3, replay_self_consistent=true), passes Check 6 parent resolution at W_chat tick 16, and fails Check 7 award_semantics (expected='codex', observed='agy', verdict=REJECTED, exit 1) with deepStrictEqual JSON parity across native CLI and isolated pkg-verifier WASM (12 exports, 0 fault/producer/bridge symbols), paired with P02 (replay_self_consistent=false), P05 live pre-commit refusal, non-suppressing Check 2 structural recovery (F-1 resolved), and tracked README.md documentation and visual proofs (F-6 resolved).",
    "verdict": "EARNED_UNQUALIFIED_WITHIN_EXAMINED_SCOPE"
  },
  "executive_finding": "DELTA_ANCESTOR re-examination (0cd031284cc1e5ad82a88c20505180ca087c537b..11c8e0613ea1963374afef7108530f318ea0d6ff) against post-flyingrobots/desk#139 origin/main (db3f8996115cb257c8b17857d8246d3492778922, merge-base 3f00cc2b72c61622d38e066042c741e8c8b07aaa) confirms that all nine blocking Round 2 findings (F-1 through F-9, including HIGH finding F-2) are resolved and verified by executable evidence, with zero files modified outside experiments/group-chat-graph-model/** (112 PR files, 38 delta files) and zero #[ignore] tests across demo-kernel (39/39), verifier-wasm (8/8), and test-fault-harness (59/59). Both 2-click and 4-click interactive browser rehearsal exports verify VERIFIED (exit 0) identically in native echo-presentation-verify and isolated pkg-verifier WASM, and 'The lie replays perfectly. Echo still rejects it.' holds without remaining code or documentation qualifications. Two non-blocking LOW follow-ups (F-10 and F-11) remain; the examined change is READY."
}
```

Valid only for the recorded artifacts, environment, and examined scope. Reassess affected claims when these change.
