---
title: "Authenticated Invocation and Worker Isolation"
summary: "Design a bounded native Desk experiment for authenticated delivery, work release, and independent verification."
type: explanation
status: draft
visibility: private
created: 2026-12-17
related: [0010-native-host-invocation-assessment.md, 0008-witnessed-delegation-and-handoff.md]
---

# RFC 0010 · Authenticated Invocation and Worker Isolation

**Proposed for owner review · December 17, 2026**

Desk should test a host-issued invocation with one isolated deterministic
worker, synthetic grants, a separately provisioned verifier, and an offline
observer. The test separates authenticated delivery from authorized work
release. It preserves the existing Echo recovery route and the unchanged
SQLite reference. This RFC proposes architecture and acceptance criteria.
Implementation and execution require a separate owner decision.

## 1. Basis and scope

[RFC 0007](0007-context-assembly-and-cognitive-continuity.md) supplies host-owned
subprocess capture. [RFC 0008](0008-witnessed-delegation-and-handoff.md) defines
immutable handoffs, attempt-bound acknowledgment, separation of grant roles,
and evidence-cut assessment. The [native host assessment](0010-native-host-invocation-assessment.md)
maps the current Desk, Echo, Remit and Ambyte seams. The proposed trial changes
the shared-process invocation and verifier boundary from RFC 0009. It uses the
same bounded class of local synthetic work.

James accepted RFC 0009 Gate 3 as reported. Independent review verified the
87-entry Gate 3 and 52-entry nested Gates 0–1 manifests and reproduced the
observer against archived Echo-recovered records using fresh fixture tags.
It reproduced 720 orders, 4,320 prefix comparisons, 63 nonempty cuts and the
intentional acknowledgment divergence. Normal and optimized Python returned
byte-identical normalized results. Independent native cold-restart reproduction
remains pending because the pinned macOS build dependencies were unavailable
to the reviewer. RFC 0009 remains closed within its experimental scope.
Gates 2 and 4 remain deferred.

## 2. Responsibilities and trust

| Component | Responsibility |
| --- | --- |
| Desk | Commission work, allocate a fresh host-issued invocation through the native host, persist dispatch intent, and orchestrate the scoped attempt. |
| Remit | Evaluate authority against supplied evidence and policy. Preserve the decision and basis. |
| Issuer | Issue a synthetic executable grant within its established authority. |
| Native host | Bind the executable, process handle and dedicated channel to the invocation. Observe OS events, enforce confinement, and check the current grant at work release. |
| Worker | Derive delivery digests from received bytes, acknowledge explicitly, accept or decline, and compute the deterministic result after work release. |
| Verifier | Check supplied evidence and issue an attributable signed judgment over the exact invocation and handoff. Keep signing authority separate. |
| Echo | Retain witnessed material and recover typed runtime disposition and causal receipt evidence. |
| Observer | Evaluate the evidence against independently supplied expectations and trusted keys. Preserve rejected evidence and authenticated conflicts. |

_Table 1. Owners of the trial's independent judgments and actions._

**Trust assumption.** The native launch host is trusted to report what the
OS told it about executable selection, process creation, channel binding,
confinement, transmission and exit. A verifier signature over a host-supplied
transcript establishes the verifier's judgment about that transcript. The
observer cannot use that signature to corroborate OS events independently
of the host. The experimental kernel and trusted VM provisioner are in scope
as trusted components. There is no hostile-kernel or hostile-host claim.

## 3. Invocation and the two challenges

Persist dispatch intent before spawn. Bind delegation, participant, exact
invocation and parent invocation, the selected executable digest, handoff
and required member commitments, policy basis and resource ceilings. Reserve
a fresh invocation ID for each replacement. Reconcile an uncertain launch by
the original attempt identity before any retry.

The host gives the pinned executable a dedicated inherited channel and a
fresh **acknowledgment challenge**. It sends the exact instruction and
attachment bytes. Expected digests stay with the host and verifier. The
worker returns its invocation identity, the acknowledgment challenge, and
its computed digests and disposition for each required part. It separately
accepts or declines. An incomplete frame leaves acknowledgment unresolved.

The verifier checks independently retained bytes and commitments, complete
frames, executable and participant identity, and the host's binding of the
channel to the attempt. Its signed judgment binds the exact request,
invocation, both artifact and member identities, acknowledgment challenge,
member dispositions and verifier key identity. Use a standard signature
library and an unambiguous experimental representation. This design reserves
no shared wire format or digest domain.

At work release, the host requires established acknowledgment, explicit
acceptance, and a currently enforceable grant with any required reservation.
Remit evaluates authority, the issuer issues the grant, and the receiving
host enforces it. After the final successful gate, generate and transmit an
independent, fresh **work challenge**. The worker's result is SHA-256 over
an unambiguous fixture frame containing that challenge and the exact
attachment bytes. Fix the frame and its independent test vectors before
running the experiment. Do not derive either challenge from the other or
disclose the work challenge before the release gate.

Compare the work result with an independent calculation from the recorded
release challenge and retained attachment. This establishes dependency on
information released after authorization. The worker may have processed some
attachment bytes earlier. Preparatory timing and comprehension remain open.
Keep release, execution start, output, exit, and validation as separate
facts. An observed release alone leaves execution unresolved.

## 4. Independent expectations and contradictory evidence

Before offering evidence to the observer, provision a protected expected
request from the commissioning side. Include the requested delegation,
host-issued invocation, participant, executable and handoff commitments,
required attachment commitments, verification policy, and authorized
verifier public key. Bind it to the predetermined attempt independently of
the candidate evidence bundle. The observer must derive the verification
question and trust pins from that statement, never from the package
presented for review.

Validate two independently launched fixture attempts. Submit the complete,
internally consistent and correctly signed evidence for the second attempt
when asking about the first. Under the pinned trust policy, preserve that
the substituted evidence authenticates a different historical invocation.
Refuse to use it as evidence for the requested one. Separately reject a
replayed acknowledgment with the invocation, challenge or material changed.

Retain the raw observations when a valid authenticated acknowledgment and
a contradictory unauthenticated acknowledgment arrive at the same cut. Mark
the latter rejected with its reason. It cannot negate the valid judgment or
establish a conflict between authorized verifiers. When two incompatible
judgments both authenticate for the same request and policy, preserve both
and report an authenticated conflict. If neither judgment authenticates,
leave acknowledgment unknown. Run both arrival orders without changing the
assessment at the equal cut.

## 5. Concrete isolation profile

Use one disposable Linux VM with a pinned kernel and image. A trusted VM
provisioner starts separate unprivileged identities for the launch host,
worker, verifier and observer. Provision a verifier-only signing key with a
verifier-owned private directory and no shared writable mounts for the
key. The observer receives only the pinned public key. The launch host
receives a bounded judgment interface, with no raw signing oracle. The
provisioner owns privilege setup and remains outside the application host.
The launch host receives no privilege to impersonate the verifier.

Run the worker under its own mount, PID and network namespaces, with a
read-only pinned executable, private scratch, an explicit minimal
environment and a private inherited Unix socket. Remove unrelated
descriptors and capabilities. Set no-new-privileges and apply a narrow
system-call policy after bootstrap. Deny network access and further process
launch. Bound wall time, memory, process count and bytes in both directions.
Record the kernel and launcher pins, role identities, active confinement,
descriptor inventory and observed denials. The profile combines namespace
and system-call restrictions with distinct role credentials. [Linux namespaces](https://man7.org/linux/man-pages/man7/namespaces.7.html), [Unix domain sockets](https://man7.org/linux/man-pages/man7/unix.7.html), [Linux seccomp documentation](https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html)

From the actual launch-host, worker and observer restrictions, test direct
reads of a verifier-owned synthetic key sentinel, access through verifier
process descriptors and environment, and attempts to obtain a signature
outside the verification interface. Show the verifier can use the test key.
Test the worker's unrelated file, network and process-launch denials. Retain
exact outcomes without recording private key bytes. The measured guarantees
are bounded to these roles, the selected platform configuration and the
executed controls. Distinct process IDs supply no independent key-custody
evidence by themselves.

If any unauthorized role can read or use the key, or if the measurements
cannot establish the separation, classify the run as local fixture
authentication only. Preserve failures and continue independent byte,
recovery and work-release checks. The independent-verifier criterion remains
unmet.

## 6. Recovery, controls and return for review

Preserve material, lifecycle disposition and evidence availability separately.
An applied Echo storage marker establishes that the runtime recorded the
submitted operation. It cannot establish that the worker read the handoff or
executed domain work. Reopen the bounded native Echo route in a fresh reader
and verify the stored evidence against the original independent expectations.
Expose the separate legacy ContractReceipt unavailability even when exact
material and causal receipt identity are available. Replay schedules no
launch, grant, work or external effect.

| Control | Required finding |
| --- | --- |
| Valid invocation and fresh release | Verified acknowledgment, enforced grant, observed work release, attributed result dependent on its challenge, and an independently supported validation verdict. |
| Precomputed answer, stale challenge or withholding | A result without the current post-authorization input fails validation. Missing or revoked authority prevents work challenge release. |
| Whole-bundle substitution | The authentic bundle for the other invocation cannot establish the requested one. |
| Key custody | Launch host, worker and observer cannot access or misuse the provisioned signing key under the tested profile. Otherwise record the fallback verdict. |
| Contradictory evidence | Retain raw rejected evidence beside the supported acknowledgment. Two authenticated incompatible judgments produce an explicit conflict. |
| Interruption and recovery | Partial frames and lost responses remain explicit. Reconcile by attempt ID. Recovered markers do not infer missing external transitions. |
| Replay | No new launches, grants or effects. The SQLite reference and its known acknowledgment counterexample stay intact. |

_Table 2. Acceptance controls for a separately authorized experiment._

Return exact inputs and dependency pins, role and trust configuration,
original launch and challenge evidence, authority and verifier decisions,
outcomes and review cuts, and raw observations from negative controls.
Report separate verdicts for confinement and custody, delivery and
acknowledgment, authority, execution, and validation. Preserve distinctions
when a criterion fails or remains inconclusive. This design authorizes no
implementation, live delegation, production grant, real external effect,
or shared protocol registration.

## Colophon

Codex drafted this RFC from the design assessment and James's review
amendments. It awaits ratification.
