---
title: "RFC 0015 · WARP Drive"
summary: "Bring one local file into Echo, fork it in Desk and export an exact revision without overwriting anyone’s work."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-18
related: [0011-ambyte-project-files.md, 0012-witnessed-studio-effects.md, adr-warp-drive.md]
---

# RFC 0015 · WARP Drive

**Editor's Edition · Proposed for review**

Ada imports `riff.ambyte` into Desk. Ben forks it, swaps the bass patch and asks Desk to export his version. While Ben works, Ada edits the original in her editor. Now there are three interesting things to listen to. WARP Drive should make it easy to keep all three.

Give Desk two commands. **Bring in** captures one selected file as a project revision. **Send out** publishes a chosen revision under a new name. Show the selected bytes and any existing comparison base before the user authorizes the transfer. A change on disk can prompt another comparison. It can never silently advance a project head.

## Decision

Keep [RFC 0011](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/0011-ambyte-project-files.md) intact. Project paths name Echo attachments. A separate local adapter handles disk access outside the tick. An Ambyte program may inspect a permitted snapshot and propose a bounded transfer. Desk authenticates the caller, grants the particular operation, runs the adapter and commits what the adapter observed. All UI, agent and CLI routes share that contract.

The first demonstration needs one existing trusted directory, two regular files and one real project. Defer mounts, ambient directory reads, recursive traversal, watchers, executable bits, binary artifacts, replacement, deletion, bidirectional synchronization and automatic compilation. A true mount would require decisions about partial writes, open handles, locks, renames and what a disconnected client can see. Two explicit commands give us a useful product while those questions remain open.

## What the user sees

| Moment | Desk shows | Choice |
| --- | --- | --- |
| Import | `Music/riff.ambyte → songs/riff.ambyte`, exact size, revision target and diff | Capture the selected bytes or cancel |
| External edit | Base A, disk B and Ben’s project revision C | Compare, import B under a new key or leave both alone |
| Export | `songs/ben.ambyte@2 → Music/riff-ben.ambyte`, destination must be absent | Approve that revision and name |
| Name taken | The destination already exists | Pick another name through a fresh request |
| Verification | The adapter read back C from the new file, with an observation time and receipt | Inspect evidence or open the copy manually |

*Table 1. The UI can use a friendly directory alias. The adapter alone knows its absolute location.*

## What an Ambyte program sees

Use the same SDK discovery rules as [RFC 0014](0014-agent-capability-discovery.md). The following signatures describe proposed values. The compiler must demonstrate a bounded representation before Desk advertises them.

| Value-level operation | Exact selection | Proposed result |
| --- | --- | --- |
| `drive.proposeImport` | Scoped preview token, expected capture digest, absent project key | An import proposal that only the bound host can resolve |
| `drive.proposeExport` | Immutable project revision, scoped destination token, condition `Absent` | A request to publish that revision under one new name |
| `drive.outcome` | Admitted result view for one visible request | Status, visible artifact reference, last confirmed stage and separate publication, sync and readback evidence |

*Table 2. A token names a selection authorized for display. It cannot open a file. Programs can ask for a narrower selection. They cannot enumerate siblings or choose a second destination.*

For the initial CLI, UI and Kitten routes, Desk builds the same proposal even when the user chooses the file manually. The human may see the approved alias and leaf. A Kitten receiving only an opaque reference cannot recover them. A program can generate a proposal without a grant. Dispatch requires a new host judgment. A standard project-file call continues to mean project storage only. [RFC 0016](0016-ambyte-integrations.md) makes a Remit decision and Graft view separately usable by authored code. Neither is a prerequisite for the first manual transfer.

### Worked transfer

1. W00 captures a byte fixture named A, including the UTF-8 BOM and CRLF. The project control reads an existing small attachment from the actual host. A missing compiler is a setup failure, distinguishable from an unimplemented import.
2. W01 binds a preview and a single-use request. W02 commits A. The agent forks A and saves C under its own authorship while the editor writes B on disk. A new, explicit comparison observes B without importing it. The project retains A and C. It can retain B’s permitted digest without keeping its contents.
3. W03 stages C for a new leaf. W05 handles interruption and W06 shows the comparison. If a competing writer takes that name, leave its bytes intact. If the machine stops immediately after publication, expose the last durable stage and reconcile. A later matching file alone cannot tell us who created it.
4. W07 compiles the three SDK examples and checks their results against the host request and observation formats. It can start after W01 and D13. A manual transfer must work without an authored program. W04 runs the same test on real Desk, Ambyte and Echo and verifies recovery without the original directory. The [six-check Linux model](../../evidence/drive-model/README.md) exercises file semantics and mocked history. It remains separate from the required product test. Before enabling a macOS backend, run the collision, crash, identity and durability cases on the actual supported macOS filesystem.

## One transfer, three records

The following names describe protocol values. The compiler and host still need implementations.

1. **Request.** Echo records a host-issued request ID, project, principal, invocation, direction, grant reference and epoch, adapter version, opaque root ID and generation, selected child name, explicit project key or immutable file reference, expected destination condition, content digest, byte count, budget and expiry. Bind each approval to the exact request digest. A caller cannot supply its own authority. One permission to import does not allow export, subsequent disclosure to a model or access to a sibling.
2. **Observation.** A trusted adapter reports an attempt ID, request digest, adapter identity, stage, permitted file identity evidence, measured byte count, SHA-256 of the exact bytes, outcome and any bounded diagnostic. Include a durability result for writes. Authenticate the report through a host-controlled channel. A digest establishes byte identity. The adapter supplies testimony about where it read or wrote them. Keep raw paths, file contents and credentials out of public logs.
3. **Commit.** Echo checks the request, witness, authority, budget and current basis. Bind the accepted observation to a unique terminal outcome. For a successful import, commit the immutable attachment, creator, author, parent, new head and origin evidence in one change set. The UI links the resulting commit and tick to the request. Export records its outcome separately from the project revision. No operation claims an atomic transaction across Echo and a filesystem.

Encode versioned manifests with deterministic CBOR, a fixed schema and domain-separated SHA-256 digests. Reject duplicate or unknown fields, undeclared versions, out-of-range integers and trailing data. Use exact UTF-8 payload bytes, preserving BOM and line endings. Keep the request digest independent of receipt timestamps and future commit identities. Bind the final receipt to the result commit externally to avoid hashing a record that must already contain its own hash.

### Who can read what

A human chooses the directory and allowed leaf in a trusted picker. The host creates an opaque, expiring binding to an open directory handle and its stable platform identity. Reopening a changed or unverifiable directory after restart requires a fresh grant. Tie approval to the displayed name, direction, project, recipient, size and exact bytes. Preview is itself a bounded, separately authorized read. Revealing text to an agent needs its own disclosure policy. Record an outline as an outline, with its policy and source digest. Never substitute Graft’s excerpt for the original bytes.

A Remit decision may support the host’s grant check. An Ambyte value, a file reference, a matching digest and an agent’s previous success convey zero additional authority. Recheck grants before external reads, before releasing a staged write and before admitting an import. Serialize revocation with release at the authority holder. If release wins the race, later revocation cannot retract the disk change. Preserve its observed outcome even when fresh content access is denied.

### Start with a narrow path contract

Use a trusted, private local directory with stable handles and supported filesystem semantics. Restrict the disk name to one ASCII component of 1–120 bytes, beginning with a letter or digit and otherwise containing letters, digits, period, underscore or hyphen. Refuse trailing periods, reserved device names, aliases under the target’s case and normalization rules, links, multiple hard links, special files and unrecognized filesystems. Resolve relative to the held directory handle, forbid following links and check the opened object. A string-prefix test or a previous directory listing is insufficient. If the backend cannot establish these guarantees, disable that operation on it.

Project keys remain separate and must satisfy `std.files@1`. Limit v1 to one UTF-8 payload of at most 64,000 bytes, including an empty file. Read at most one byte beyond the limit to detect overflow. Check the complete encoded budget, including any projected history and follow-up read, before admitting a transfer. The current adapter serializes history on every call. An import that would leave the next read over 8 MiB must refuse before mutation. The narrower active engine or policy limit always wins.

## Bring in

1. Capture one bounded file through the authorized handle. Record its volume and object identity, size and change markers before and after the read. Reopen the same name safely and compare identity and digest to the preview. A change, race or unavailable required identity yields `SourceChanged` or `UnsupportedSource`. These checks describe bytes observed during capture. Point-in-time coherence under concurrent writes requires a snapshot or a cooperating writer.
2. Seal the captured bytes under the approved digest. The host provides those exact bytes as bounded input to the verified import operation. Never reopen a live path inside Echo. At pilot admission require a new project key. A later successor operation would require a separate approval referencing the exact current head. Preserve creator and ownership on replacement. A stale head returns `ProjectAdvanced` with a fresh comparison available under separate read authority.
3. Use the real compiler and Echo attachment operations. Verify the origin witness and read back the attachment by immutable reference after commit. If the read fails, show the committed revision plus `ReadbackPending`. A retry looks up the existing commit by request ID. It cannot create another revision.

The pilot supports only the new-key branch. Refuse successor requests explicitly until the stale-head and authorization tests pass. If the current runtime cannot atomically bind the origin to the attachment, block the feature until it can.

## Send out

1. Resolve the exact revision at admission. Show its digest and approved destination. Require `Absent` at publication. If the project head subsequently moves, an approval explicitly tied to an older revision still selects those same bytes. A request conditioned on the current head must instead revalidate that condition at release or refuse.
2. Record intent durably before I/O. Reserve a single attempt, retain the source and write to a private sibling temporary file on the same filesystem. Use restrictive permissions, verify the staged byte count and digest, and sync file data. Refuse if the adapter cannot provide atomic create-if-absent publication. Ordinary check-then-rename can destroy a concurrent edit.
3. Revalidate the grant and root, durably mark the attempt released, then publish with a no-replace primitive. A collision is `DestinationOccupied` even for identical bytes. Sync the containing directory, reopen the destination safely and verify the published object identity, length and digest. Track publication, durability and readback separately. A failed sync after publication leaves `PublishedDurabilityUnknown`. A later edit yields `ChangedAfterPublish` where publication is known and new content is observed. Never restore the prior file automatically.
4. Commit the authenticated result in Echo. Replay rebuilds the project and historical receipts with the disk adapter disabled. It never republishes a file. A new export needs a new authorization.

### Recovery and disagreements

A durable request ID is unique within its project. Repeated identical submissions return the recorded state. A changed payload under a reused ID is refused. Store one serialized attempt record per ID, including staged identity, release and outcome, before acknowledging each phase. Reject late or mismatched attempts. An interrupted, unreleased stage can be discarded after proving ownership and quiescence. For a released attempt without a final receipt, reconcile using a fresh read grant and retained evidence. Matching bytes alone establish only `PresentMatching`. Without attributable publication evidence, retain `OutcomeUnknown`, even if the target is absent. A user could have moved or removed it. Never retry that write on startup.

Keep the last mutually verified digest as comparison base. A disk-only change offers a new import. A project-only change offers a new export. Two different successors open a three-way comparison. Equal bytes allow a fresh observation of equality while preserving both histories. A missing or unreadable source cannot imply deletion. If the base was evicted, explain `MissingRetention` and require a new comparison baseline. A failed export leaves its source revision intact.

## Where the other projects fit

| Evidence at the inspected revision | Design consequence |
| --- | --- |
| [Desk’s file decision](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/adr-ambyte-project-files.md) and [file host](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/bin/std-files.rs#L201-L205) | Keep ordinary edits, attribution and ancestry inside the existing project model. |
| [Desk adapter](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/project-files.ts#L57-L70) | Budget serialized history today. Fix unbounded history before widening imports. |
| [Echo graph lawpacks](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/topics/EchoWarpLawpack.md#L5-L15) | The read optic permits observation. Desk must restrict each caller’s read scope and provide independent write authority. |
| [Graft](https://github.com/flyingrobots/graft/blob/4b186787fa073a4393bc3d01e4c9921ee3e9400e/README.md) | Apply governed reads to a permitted immutable snapshot before passing an excerpt to a Kitten. |
| [git-cas file helper](https://github.com/git-stunts/git-cas/blob/2c9ea4d8b021b7cff4a9baf9ecd4e7ae9a4122a8/docs/API.md#L1055-L1072) | The helper can follow links within the base, allows last-rename-wins and omits fsync. Use verified asset streams as a byte source. Desk owns publication. |
| [git-warp](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/README.md) | Later expose links to bounded readings at named causal coordinates. Keep Echo commit, Git identity, causal coordinate and content digest distinct. |

*Table 3. These are proposed integrations. The local UTF-8 demonstration requires neither remote replication nor a second storage service.*

For larger assets, require a separate decision about retention. A candidate design retains and verifies a git-cas generation before referencing it from Echo. Interrupted cross-store publication needs an orphan reconciliation job. Never expose a staged handle as durable, let cache eviction remove required evidence or fall back to rereading the live disk during replay.

## Red to green

Start with the actual Desk CLI, compiler and Echo runtime in a disposable project and temporary local directory. An unavailable operation establishes the first red result. Exercise the real filesystem for publication and use controlled interruptions for each crash window. Keep the following evidence beside the release candidate.

| Test | Required observation |
| --- | --- |
| Round trip | Capture A, fork and edit C, change the original on disk to B, export C under a fresh name. With fresh read permission, observe B and C on disk. After cold restart with transfers disabled, verify A and C, their ancestry and the recorded digest of B. |
| Exact bytes | Empty, BOM, CRLF, multibyte and 64,000-byte inputs round-trip unchanged. Invalid UTF-8, 64,001 bytes and an over-budget next read cause no project mutation. |
| Name and identity | Link, changed directory, reserved name, case collision, unsupported backend and swapped source all refuse without touching an unapproved object. |
| Concurrent writers | Race two exporters to the same absent name. One publication wins and the other reports occupancy. Preserve a third party’s preexisting bytes even when identical. |
| Authority | Revoke after staging and before release. The destination remains absent. Revocation after publication leaves the historical result visible under appropriate access. |
| Recovery | Kill after intent, after staging, after release, after publication and before the outcome tick. Verify no automatic reissue, no fabricated attribution and no loss of committed history. |
| Disclosure | Grant the agent an outline and deny raw bytes. Confirm the hidden text is absent from prompts, logs, refusal messages and history projections. |
| Replay | Repeat one request, then reuse its ID with a different payload. Observe one effect and one refusal. Restore historical state without the adapter, original directory or live Git endpoints. |

*Table 4. Record input hashes, operation counts, grants, attempt IDs, tick identities, actual filesystem observations and test logs. A green unit suite alone cannot authorize enablement.*

## Appendices

### Colophon

Codex drafted this proposal on December 18, 2026. The examples describe acceptance criteria. No product implementation, execution evidence or owner approval is claimed.
