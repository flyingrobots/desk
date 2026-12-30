# Desk decisions for WARP Drive, Ambyte and Studio

James Ross ratified these five Editor’s Editions without amendment on December 18, 2026. The accepted decision records below establish their status and scope. Each linked RFC preserves the exact proposal as reviewed, including its original status and SHA-256 binding in the corresponding ADR.

| RFC | Decision record | First implementation check |
| --- | --- | --- |
| [0015 · WARP Drive](0015-warp-drive.md) | [Accepted](adr-warp-drive.md) | W00 · Capture the UTF-8 BOM/CRLF byte fixture A and read an existing small attachment from the actual host as a project control (followed in W01–W06 / W04 by the import-A, fork-C, observe-B round trip). |
| [0016 · Six projects from Ambyte](0016-ambyte-integrations.md) | [Accepted](adr-ambyte-integrations.md) | A08 · Grant one outline, withhold its body and revoke access before a second disclosure. |
| [0014 · Agent capability discovery](0014-agent-capability-discovery.md) | [Accepted](adr-agent-capability-discovery.md) | D13 · Compare the active parser, F6 and both authoring prompts. |
| [0012 · Witnessed Studio effects](0012-witnessed-studio-effects.md) | [Accepted](adr-witnessed-studio-effects.md) | D18 · Verify a single note and repeat with the player missing. |
| [0013 · Studio numerical contract](0013-studio-numerical-contract.md) | [Accepted](adr-studio-numerical-contract.md) | S01 · Pin units, boundary cases and the exact frame schedule. |

Start with WARP Drive. Its first version moves one explicitly selected UTF-8 file in either direction under a fresh name. Background synchronization and mounts remain separate decisions. Develop read-only provider operations and Studio repairs independently.

## Evidence

- [Linux transfer model](../../evidence/drive-model/README.md) with real filesystem operations and simulated grants and history.
- [Desk and Studio observations](../../evidence/README.md) with source pins, reproducers and limitations.
- [Outside-tick audit](../../audit/outside-echo-audit.md) for tracing observations, effects and replay.

The tests characterize the reviewed baseline. Ratification alone establishes no product behavior.
