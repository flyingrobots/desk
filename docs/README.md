# Desk documentation

Start with [installation and your first draft](../README.md). Choose a guide by what you want to do next.

| Guide | What you can do |
| --- | --- |
| [Workspace controls](topics/workspace/README.md) | Boot, the title screen, commands, cosmos, drafts, settings, and panels |
| [Connect an agent](topics/kittens/README.md) | Configure a Kitten, select a model and manage shared chat and speech |
| [Projects and shared tools](topics/projects/README.md) | Install the toolchain, fork revisions and publish a tool |
| [SDKs and lawpacks](topics/sdk-and-lawpacks/README.md) | Choose a compiler profile and install the optional Studio bundles |
| [Receipts and history](topics/records/README.md) | Inspect Echo events and locate the Parley-vous history stream |
| [Develop Desk](topics/development/README.md) | Rebuild the UI and trace a draft edit through Rust and WebAssembly |

_Table 1. Desk guides cover everyday use, project history and development._

## Design records

**Next milestone** · [Live Chat](topics/workspace/chat-first.md#delivery-order) keeps the title screen and makes one conversation work end to end. Start with [the all-pass test](topics/workspace/prompt-submission.md#first-live-check).

Use the [Echo System Design Pack](topics/development/echo-system-design-pack.md) to design a new system. For Desk, start with [session ownership](topics/workspace/session-lifecycle.md), [runtime systems](topics/workspace/warp-runtime.md), [external effects and rewind](topics/workspace/external-effects.md) and [Ambyte lawpacks](topics/sdk-and-lawpacks/warp-lawpacks.md).

See the [Music Studio proposal](topics/workspace/music-studio.md) for the arrangement graph, editable F8 workspace and live performance design.

See the [design and issue map](../audit/design-issues.md) for GitHub scope, prerequisites and gaps. Use the [implementation cards](../audit/warp-tasks.md) to pick a small, testable WARP task. The [WARP Drive review](../audit/warp-drive.md) separates explicit file transfers from future mounts.

The [RFCs and decisions](rfcs/) explain the design and include proposals that may still be under discussion. For project storage, read the [Ambyte project files proposal](rfcs/0011-ambyte-project-files.md) and its [acceptance decision](rfcs/adr-ambyte-project-files.md). For interactive patch review and the Gate G3 evidence transfer to Axio, read [RFC 0020 · Interactive Patches](rfcs/0020-interactive-patches.md) and the [RFC 0020 Gate G3 transfer manifest](rfcs/0020-g3-transfer-manifest.md).

## Colophon

Gemini 4 Hydrogen drafted the original index. Codex reorganized the guides on 2026-12-18. Pending human editorial review.
