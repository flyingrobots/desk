<!-- case-input-sha256: e2fac83f706ebad0f6f016df928170706cb54f5f4e383f426a941cbd2e793477 -->

# Case desk-pr-139-2026-12-20-r2-6ea9c24

Decision: READY.

## Case header

```json
{
  "acceptance_criteria": [
    "Clean scope separation: 0 experiments/ paths in 3f00cc2b72c61622d38e066042c741e8c8b07aaa..6ea9c24747bf92e220d20de12aa207704820eb5c, with all Round 1 experiment items transferred to flyingrobots/desk#140.",
    "Complete resolution of Round 1 production-floor findings (F-4/R-3, F-5/R-4, F-9/R-9, F-10/R-10, F-13/R-13, F-15/R-15, F-17/R-17), Round 2 repairs (R-4r2, R-9r2, R-15r2, R-19, R-20), and diagnostic validation of promoted probes (P-6..P-9, P-12, P-19, P-20).",
    "Soundness of Desk floor mechanics, epoch cancellation, debounce boundaries, burst/turn isolation, post-recordTurn cancellation guards, full-burst mentionWindow() slicing, typing-indicator epoch ownership, and TUI state transitions across all 16 changed files.",
    "Accurate breaking-change disclosures (F4 / Local preview removal, automatic room admission & parallel [BID], defaultAgent semantics), pending-editorial-review notices, flyingrobots/desk#137 tracking reference, Repair Map accuracy, and current Footprint report.",
    "Compliance of changed TypeScript, tests, and documentation with ~/.agents/TYPESCRIPT.md, ~/.agents/TESTING_STANDARDS.md, ~/.agents/DOCUMENTATION_STANDARDS.md, and ~/.agents/WORKFLOW.md."
  ],
  "audience": [
    "maintainer (flyingrobots/desk)",
    "operator/consumer configuring ~/.config/desk/agents.json and using Desk group chat",
    "reviewer auditing carry-forward disposition from desk-pr-136-2026-12-20-r1 across PR #139 and PR #140"
  ],
  "authorized_actions": [
    "Read subject worktree, Round 1 and Round 2 case artifacts, PR #139/#136 metadata, and ~/.agents/* standards",
    "Execute tsc, node --test (including concurrent flake checks), adversarial Node v26 probes, RED reproductions, and P-12 mutation calibration inside isolated session scratch directories",
    "Prepare validated case.json, CASE_FILE.md, REPORT.md, case_post.json, formal_review.json, and findings.jsonl in session scratch directory"
  ],
  "authorized_tools": [
    "read_file",
    "write_file / edit_file (session scratch directory only)",
    "run_command (read-only on subject worktrees; writes bounded to session scratch directory)",
    "invoke_subagent (read-only research subagent for Section 5 blind pass)",
    "send_message (return report to coordinator)"
  ],
  "budget": {
    "stop_condition": "Stop when all 16 changed files, Round 1 and Round 2 repair verifications, RED/mutant calibrations, Section 5 fresh blind pass, f2f8172..6ea9c24 delta audit, and decision check are completed.",
    "tier": "focused",
    "tier_reason": "High-blast-radius public export removal (FloorMode), always-on external subprocess/HTTP bidding across all profiles, durable chat.jsonl turn attribution, FULL non-ancestor assessment at 8919aeb + Section 5 fresh blind pass + DELTA_ANCESTOR verifications at f2f8172 and 6ea9c24."
  },
  "capabilities": {
    "bounded_execution": "SUPPORTED locally via run_command writing exclusively to session scratch directory",
    "fresh_contexts": "SUPPORTED via invoke_subagent (used for Section 5 fresh blind code pass)",
    "remote_operations": "READ_ONLY gh api / gh pr view queries during review",
    "same_agent_continuation": "SUPPORTED via send_message",
    "separate_worktrees": "READ_ONLY subject worktree; isolated session scratch copies for tsc, Node suites, adversarial probes, and RED/mutant calibrations"
  },
  "case_id": "desk-pr-139-2026-12-20-r2-6ea9c24",
  "evidence_locations": {
    "prior_round1_case": "case:desk-pr-136-2026-12-20-r1",
    "prior_round2_cases": "case:desk-pr-139-2026-12-20-r2 (8919aeb) and case:desk-pr-139-2026-12-20-r2-repaired (f2f8172)",
    "round2_probes": "evidence/round2/round2_probes_6ea9c24.mjs, probe_a1_crash_6ea9c24.mjs, probe_a2c_e2e_6ea9c24.mjs",
    "standards_dir": "~/.agents",
    "subject_repo": "github.com/flyingrobots/desk (PR #139 worktree)"
  },
  "execution": {
    "isolation_limits": "Local POSIX user process; isolated scratch mirrors separate tsc, RED reproductions, and P-12 mutant calibration from subject worktrees",
    "network_policy": "Read-only GitHub metadata queries via gh; zero external LLM network calls during test/probe execution",
    "shell_safety": "set -euo pipefail on all file-writing scripts; command ls only; zero recursive deletes",
    "subject_checkout_policy": "STRICTLY READ-ONLY (subject worktrees untouched and verified clean)"
  },
  "phase": "issued",
  "plain": true,
  "prior_case": {
    "case_id": "desk-pr-139-2026-12-20-r2-repaired",
    "reviewed_head": "f2f81727863363a123176cbb600183677735668d"
  },
  "requested_decision": "Determine whether Pull Request flyingrobots/desk#139 (PR_FLOOR) at pinned HEAD 6ea9c24747bf92e220d20de12aa207704820eb5c cleanly separates production Desk floor mechanics from experiments/ (0 experiments/ paths), resolves all production-floor findings and probes from Baker Street Round 1 (desk-pr-136-2026-12-20-r1: R-3, R-4, R-9, R-10, R-13, R-15, R-17 and P-6..P-9, P-12) and Round 2 (desk-pr-139-2026-12-20-r2: R-4r2, R-9r2, R-15r2, R-19, R-20), introduces no regressions in the f2f8172..6ea9c24 inline-review delta, and satisfies repository standards (~/.agents/AGENTS.md, ~/.agents/WORKFLOW.md, ~/.agents/TYPESCRIPT.md, ~/.agents/TESTING_STANDARDS.md, ~/.agents/DOCUMENTATION_STANDARDS.md).",
  "review_basis": {
    "from_head": "f2f81727863363a123176cbb600183677735668d",
    "method": "DELTA_ANCESTOR",
    "to_head": "6ea9c24747bf92e220d20de12aa207704820eb5c"
  },
  "review_series": "github:flyingrobots/desk/pull/139",
  "reviewer_basis": "SEQUENTIAL_SELF_CHECK",
  "round": 2,
  "round_budget": 2,
  "scope": {
    "exclusions": [
      "No mutation of subject repository worktrees",
      "Experiment code under experiments/group-chat-graph-model/ (verified 0 changed paths in PR #139; transferred to flyingrobots/desk#140)",
      "No Reader export or recursive upkeep"
    ],
    "in_scope": [
      "git diff 3f00cc2b72c61622d38e066042c741e8c8b07aaa..6ea9c24747bf92e220d20de12aa207704820eb5c (16 files: README.md, docs/topics/kittens/README.md, docs/topics/workspace/README.md, 8 src/ files, 5 test/ files; +3394/-1295; 0 experiments/ files)",
      "Delta f2f81727863363a123176cbb600183677735668d..6ea9c24747bf92e220d20de12aa207704820eb5c (3 files, +57/-6: src/group-chat.ts, src/node-agents.ts, test/group-chat.test.mjs)",
      "All Round 1 items (F-1..F-18 / R-1..R-18 and P-1..P-18) and Round 2 items (F-19..F-22 / R-19..R-22 and P-19..P-20)",
      "PR #139 metadata, description tables, editorial/issue disclosures, and refreshed Footprint comment IC_kwDOWWiE1M8AAAAB1qKAyQ"
    ]
  },
  "sealed_basis": {
    "ancestry_chain": [
      "git merge-base --is-ancestor a1b256f71233f316be0a1d067c47e91aff5d86a7 8919aeb0bc70bb4f7222968c2b88736d75821ff5 -> exit 1 (non-ancestor cherry-pick; FULL basis applied at 8919aeb)",
      "git merge-base --is-ancestor 8919aeb0bc70bb4f7222968c2b88736d75821ff5 f2f81727863363a123176cbb600183677735668d -> exit 0 (DELTA_ANCESTOR)",
      "git merge-base --is-ancestor f2f81727863363a123176cbb600183677735668d 6ea9c24747bf92e220d20de12aa207704820eb5c -> exit 0 (DELTA_ANCESTOR)"
    ],
    "bakerstreetrc": "ABSENT at repository root",
    "base": "3f00cc2b72c61622d38e066042c741e8c8b07aaa",
    "checkout": "$TMPDIR/desk-pr-floor (read-only detached worktree)",
    "dist_verification": "Fresh tsc -p tsconfig.json compile into isolated scratch verified byte-for-byte identical to precompiled dist/ at 6ea9c24747bf92e220d20de12aa207704820eb5c (DIST_BYTE_IDENTICAL=yes)",
    "head": "6ea9c24747bf92e220d20de12aa207704820eb5c",
    "merge_base": "3f00cc2b72c61622d38e066042c741e8c8b07aaa",
    "pr_description_sha256": "142c3ddac3b9cc5f0b9967064c7f0ead31fb2598bd90efbff8b9d34ca53454ea",
    "prior_head_is_ancestor": true,
    "repository": "github.com/flyingrobots/desk",
    "runtime_identities": {
      "node": "v26.13.1",
      "python3": "Python 3.13.15",
      "typescript": "5.9.3",
      "wide_md": "wide-md (0 would change, 3 unchanged, 0 failed)"
    },
    "untracked_inputs_in_repo": "NONE",
    "working_tree_dirty": "NONE (git status --porcelain=v1 empty)"
  },
  "separation": {
    "author_overlap": "NONE (neither this reviewer context nor the fresh blind pass context authored any commit on PR #139)",
    "context_isolation": "Round 2 review subagent isolated from authoring coordinator; Section 5 fresh blind code pass ran in a separate read-only research subagent with zero access to prior findings, repair menus, probes, or PR comments."
  },
  "target": {
    "companion_experiment_pr": "flyingrobots/desk#140 (0cd031284cc1e5ad82a88c20505180ca087c537b)",
    "github_pr": "flyingrobots/desk#139",
    "range": "3f00cc2b72c61622d38e066042c741e8c8b07aaa..6ea9c24747bf92e220d20de12aa207704820eb5c",
    "repository": "github.com/flyingrobots/desk",
    "round_2_series_origin": "desk-pr-136-2026-12-20-r1 (a1b256f71233f316be0a1d067c47e91aff5d86a7, non-ancestor cherry-pick verified under FULL basis at 8919aeb0bc70bb4f7222968c2b88736d75821ff5)",
    "superseded_pr": "flyingrobots/desk#136 (CLOSED at a1b256f71233f316be0a1d067c47e91aff5d86a7)"
  },
  "tier": "focused",
  "timestamp": "2026-12-20T23:11:00Z",
  "write_directory": "case-store/desk-pr-139-2026-12-20-r2-6ea9c24"
}
```

## Findings reckoning

- CRITICAL: 0
- HIGH: 3
- MODERATE: 4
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
    "id": "F-4",
    "mechanism": "Repaired & WITHDRAWN (R-3): GroupChatRoom.generateAndPost (src/group-chat.ts#L840-L858@6ea9c24747bf92e220d20de12aa207704820eb5c) wraps await agent.generate(...) in try/catch/finally, suppressing AbortError on aborted/stale epochs, reporting active-epoch failures via optional onGenerateFailure, clearing typingAgentId only when this.currentEpoch === expectedEpoch, and resetting activeAbort = null and phase = \"idle\" so room.isBusy returns to false.",
    "raised_by": "moriarty",
    "severity": "HIGH",
    "sources": [
      "desk:src/group-chat.ts#L828-L877@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/group-chat.test.mjs#L560-L624@6ea9c24747bf92e220d20de12aa207704820eb5c"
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
    "mechanism": "Repaired & WITHDRAWN (R-4 + R-4r2): openAgents (src/node-agents.ts#L327-L331,#L698-L708@6ea9c24747bf92e220d20de12aa207704820eb5c) deletes implicit pendingRecorded prompt matching so userAlreadyRecorded = priorTurn !== undefined uses explicit turn correlation only, and rechecks if (cancelled) return; after recordTurn (#L498,#L518@6ea9c24747bf92e220d20de12aa207704820eb5c) before appending assistant entries to chat.jsonl; createDeskApp (src/desk-app.ts#L191-L199,#L410,#L596,#L640,#L671-L709@6ea9c24747bf92e220d20de12aa207704820eb5c) resets burst state across Ctrl+X, all-[PASS], MAX_CONSECUTIVE_BOTS=3, mid-debounce /tool commands, and zero-profile submissions, guards late recordUserTurn completions with burstGeneration, and keeps burstWindowOpen open through typing jitter; GroupChatRoom (src/group-chat.ts#L662@6ea9c24747bf92e220d20de12aa207704820eb5c) calls settleIdle (onRoundSettled) at MAX_CONSECUTIVE_BOTS=3.",
    "raised_by": "moriarty",
    "severity": "HIGH",
    "sources": [
      "desk:src/node-agents.ts#L327-L331@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/node-agents.ts#L496-L520@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/node-agents.ts#L698-L708@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/desk-app.ts#L191-L199@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/desk-app.ts#L595-L709@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/group-chat.ts#L659-L664@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/agents.test.mjs#L996-L1164@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/floor-modes.test.mjs#L987-L1127@6ea9c24747bf92e220d20de12aa207704820eb5c"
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
    "mechanism": "Repaired & WITHDRAWN (R-9 + R-9r2): GroupChatRoom.evaluateFloor (src/group-chat.ts#L713-L755@6ea9c24747bf92e220d20de12aa207704820eb5c) slices mentionWindow() across the complete active burst from burstStartIndex (preserving line-1 @mentions even in >15-line rapid-fire bursts while excluding cancelled/settled prior bursts) and filters unattemptedMentions against attemptedInCurrentBurst before checking unattemptedMentions.length > 0, falling back cleanly to parallel selectViaBidding once all addressed mentions have spoken or been attempted.",
    "raised_by": "moriarty",
    "severity": "MODERATE",
    "sources": [
      "desk:src/group-chat.ts#L713-L770@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/group-chat.test.mjs#L626-L676@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/group-chat.test.mjs#L757-L897@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/floor-modes.test.mjs#L914-L984@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-10",
    "mechanism": "Repaired & WITHDRAWN (R-10): parseFloorBid (src/group-chat.ts#L186-L333@6ea9c24747bf92e220d20de12aa207704820eb5c) extracts non-greedy fenced JSON blocks after preambles, balances leading JSON objects across embedded braces and trailing notes, and rejects digit/date-prefixed pass prose (verified by promoted probe P-8).",
    "raised_by": "moriarty",
    "severity": "MODERATE",
    "sources": [
      "desk:src/group-chat.ts#L186-L333@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/group-chat.test.mjs#L86-L108@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-13",
    "mechanism": "Repaired & WITHDRAWN (R-13): docs/topics/kittens/README.md#L23-L26@6ea9c24747bf92e220d20de12aa207704820eb5c discloses F4 / Local preview removal, automatic room admission, 15-message parallel [BID] sharing across all profiles, and optional defaultAgent fallback; openAgents (src/node-agents.ts#L720-L735@6ea9c24747bf92e220d20de12aa207704820eb5c) warns non-fatally in configError on stale defaultAgent while preserving valid profiles.",
    "raised_by": "watson",
    "severity": "MODERATE",
    "sources": [
      "desk:docs/topics/kittens/README.md#L23-L26@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/node-agents.ts#L720-L735@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/agents.test.mjs#L996-L1028@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "REPORTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-15",
    "mechanism": "Repaired & WITHDRAWN (R-15 + R-15r2): PR #139 cleanly separates the 16 production/test/doc files (0 experiments/ paths) from companion PR flyingrobots/desk#140 (closing superseded flyingrobots/desk#136), accurately maps every Round 1 and Round 2 floor repair and regression suite in the PR body, references flyingrobots/desk#137, includes pending-human-editorial-review notices in the PR body and touched doc colophons, and refreshes the single Footprint report (IC_kwDOWWiE1M8AAAAB1qKAyQ) at 6ea9c24747bf92e220d20de12aa207704820eb5c.",
    "raised_by": "watson",
    "severity": "LOW",
    "sources": [
      "github:flyingrobots/desk/pull/139#body",
      "github:flyingrobots/desk/pull/139#issuecomment-7895941321"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-17",
    "mechanism": "Repaired & WITHDRAWN (R-17): README.md#L20@6ea9c24747bf92e220d20de12aa207704820eb5c, docs/topics/kittens/README.md#L73@6ea9c24747bf92e220d20de12aa207704820eb5c, docs/topics/workspace/README.md#L21@6ea9c24747bf92e220d20de12aa207704820eb5c, and src/ui/chat-drawer.ts#L21@6ea9c24747bf92e220d20de12aa207704820eb5c align @both (codex+agy), zero-profile Enter workspace flash, and F6/F7/F8/F9/Ctrl+L shortcuts (wide-md --check clean).",
    "raised_by": "watson",
    "severity": "LOW",
    "sources": [
      "desk:README.md#L20@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:docs/topics/kittens/README.md#L73@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:docs/topics/workspace/README.md#L21@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-19",
    "mechanism": "Repaired & WITHDRAWN (R-19): createDeskApp.submitPrompt (src/desk-app.ts#L695-L707@6ea9c24747bf92e220d20de12aa207704820eb5c) catches recordUserTurn I/O failures inside pendingTurnChain and returns priorId, eliminating the Node v26 unhandled-rejection crash and allowing room bidding and @mention dispatch to proceed in-session.",
    "raised_by": "front_office",
    "severity": "HIGH",
    "sources": [
      "desk:src/desk-app.ts#L695-L707@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/floor-modes.test.mjs#L1096-L1108@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "ACCEPTED",
    "id": "F-20",
    "mechanism": "Repaired & WITHDRAWN (R-20): openTools (src/desk-app.ts#L561@6ea9c24747bf92e220d20de12aa207704820eb5c) guards if (model.agentRun?.running || room.isBusy) return [model, []], preventing F6 or /tools from clobbering active floor streaming chunks or leaving a blank Agent Output view.",
    "raised_by": "front_office",
    "severity": "MODERATE",
    "sources": [
      "desk:src/desk-app.ts#L560-L563@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:test/floor-modes.test.mjs#L1109-L1127@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "WITHDRAWN"
  },
  {
    "basis": [
      "SOURCE"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-21",
    "mechanism": "All configured profiles join roomAgents, while drawKittenStage (src/ui/torus-knot.ts#L369@6ea9c24747bf92e220d20de12aa207704820eb5c) and buttonAgents (src/desk-app.ts#L162@6ea9c24747bf92e220d20de12aa207704820eb5c) render at most 3 on-stage knots (.slice(0, 3)) and 2-channel speechRotation (src/desk-app.ts#L1074-L1081@6ea9c24747bf92e220d20de12aa207704820eb5c); 4th+ profiles still bid/reply and show typing… on the bottom bar. Non-blocking batched follow-up tracked alongside flyingrobots/desk#137.",
    "raised_by": "blind_pass",
    "severity": "LOW",
    "sources": [
      "desk:src/ui/torus-knot.ts#L368-L418@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/desk-app.ts#L162@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:docs/topics/kittens/README.md#L73@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "CONFIRMED"
  },
  {
    "basis": [
      "SOURCE",
      "EXECUTED"
    ],
    "disposition": "FOLLOW_UP",
    "id": "F-22",
    "mechanism": "Low-severity cleanup items (note: filteredSources turn-alignment BP-F-3 was already fixed in src/node-agents.ts#L394@6ea9c24747bf92e220d20de12aa207704820eb5c): (a) mentionedSpeaker (src/agents.ts#L69@6ea9c24747bf92e220d20de12aa207704820eb5c) and hitTestKittenSlot (src/ui/torus-knot.ts#L333@6ea9c24747bf92e220d20de12aa207704820eb5c) are unreferenced exports left after F4 removal; (b) agentColor(id) is called without profiles on reply flashes and chat-drawer entries (src/desk-app.ts#L1662,#L1665@6ea9c24747bf92e220d20de12aa207704820eb5c, src/node-chat.ts#L326@6ea9c24747bf92e220d20de12aa207704820eb5c); and (c) parseFloorBid (src/group-chat.ts#L289@6ea9c24747bf92e220d20de12aa207704820eb5c) checks \\bpassing\\b before unbracketed BID: N - ... (bracketed [BID N] ... succeeds).",
    "raised_by": "blind_pass",
    "severity": "LOW",
    "sources": [
      "desk:src/agents.ts#L69-L73@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/ui/torus-knot.ts#L333-L350@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/desk-app.ts#L1662-L1665@6ea9c24747bf92e220d20de12aa207704820eb5c",
      "desk:src/group-chat.ts#L285-L303@6ea9c24747bf92e220d20de12aa207704820eb5c"
    ],
    "status": "CONFIRMED"
  }
]
```

## Rulings

```json
[
  {
    "finding_id": "REVIEW_BASIS",
    "ruling": "Because cherry-picked 8919aeb0bc70bb4f7222968c2b88736d75821ff5 did not descend from Round 1 head a1b256f71233f316be0a1d067c47e91aff5d86a7, Round 2 opened under review_basis = FULL with explicit disposition of all 30 Round 1 items plus a fresh Section 5 blind code pass, issuing CHANGES_REQUIRED at 8919aeb. Linear ancestor repair commits f2f81727863363a123176cbb600183677735668d and 6ea9c24747bf92e220d20de12aa207704820eb5c were then verified under DELTA_ANCESTOR.",
    "ruling_id": "RUL-R2-1",
    "topic": "FULL review basis at 8919aeb followed by DELTA_ANCESTOR verifications at f2f8172 and 6ea9c24"
  },
  {
    "finding_id": "DECISION",
    "ruling": "All nine production-floor blocking findings across Round 1 and Round 2 (F-4, F-5, F-9, F-10, F-13, F-15, F-17, F-19, F-20) and inline cancellation/mention-window/typing-ownership checks are verified repaired and WITHDRAWN at 6ea9c24747bf92e220d20de12aa207704820eb5c (153 passing Node tests, 0 failed, diagnostic RED/GREEN and P-12 mutant calibration verified, wide-md --check clean, 0 experiments/ paths, current Footprint report). Only two non-blocking LOW FOLLOW_UP items (F-21, F-22) remain.",
    "ruling_id": "RUL-R2-2",
    "topic": "Separate repaired-head READY decision at 6ea9c24747bf92e220d20de12aa207704820eb5c"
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
  "F-21",
  "F-22"
]
```

## Probe triage

```json
[
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-6",
    "linked_repairs": [
      "R-3"
    ],
    "suite": "test/group-chat.test.mjs#L560-L624@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED on 9108870, GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  },
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-7r2",
    "linked_repairs": [
      "R-9",
      "R-9r2"
    ],
    "suite": "test/group-chat.test.mjs#L626-L676,#L757-L897@6ea9c24747bf92e220d20de12aa207704820eb5c & test/floor-modes.test.mjs#L914-L984@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED on 9108870 & 8919aeb, GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c, including 17-line burst & typing ownership)"
  },
  {
    "disposition": "PROMOTE",
    "id": "P-8",
    "linked_repairs": [
      "R-10"
    ],
    "suite": "test/group-chat.test.mjs#L86-L108@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED on 9108870, GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  },
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-9r2",
    "linked_repairs": [
      "R-4",
      "R-4r2"
    ],
    "suite": "test/agents.test.mjs#L996-L1164@6ea9c24747bf92e220d20de12aa207704820eb5c & test/floor-modes.test.mjs#L987-L1127@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED on 9108870 & 8919aeb, GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  },
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-12",
    "linked_repairs": [],
    "suite": "test/group-chat.test.mjs#L678-L755@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (deliberate post-callback epoch-guard mutant KILLED with 4 !== 3; GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  },
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-19",
    "linked_repairs": [
      "R-19"
    ],
    "suite": "test/floor-modes.test.mjs#L1096-L1108@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED exit-1 crash on 8919aeb, GREEN exit-0 at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  },
  {
    "disposition": "MINIMIZE_THEN_PROMOTE",
    "id": "P-20",
    "linked_repairs": [
      "R-20"
    ],
    "suite": "test/floor-modes.test.mjs#L1109-L1127@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "validation": "VALIDATED (diagnostic RED stream clobber on 8919aeb, GREEN at 6ea9c24747bf92e220d20de12aa207704820eb5c)"
  }
]
```

## Coverage matrix

```json
[
  {
    "asserted_property": "1499/1500ms, 300ms, and 400ms debounce boundaries, TTS/flash hold release, 120-trial property test, concurrent shuffled-seed runs, generate() rejection recovery, follow-up bidding after partial mention decline, and epoch-owned typing cleanup",
    "attempt_ids": [
      "P-6",
      "P-7r2",
      "P-12",
      "Flake-Gate"
    ],
    "code_or_log_reference": "desk:src/group-chat.ts#L540-L892@6ea9c24747bf92e220d20de12aa207704820eb5c; desk:test/group-chat.test.mjs#L560-L897@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "material_untested_cases": "OS wall-clock SIGTERM->2000ms SIGKILL process-group race under extreme host CPU starvation",
    "outcome": "HELD across 153 passing Node tests and concurrent shuffled runs",
    "row": "Polling or retry loops",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Explicit priorTurn correlation, burstGeneration token guard, post-recordTurn cancellation guard, burst reset across Ctrl+X / all-[PASS] / 3-bot ceiling / mid-debounce /tool, and non-crashing recordUserTurn failure recovery",
    "attempt_ids": [
      "P-9r2",
      "P-19",
      "Probe-A1",
      "Probe-A2"
    ],
    "code_or_log_reference": "desk:src/desk-app.ts#L191-L199,#L595-L709@6ea9c24747bf92e220d20de12aa207704820eb5c; desk:src/node-agents.ts#L327-L331,#L496-L520,#L698-L708@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "material_untested_cases": "Multi-process concurrent external writers appending to the same chat.jsonl file",
    "outcome": "HELD (0 unhandled rejections, 0 turn hijacks across answered, unanswered, and 3-bot-ceiling probes)",
    "row": "Saved positive evidence",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "parseFloorBid natural LLM bid parsing, stale defaultAgent tolerance, full-burst mentionWindow() routing (>15 lines), mixed-case profile matching, and F6/openTools stream protection while floor is busy",
    "attempt_ids": [
      "P-8",
      "R-13",
      "P-20",
      "Probe-A3",
      "Probe-A5"
    ],
    "code_or_log_reference": "desk:src/group-chat.ts#L186-L478,#L713-L770@6ea9c24747bf92e220d20de12aa207704820eb5c; desk:src/desk-app.ts#L560-L563@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "material_untested_cases": "Live OpenAI/LM Studio HTTP /models discovery over network",
    "outcome": "HELD (2 non-blocking LOW FOLLOW_UP items F-21 and F-22 recorded)",
    "row": "Identity, switch, or readiness decisions",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Settings agentConfigError recovery message on stale defaultAgent, zero-profile workspace prompt guidance, and TTS failure F2 recovery guidance",
    "attempt_ids": [
      "R-13",
      "R-17"
    ],
    "code_or_log_reference": "desk:src/node-agents.ts#L728@6ea9c24747bf92e220d20de12aa207704820eb5c; desk:src/ui/settings.ts#L98@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "material_untested_cases": "Interactive Kokoro uv tool download over live internet",
    "outcome": "HELD",
    "row": "CLI and recovery commands",
    "status": "EXERCISED"
  },
  {
    "asserted_property": "Strict tsc compile, dist byte parity, 153 passing Node tests, wide-md --check, 0 experiments/ paths, accurate PR #139 disclosures, and refreshed Footprint comment",
    "attempt_ids": [
      "TSC-DIST-CHECK",
      "WIDE-MD",
      "R-15r2"
    ],
    "code_or_log_reference": "github:flyingrobots/desk/pull/139; desk:tsconfig.json@6ea9c24747bf92e220d20de12aa207704820eb5c",
    "material_untested_cases": "Optional DESK_PURE_TOOLS_TEST / DESK_SDK_TEST / DESK_JIM_ROOT external-toolchain integration suites (19 pre-existing env-gated skips)",
    "outcome": "HELD",
    "row": "Repository conventions",
    "status": "EXERCISED"
  }
]
```

## Notes

```json
{
  "decision_check": {
    "author_overlap": "NONE",
    "checked_ids": [
      "F-4",
      "F-5",
      "F-9",
      "F-10",
      "F-13",
      "F-15",
      "F-17",
      "F-19",
      "F-20",
      "F-21",
      "F-22",
      "P-6",
      "P-7r2",
      "P-8",
      "P-9r2",
      "P-12",
      "P-19",
      "P-20",
      "RUL-R2-1",
      "RUL-R2-2",
      "DECISION"
    ],
    "fresh_blind_pass_basis": "Fresh read-only research subagent (plain: true, zero prior exposure) executed at 8919aeb; resulting findings incorporated and verified at f2f8172 and 6ea9c24",
    "recommendation": "issue as drafted",
    "result": "21/21 HOLDS; 0 open CRITICAL/HIGH/MODERATE or REQUIRED_REPAIR obligations; READY holds for examined scope",
    "reviewer_basis": "SEQUENTIAL_SELF_CHECK"
  },
  "out_of_scope_transferred_to_pr_140": {
    "companion_pr": "flyingrobots/desk#140 (0cd031284cc1e5ad82a88c20505180ca087c537b)",
    "transferred_round1_findings": [
      "F-1",
      "F-2",
      "F-3",
      "F-6",
      "F-7",
      "F-8",
      "F-11",
      "F-12",
      "F-14",
      "F-16",
      "F-18"
    ],
    "transferred_round1_probes": [
      "P-1",
      "P-2",
      "P-3",
      "P-4a",
      "P-4b",
      "P-5",
      "P-10",
      "P-11"
    ],
    "transferred_round1_repairs": [
      "R-1",
      "R-2",
      "R-5",
      "R-6",
      "R-7",
      "R-8",
      "R-11",
      "R-12",
      "R-14",
      "R-16",
      "R-18"
    ],
    "verified_experiments_paths_in_pr_139": 0
  }
}
```

Valid only for the recorded artifacts, environment, and examined scope. Reassess affected claims when these change.
