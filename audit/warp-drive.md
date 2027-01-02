# WARP Drive and Desk file transfers

**Review · 2027-01-01** · [Desk at 91e4d0a](https://github.com/flyingrobots/desk/tree/91e4d0a) · [WARP Drive changes since the Desk decision](https://github.com/flyingrobots/warp-drive/compare/63b1f9ebd38a3f22c7abe16bb4034cfe01ff6fb2...4b4eef70d8b03c621b4dce527d026af2162cbe87)

**Start with [Desk #34](https://github.com/flyingrobots/desk/issues/34).** Test one explicit transfer with three versions of a file. WARP Drive can now demonstrate a conflicting save. Its experimental mount still loses the file and its recovery records on unmount. Desk needs to explain an interrupted transfer after restart with the original directory gone.

## What changed upstream

The [Desk decision](../docs/rfcs/adr-warp-drive.md) dates to December 18. WARP Drive merged 36 pull requests between December 21 and 23. This review compares the code and recorded test results. It does not certify a mount on macOS.

| Capability | Evidence | Limit |
| --- | --- | --- |
| Two writers | The [G4a Linux run](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/docs/gates/G4a.md) passed 78 assertions at `250b747`. Open the same file twice at A. Save B through the first handle. Saving C through the second returns `ESTALE`. Reopening shows B. Each decision has a receipt. | Only `--experimental-in-memory-writes` saves on `fsync` or close. The [ordinary writable flag](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/crates/warp-drive-fuse/src/main.rs) still refuses writes. |
| A refused edit survives closing the file | [Recovery records](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/docs/topics/write-path-recovery/README.md) keep original bytes, proposed bytes and the receipt under `/.warp/intents/`. The mount reserves capacity before accepting a change. | The store is in memory. Keep was selected to store bytes durably. WARP Drive owns retention and records. Two records may still need the same bytes. [Restart recovery](https://github.com/flyingrobots/warp-drive/issues/76) remains open. |
| Safe acknowledgement | [Save operations](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/crates/warp-drive-fuse/src/operations.rs) share an Echo-issued session. The mount acknowledges a contiguous prefix of completed decisions. A refusal needs its recovery record first. | An unknown operation holds up acknowledgement. Running out of numbers blocks further saves. An ID confers no authority. |

The [workspace design](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/docs/design/echo-file-aperture-write-path.md#workspaces) gives processes in one workspace a shared view of unsaved changes. Two Kittens sharing it could overwrite each other before either proposed a save. For independent edits, give each a separate workspace based on the same admitted revision. Compare proposals against the committed view. Model workspace selection, Kitten identity, grants and target worldline separately. This is a design direction. [Workspace isolation](https://github.com/flyingrobots/warp-drive/issues/86) and [editor saves by replacement](https://github.com/flyingrobots/warp-drive/issues/97) remain open.

## What Echo already supplies

Desk’s [project host](../rust/project-host/Cargo.toml) pins Echo at `845b531`. [WARP Drive](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/Cargo.toml) pins `b8468ab` and [uses an in-memory aperture](https://github.com/flyingrobots/warp-drive/blob/4b4eef70d8b03c621b4dce527d026af2162cbe87/crates/warp-drive-fuse/src/sites.rs) for the experimental files. Echo at `af87db2` has a separate [runtime binding](https://github.com/flyingrobots/echo/blob/af87db2582173362ee3bc9efb15799531cf4ddbb/crates/echo-file-aperture-runtime/README.md) with a log for a fixed set of files and [restart cases](https://github.com/flyingrobots/echo/blob/af87db2582173362ee3bc9efb15799531cf4ddbb/crates/echo-file-aperture-runtime/tests/session_tests.rs). Its documented gaps include read authority, names and [decisions after an uncertain crash](https://github.com/flyingrobots/echo/issues/1837). Reissuing an uncertain export could write twice.

Require evidence from the [Echo-backed mount test](https://github.com/flyingrobots/warp-drive/issues/47) and [durable writes](https://github.com/flyingrobots/warp-drive/issues/73) before relying on a writable mount. Updating a dependency alone cannot establish those guarantees.

## How the Desk issues fit

- **Read a snapshot.** [Desk #159](https://github.com/flyingrobots/desk/issues/159) landed [confined read-only projection](../rust/project-warp/src/disk_projection.rs). Reuse its staging and byte limits where applicable. [#161](https://github.com/flyingrobots/desk/issues/161) and [#162](https://github.com/flyingrobots/desk/issues/162) cover Ambyte reads and project recovery.
- **Transfer one file.** [#45](https://github.com/flyingrobots/desk/issues/45) groups the [accepted RFC](../docs/rfcs/0015-warp-drive.md) work. For #34, import A, fork C, change the original to B outside Desk and publish C to a fresh name. Verify B stays untouched. In [#44](https://github.com/flyingrobots/desk/issues/44), recover A and C, their ancestry and B’s recorded digest with transfers disabled. Replay must perform zero external writes.
- **Mount or sync later.** [#7](https://github.com/flyingrobots/desk/issues/7) and [#27](https://github.com/flyingrobots/desk/issues/27) ask for broader authority. Keep them separate from the explicit transfer tests. A future decision must cover workspace grants, concurrent replacement, partial success and recovery. Neither the graph’s ready list nor a passing upstream probe expands Desk’s grant.

## Closure check · 2027-01-02

At Desk revision `91e4d0a`, the upstream changes satisfy no additional Desk issue in full. These checks distinguish the existing evidence from each issue’s acceptance criteria.

| Evidence available | Remaining acceptance check |
| --- | --- |
| Desk’s [Linux model](../evidence/drive-model/README.md#scope) records [six passes](../evidence/drive-model/results.txt), including a publication race and a crash after publication. It uses real files and simulated grants, edits and history. | For [#34](https://github.com/flyingrobots/desk/issues/34), reuse the A/B/C bytes and digests. Run the ordinary file control with the actual Desk, Ambyte and Echo builds. Exercise the transfer sequence, report the first failing operation and list unreached assertions. A reproduced failure can satisfy this issue. The successful restart belongs to #44. |
| WARP Drive G4a detects a stale save between two handles in one volatile mount. | [#27](https://github.com/flyingrobots/desk/issues/27) requires a Desk test that ingests a disk edit through WARP Drive and materializes an Echo commit back to disk with matching digests. #7 also requires CLI and drawer controls for read-only and writable mounts. |
| Desk tests [manifest reconstruction](../rust/project-warp/tests/disk_projection.rs#L896) and [attachment restart](../rust/project-host/tests/lifecycle.rs#L212) separately. | [#161](https://github.com/flyingrobots/desk/issues/161) requires compiled Ambyte to read both file types from the bound Echo tick through `echo.warp@1` and `echo.warp.atom@1`. Verify that the program cannot mutate or escape the projection or open host paths directly. Out-of-scope node and edge queries must return `FootprintLawViolation` without revealing existence or IDs. |
| The separate restart tests leave combined recovery unproved. | For [#162](https://github.com/flyingrobots/desk/issues/162), remove derived caches and reopen from Echo history alone in a fresh process. Compare attachments, manifests, order, roots and Ambyte results across multi-tick replay. On corruption, tampering with history or provenance, or an atom over the byte limit, refuse the open, clear caches and block further reads and writes. Verify that no standalone `src/project-warp.ts` persistence path or `warp-receipts.jsonl` files remain on main. |

[Back to the design and issue map](design-issues.md)
