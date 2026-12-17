---
title: "RFC 0011 · Project files in the Ambyte standard library"
summary: "Give Ambyte programs and Desk agents one file API backed by forkable Echo attachments."
type: rfc
status: accepted
visibility: private
authors: [Codex]
created: 2026-12-17
related: [0006-desk-sdk-and-lawpack-architecture.md, 0010-authenticated-invocation-and-worker-isolation.md]
---

# RFC 0011 · Project files in the Ambyte standard library

**Accepted with four amendments.** See the [decision record](adr-ambyte-project-files.md). Give Ambyte a standard file lawpack. Let Echo decide whether a program may run against the files it names. Store every file, including the program itself, as an attachment on a WARP node. Keep existing confinement until a separate owner decision.

Ada saves `plan.ambyte`. Ben forks revision 1 as `forecast.ambyte` after Ada has already saved revision 2. Ben gets the exact program Ada wrote at revision 1. Echo can show which revision Ben used, who forked it and how both programs changed afterward. Desk never needs to create either file on the host filesystem.

## Contents

- [Decision](#decision)
- [The Ambyte API](#the-ambyte-api)
- [How Echo decides](#how-echo-decides)
- [What a fork preserves](#what-a-fork-preserves)
- [Compatibility](#compatibility)
- [Red to green](#red-to-green)
- [Appendices](#appendices)

The design separates three responsibilities, as Figure 1 shows.

```mermaid
mindmap
  root((Project files))
    Ambyte
      File types
      Read, write and fork
    Echo
      Check footprints
      Commit attachments
      Preserve ancestry
    Desk
      Bind actor and project
      Display revisions
      Compile selected source
```

_Figure 1. Ambyte defines what programs can ask for. Echo decides what happens. Desk supplies the project context._

The same contract should work in another Echo application without importing Desk’s chat protocol or tool catalog.

## Decision

Table 1 compares the three ways to give an agent a file.

| Approach | Benefit | Cost |
| --- | --- | --- |
| Keep a host file beside each project tick | Existing tools can open the copy | Replay must reconcile two representations. A host path needs separate access controls. |
| Add file commands to Desk chat | Small change to the agent interface | An Ambyte function cannot reuse a chat command. Desk would own a second path for saving source. |
| Add a standard lawpack backed by WARP attachments | Programs, agents and the editor share one history and one access decision | Requires compiler and runtime support for file operations and a migration path for old projects. |

_Table 1. Only the lawpack gives ordinary Ambyte code the same operations as the editor._

**Recommendation.** Approve the third option for project-local UTF-8 files. Start with read, create, replace and fork. Defer directory enumeration, deletion, host mounts and automatic import or export. A path such as `notes/plan.txt` names a key in the active project. It never names a location on the host.

## The Ambyte API

The proposed `std.files@1` lawpack owns the types, operations, footprint rules and budget obligations. Desk pins that dependency and makes its types available through the SDK, including `sdk.File`. The names and syntax in Listing 1 are illustrative. The pinned compiler has yet to demonstrate this interface.

```text
let original = files.read(input.source, input.revision);
let copy = files.fork(original.ref, input.destination);
return copy;
```

_Listing 1. The program chooses a revision and a destination. Echo supplies the project and actor._

An intent can have any name. The compiler derives file access from calls to the imported operations, including calls inside helpers. Naming an intent `fileWrite`, returning a record shaped like a file or printing a command conveys no authority.

### Values and operations

A `FilePath` is a bounded relative UTF-8 path. A `FileRef` identifies the project, logical file, revision and Echo commit. A `File` contains a reference and bounded UTF-8 text. References identify data. Echo checks authority each time a program uses one. Table 2 defines the proposed first release.

| Operation | Declared access | Result on success |
| --- | --- | --- |
| `read(path, revision)` | Read the selected attachment. Resolve an explicit `head` at admission. | The exact file and its immutable reference |
| `create(path, text)` | Check absence and write the new path | Revision 1 owned by the caller |
| `replace(ref, text)` | Read the current head and write the same path if the reference still matches | A successor attributed to the writer with ownership unchanged |
| `fork(ref, destination)` | Read the named revision and check absence at the destination before writing | Revision 1 owned by the caller with the selected revision as its parent |

_Table 2. A caller may fork a readable revision even when they lack replacement authority._

An empty file is valid. A missing file, stale reference and occupied destination produce distinct refusals. Desk may require a valid tool name for publication. That restriction belongs to the catalog. Saving a draft never compiles, publishes or executes it.

### Identity and authority

The creator is immutable for the lifetime of a file. Each revision records its own immutable author and parent. Ownership is a separate, changeable relationship. Echo checks current operation authority against the authenticated invocation and applicable grants. When Ada delegates replacement to Ben, Ada remains creator and owner, Ben authors the successor, and the grant conveys only its stated rights. Forking creates a new file with a distinct creator and owner.

### Transaction visibility

External heads resolve at admission. Each transaction has a private overlay. Reading head after creating or replacing a path returns the staged value. An explicit historical read still returns the requested committed revision. Other invocations see only committed state. A provisional reference is local to its transaction and cannot escape into stored data or another invocation. Echo validates the basis again and publishes all changes atomically. Only a successful commit materializes final references with Echo commit identities. Aborting invalidates every provisional reference.

### Saving source

Desk’s create, edit and fork actions call the same standard operations as an agent program. The editor can save incomplete Ambyte. Compilation reads a specific committed reference and binds its digest to the release. Editing a file later leaves the published executable unchanged. Comments stay anchored to their original revision and line.

## How Echo decides

Before running any program, Echo verifies the executable, its report, the lawpack and the authenticated invocation. The invocation fixes the actor, project and starting graph state. An agent cannot select a different project through input fields.

1. The compiler emits a bounded parametric footprint. For example, a fork reads `input.source @ input.revision`, writes `input.destination` and requires `absent(input.destination)`. Echo binds the expressions to authenticated invocation inputs before execution. Echo resolves the declared paths and references against the invocation’s project. If a destination depends on file contents and cannot be resolved before execution, refuse that invocation. A caller can submit a new invocation with an explicit destination.
2. Echo rejects absolute paths, empty components, dot components, backslashes, drive prefixes, control characters and foreign references. Use exact UTF-8 keys with no URL decoding, symlinks or host path resolution. A request for `../other/plan.ambyte` fails before the program starts.
3. Echo checks read access, current operation authority, expected revisions, destination absence and cumulative byte and execution budgets. Include name lookups and absence checks in the footprint. Charge for all declared reads and writes, including repeated calls.
4. During execution Echo checks observed graph access against the admitted footprint. At commit it checks the basis again. A mismatch, concurrent change or budget failure aborts the entire operation. A refusal may leave an audit record but publishes no file changes or partial result.

A file containing `rm -rf` contains text. The lawpack has no subprocess operation. Neither Desk nor Echo passes this text to a shell.

### What changes for agents

[The accepted worker decision](adr-authenticated-invocation-and-worker-isolation.md) binds an invocation to a dedicated worker. Keep filesystem confinement, authenticated invocation, provenance and delivery checks in force. An agent submits a program through that channel. Echo is the sole authority for its effects.

That claim requires an audit of every agent action. If an agent still has a direct host file tool, shell or unrestricted native plugin, that action can bypass Echo. A separate owner decision is required after demonstrating complete mediation across the adapter, compiler, verifier and runtime, including adverse paths. Successful file traces alone cannot establish this. Native workers with independent host access remain subject to the existing worker decision. This RFC grants no host access.

## What a fork preserves

Each project has a graph index from paths to file heads. Each immutable revision node carries the file bytes as a typed attachment. Echo records the actor, invocation, content digest and predecessor in the same causal history. Figure 2 shows why a fork must identify the selected commit.

```text
plan.ambyte r1 ──┬── plan.ambyte r2
                 └── forecast.ambyte r1 ── forecast.ambyte r2
```

_Figure 2. Both branches descend from the same attachment revision. Neither branch inherits later edits from the other._

The fork transaction reads the historical node, creates the destination and records a causal edge to that node. It advances the current project without rewinding unrelated files. The project tick can have a newer predecessor than the file revision being forked. A file fork does not duplicate the entire project worldline.

Echo commits the attachment, ancestry and path index atomically. Desk rebuilds its file list from committed graph state. Persistence may write Echo history to disk. It must never require a loose source copy or a parallel JSON file history to reconstruct the bytes. Retain ancestors reachable through forks even when the original path advances.

## Compatibility

[The current project adapter](../../src/node-project.ts) commits serialized events through an Echo text session and writes a source copy beside the tick. [The current SDK](../../sdk/desk.lawpack.json) advertises pure computation. [RFC 0006](0006-desk-sdk-and-lawpack-architecture.md) reserves live reads and effects for a separate decision. Approval here covers only the file operations in Table 2.

Keep existing lawpack and executable pins usable. Introduce a new SDK pin for programs importing files. Route old histories through the existing verifier, including its source-copy comparison. Import verified revisions in causal order, preserving original commit identities as provenance. Check bytes, authors, comments and fork parents before switching the project to graph reads. On interruption resume idempotently or leave the original history active. Never silently repair a mismatch or delete old evidence.

**Feasibility question.** Can the pinned Ambyte adapter lower these typed operations and can Echo recover their historical attachments after restart? Prove both before changing the default. If the compiler needs a new effect lowering, implement it at the Ambyte and Echo boundary. A Desk convention that interprets particular intent names would leave the standard library incomplete.

## Red to green

At Desk commit `37bc039`, the [SDK test](../../test/desk-sdk.test.mjs) failed against the installed kit with “type `sdk.File` has no compiler context fact”. The [project test](../../test/project.test.mjs) expected the loose source file to be absent and reported “Missing expected rejection.” These failures establish the starting point. Neither proves the proposed effect semantics.

Change the provisional identity intents in the red test to call the standard operations explicitly. Preserve the observable assertions. Run the revised tests red before implementing them. The first green result must include all of the following evidence.

- Compile and execute a real Ambyte program against the pinned lawpack. Read a second program’s saved source through the same API as ordinary text. Verify that an identity intent named `fileWrite` changes nothing.
- Reject traversal, foreign projects, undeclared reads and redirected writes. Show that preflight refusals never start the program. Show that a failed second write leaves the first file unchanged.
- Save two revisions, fork the first, edit both branches and restart. Recover exact bytes and causal edges from Echo history alone. Verify that neither source nor data needs a loose copy.
- Race two replacements against one reference. Exactly one commits. Refuse an unauthorized edit while allowing a fork. Verify bounds at the limit and one byte beyond it.
- Replay a legacy project, interrupt migration and resume. Detect a changed attachment or broken parent. Run a retained pure release with its original pin.
- Exercise delegated edits, read-your-writes, rollback and provisional reference invalidation. Keep confinement enabled.

**Implementation authorized.** Demonstrate independent edits and restart recovery before legacy migration.

## Appendices

### Colophon

James Ross supplied the design direction. Codex (GPT-6) drafted this proposal on 2026-12-17 against Desk `37bc039`. Review checks cover Markdown wrapping, local links and the Git diff. The API example is illustrative. End-to-end execution, migration and recovery remain unverified. James Ross approved the design with four amendments on 2026-12-17.
