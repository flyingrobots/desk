# Desk decisions for WARP Drive, Ambyte and Studio

James Ross ratified these five Editor’s Editions without amendment on December 18, 2026. The accepted decision records below establish their status and scope. Each linked RFC preserves the exact proposal as reviewed, including its original status and SHA-256 binding in the corresponding ADR.

| RFC | Decision record | First implementation check |
| --- | --- | --- |
| [0015 · WARP Drive](0015-warp-drive.md) | [Accepted](adr-warp-drive.md) | [W00 (`desk#34`)](https://github.com/flyingrobots/desk/issues/34) · Capture the UTF-8 BOM/CRLF byte fixture A and read an existing small attachment from the actual host as a project control (followed in W01–W06 and [W04 (`desk#44`)](https://github.com/flyingrobots/desk/issues/44) by the import-A, fork-C, observe-B round trip). |
| [0016 · Six projects from Ambyte](0016-ambyte-integrations.md) | [Accepted](adr-ambyte-integrations.md) | [A08 (`desk#59`)](https://github.com/flyingrobots/desk/issues/59) · Grant one outline, withhold its body and revoke access before a second disclosure. |
| [0014 · Agent capability discovery](0014-agent-capability-discovery.md) | [Accepted](adr-agent-capability-discovery.md) | [D13 (`desk#36`)](https://github.com/flyingrobots/desk/issues/36) · Compare the active parser, F6 and both authoring prompts (see [RFC 0014, Red to green](0014-agent-capability-discovery.md#red-to-green), Table 4). |
| [0012 · Witnessed Studio effects](0012-witnessed-studio-effects.md) | [Accepted](adr-witnessed-studio-effects.md) | [D18 (`desk#92`)](https://github.com/flyingrobots/desk/issues/92) · Verify a single note and repeat with the player missing. |
| [0013 · Studio numerical contract](0013-studio-numerical-contract.md) | [Accepted](adr-studio-numerical-contract.md) | [S01 (`studio#1`)](https://github.com/flyingrobots/studio/issues/1) · Pin units, boundary cases and the exact frame schedule (see [RFC 0013, §6 Release tests](0013-studio-numerical-contract.md#6-release-tests)). |

*Task keys (`W00`, `W04`, `A08`, `D13`, `D18`, `S01`) are local roadmap identifiers carried on the linked tracking issues (`D13` and `S01` map to the linked RFC test sections rather than appearing verbatim in RFC 0014 or RFC 0013).*

Start with WARP Drive. Its first version moves one explicitly selected UTF-8 file in either direction under a fresh name. Background synchronization and mounts remain separate decisions. Develop read-only provider operations and Studio repairs independently.

## Evidence

- [Linux transfer model](../../evidence/drive-model/README.md) with real filesystem operations and simulated grants and history.
- [Desk and Studio observations](../../evidence/README.md) with source pins, reproducers and limitations.
- [Outside-tick audit guide](../../audit/outside-echo-audit.md) — an unexecuted procedure for tracing observations, effects and replay (not a completed audit report).

The tests characterize the reviewed baseline. Ratification alone establishes no product behavior.
