# RFC 0010 bounded invocation experiment

December 17, 2026 · Synthetic fixture · Owner review

The isolated trial observed a real deterministic worker, a distinct
signing verifier and a separate offline observer in a disposable Debian 12
arm64 VM. Its post-authorization challenge dependency, offline verification
and cold evidence recovery passed. The native production bridge remains
open. The unprivileged launch host and trusted provisioner are experimental
Python controls. Echo persistence and recovery use the existing native Rust
carrier on macOS, so this run does not establish a single Linux-native Desk
composition root.

The ratified RFC is identified by SHA-256
`499304f065145bb89b82492f186e4f0c4974fe249c86fa56929c7a12cb5193d9`.
The owner decision and separate experimental authorization are recorded
in the [ADR](../../docs/rfcs/adr-authenticated-invocation-and-worker-isolation.md).

## Roles and observed isolation

The trusted root provisioner selected the executable and created one
private sequenced-packet socket pair per attempt. It started the worker
inside isolated mount, PID and network namespaces, and assigned the other
endpoint exclusively to the unprivileged launch host. It persisted
dispatch before spawn and the spawn observation before forwarding the
transcript. The launch host and verifier trust the provisioner's account of
OS launch and channel events. The verifier independently checks exact
materials, the attempt and the supplied transcript. The signature does not
independently corroborate the provisioner's OS account.

The worker used a read-only runtime mount, private root, separate UID,
zero effective capabilities, no-new-privileges and a seccomp allowlist
after bootstrap. Controls denied further process creation, an Internet
socket, an unrelated path and access to an unused channel descriptor.
The launch host, observer and worker UID controls all received EACCES
for the verifier key, process environment and memory, open key descriptor,
and signer input descriptor. Direct signing attempts failed. The actual
confined worker also recorded denials when accessing the key and verifier
process path. The verifier used its own Ed25519 key to sign ten judgments.
The observer checked its independently pinned public-key digest and
verified exact signed judgment bytes. Test key material was never exported.

These are positive custody observations for the three tested unprivileged
roles. Root and the VM kernel are trusted. Tests do not establish exhaustive
isolation or production key provisioning. The VM was provisioned from a
Debian release selector, not an exported immutable image digest. The bundle
pins the measured kernel, packages, executable and source hashes.

## Independently specified controls

| Criterion | Independent expected outcome | Observed |
| --- | --- | --- |
| Genuine delivery and work | Verified acknowledgment over exact members. A separate fresh release challenge, attributed start, and exact independently computed result. | Two independent successful invocations returned supported. |
| Precomputed or stale answer | A result using the acknowledgment challenge instead of the released work challenge cannot validate. | Contradicted. |
| Missing or altered attachment | Verifier refuses an acknowledgment without the required exact bytes. Host withholds the challenge. | Both refused before release. |
| Denial and decline | A denied grant or explicit decline withholds the work challenge. | Both withheld. |
| Acceptance followed by revocation | Keep verified delivery, acknowledgment, explicit acceptance and historical authorization at cut 1. Deny current authority at cut 2 before work release. | The host reported the accepted, authorized checkpoint before the controller sent the revocation. No work challenge was sent. The worker confirmed it stopped before start. |
| Partial worker frame | Leave acknowledgment unresolved. No work release. | Unresolved. |
| Whole-bundle substitution | Preserve authentic historical validity for the other invocation. Leave requested acknowledgment unknown. | Passed with independently retained expectations. |
| Changed acknowledgment challenge or wrong channel | An altered transcript fails its binding. A broker report for a different channel fails verifier checks. | Rejected transcript and signed verifier refusal. |
| Untrusted verifier pin | Leave acknowledgment unknown. | Rejected as untrusted key. |
| Valid plus unauthenticated contradiction | Keep the valid judgment and record the rejected signature in either order. | Verified in both orders. |
| Valid plus authenticated contradiction | Keep both authenticated judgments and report a conflict at the equal cut. | Conflict in both orders. The contradictory signature was an explicit signer fault injection. |
| Lost launch notification | Reconcile the already observed spawn by the original invocation without starting another worker. | Simulated caller-side notification loss reconciled using the persisted broker observation. No restart of a crashed broker was tested. |
| Cold observation and replay | Recover exact bytes and receipt IDs. Reproduce offline findings with the independent expectation and key. No observer-triggered launch, grant or effect. | All nine matched. Echo readback held 18 committed records stable. The nine-entry worker launch journal remained at nine. |

_Table 1. Expected and observed experimental controls._

The supplemental fixture retains the ordered pre-revocation checkpoint,
invocation-bound revocation and release refusal in
`acceptance-then-revocation.json`. The offline and cold readings still
verify the acknowledgment. The original result and review bundle are
unchanged.

The temporary authority policy used synthetic issuance and an attempt-bound,
one-operation reservation with a revocation check. The original closed Remit
fixtures were independently replayed for Authorized and Denied controls. No
Remit evaluator assessed the actual OS process or issued the grant. The
challenge proves dependency on input released after the authorization check.
It leaves preparatory processing and comprehension unobserved.

Cold evidence crossed from the VM to the unchanged Rust Echo carrier and
back to a fresh unprivileged observer. The carrier recovered exact material
and kept each applied storage marker distinct from worker execution. The
separate legacy ContractReceipt coordinate remained missing. The cold
observer receives original independent expectations and the public key
outside the recovered evidence. Its process launches verifier commands
only for signature checking, with no worker spawn or grant path.

## Reproduce

Use a dedicated, disposable arm64 Debian 12 Linux VM. The recorded run used
OrbStack with host file sharing and host/peer networking isolated, two CPUs,
1 GiB RAM and a 4 GiB VM disk cap. Use an existing compatible isolated VM only
if its custody and package provenance can be verified. Provision Python 3,
OpenSSL with Ed25519, libseccomp, util-linux and coreutils and compare the
recorded runtime and source hashes. No user identity or signing key needs to
be provisioned globally. The trial uses reserved numerical test UIDs and a
fresh key under its private guest output directory.

As the trusted guest provisioner, copy the five harness files into an owned
readable directory and run the following with a fresh output location.

```sh
python3 -B trial.py /tmp/desk-rfc0010-review-run
```

Transfer only the resulting evidence directory, never the enclosing
verifier-only directory. For cold recovery, compile the existing
[Gate 3 Rust carrier](../echo-handoff-differential/README.md) with the
six pinned Echo libraries. Run the cold transfer driver on that carrier host.

```sh
python3 -B cold.py echo /path/to/native /path/to/evidence /path/to/fresh-cold-output
```

Copy only the recovered member directory to the guest. Run the offline
verifier under UID 23014 against the original separately retained public
key and expectations, and compare its nine results with the original
offline result file.

```sh
python3 -B cold.py offline /path/to/public.pem /path/to/independent-expectations.json /path/to/recovered
```

Fresh invocation IDs, challenges and signature bytes vary by run. Test
booleans and dispositions are the stable review targets.

## Next decision

Independently reproduce the exact-byte, custody and challenge findings
before designing a production adapter. Then decide whether the launch
broker and authority release boundary should be implemented as a narrow
native Desk port. A single Linux-native Rust/Echo run, platform-supported
launch recovery through a broker crash and independent verifier
provisioning outside the trusted test orchestrator remain open. No live
delegation, LLM, external effect or shared protocol change was performed.

## Colophon

Codex implemented and ran this bounded experiment. Independent review is pending.
