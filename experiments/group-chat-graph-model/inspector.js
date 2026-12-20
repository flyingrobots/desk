// Causal Provenance, 3-Property Footprint Matrix, Native Receipt Inspector, and Multi-Coordinate Worldline Comparator.

function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function shortHex(hexStr, len = 14) {
  const s = String(hexStr ?? "");
  return s.length > len ? `${s.slice(0, len)}…` : s;
}

function summarizeThreeProperties(cell) {
  const hasSharedReads = (cell.shared_reads || []).length > 0;
  const conflictCount = (cell.ww_conflicts || []).length + (cell.rw_conflicts || []).length;
  const isUnavailable = cell.classification === "unavailable_evidence";
  if (isUnavailable) {
    return {
      sharedReadsText: "Unknown",
      conflictsText: "Unknown",
      independentText: "Unavailable",
      cellHeadline: "Unavailable",
      cellSubline: "Missing footprint",
    };
  }
  const hasWW = (cell.ww_conflicts || []).length > 0;
  const hasRW = (cell.rw_conflicts || []).length > 0;
  const conflictKind = hasWW && hasRW ? "W/W + R/W" : hasWW ? "W/W" : hasRW ? "R/W" : "None";

  return {
    sharedReadsText: hasSharedReads ? `Yes (${cell.shared_reads.length})` : "No",
    conflictsText: conflictCount > 0 ? `${conflictKind} (${conflictCount})` : "None",
    independentText: cell.independent ? "Yes" : "No",
    cellHeadline: cell.independent ? "Independent" : `Conflict (${conflictKind})`,
    cellSubline: cell.independent
      ? hasSharedReads
        ? "Shared reads · 0 conflicts"
        : "No shared resources"
      : `${conflictCount} conflicting access${conflictCount === 1 ? "" : "es"}`,
  };
}

function renderObservationBlock(obs, heading, testIdPrefix) {
  if (!obs) {
    return "";
  }
  const pinnedBadge = obs.pinned_origin_message_id
    ? `<span class="badge badge-primary">Pinned origin: ${esc(obs.pinned_origin_message_id)}</span>`
    : "";
  const selectedList = (obs.selected_message_ids || []).join(", ") || "(empty room)";
  const excludedList =
    obs.excluded_message_ids && obs.excluded_message_ids.length > 0
      ? ` (excluded outside last-15 window: ${esc(obs.excluded_message_ids.join(", "))})`
      : "";

  return `
    <div class="inspector-box" data-testid="${esc(testIdPrefix)}-box">
      <h3 class="inspector-box-title">
        <span>${esc(heading)}</span>
        <span class="badge mono">${esc(obs.observation_id)}</span>
      </h3>
      <table class="kv-table">
        <tbody>
          <tr><th>Observed Cut</th><td class="mono">${esc(obs.source_cut_id)} (${esc(obs.observed_at_ms)} ms)</td></tr>
          <tr><th>Agent &amp; Config</th><td class="mono">${esc(obs.agent_id)} · ${esc(obs.agent_config_rev)}</td></tr>
          <tr><th>Policy &amp; Frontier</th><td class="mono">${esc(obs.assembly_policy_version)} · seq ${esc(obs.transcript_frontier_seq)}</td></tr>
          <tr><th>Selected Messages</th><td class="mono">${esc(selectedList)}${excludedList} ${pinnedBadge}</td></tr>
          <tr><th>BLAKE3 Digest</th><td class="mono" title="${esc(obs.content_digest)}">${esc(shortHex(obs.content_digest, 20))}</td></tr>
        </tbody>
      </table>
      <div class="brand-subtitle">Exact Assembled Input (<span role="img" aria-label="AI fixture">🤖</span> <code>[AI · Fixture]</code>):</div>
      <pre class="prompt-pre" data-testid="${esc(testIdPrefix)}-assembled-input">${esc(obs.assembled_input)}</pre>
    </div>
  `;
}

function renderCommittedEvidenceDisclosure(fullHtml, stageProgress, expanded, onToggle) {
  if (!stageProgress || stageProgress.stageIndex >= stageProgress.totalStages) {
    return "";
  }
  return `
    <details
      class="inspector-box committed-disclosure"
      data-testid="committed-evidence-accessible"
      ${expanded ? "open" : ""}
    >
      <summary class="mono" style="cursor:pointer;font-size:0.78rem;font-weight:700;">
        Committed Echo evidence (accessible anytime · Stage ${esc(stageProgress.stageIndex)}/${esc(stageProgress.totalStages)} playing)
      </summary>
      <div style="display:flex;flex-direction:column;gap:0.55rem;margin-top:0.45rem;">
        ${fullHtml}
      </div>
    </details>
  `;
}

function wireCommittedDisclosure(container, callbacks) {
  const det = container.querySelector('[data-testid="committed-evidence-accessible"]');
  if (det && callbacks?.onToggleCommittedEvidence) {
    det.addEventListener("toggle", () => {
      callbacks.onToggleCommittedEvidence(det.open);
    });
  }
}

function renderAwardAndLeaseBlock(chain, stageProgress = null) {
  if (!chain) {
    return "";
  }
  const lease = chain.lease;
  const award = chain.award_decision;
  const bidObsMap = chain.bid_observations || {};
  const isResolvingMidStage =
    stageProgress &&
    stageProgress.eventClass === "bid_resolution" &&
    stageProgress.stageIndex < stageProgress.totalStages;
  const stageIdx = isResolvingMidStage ? stageProgress.stageIndex : 99;
  let awardBody = "";

  if (award && award.basis) {
    if (award.basis.kind === "resolved_round") {
      const b = award.basis;
      const rows = (b.slot_outcomes || [])
        .map((s) => {
          const raw =
            s.status === "pass"
              ? "Pass"
              : s.status === "timed_out"
                ? "Timed out"
                : String(s.raw_score_tenths ?? "—");
          const showPenalty = stageIdx >= 3;
          const showThreshold = stageIdx >= 4;
          const showResult = stageIdx >= 5;

          const pen = !showPenalty
            ? "…"
            : s.status !== "score"
              ? "—"
              : s.recency_penalized
                ? `−${s.penalty_tenths}`
                : "0";
          const adj =
            s.status !== "score"
              ? "—"
              : showPenalty
                ? String(s.adjusted_score_tenths ?? "—")
                : String(s.raw_score_tenths ?? "—");
          const thrCell = showThreshold ? String(b.threshold_tenths) : "…";

          let resultText;
          if (!showResult) {
            resultText =
              s.status === "pass"
                ? `<span class="badge">Abstained</span>`
                : `<span class="badge mono">${stageIdx < 3 ? "Checking recency…" : stageIdx < 4 ? "Penalized" : "Comparing…"}</span>`;
          } else {
            resultText = s.won
              ? `<span class="badge badge-primary">Winner</span>`
              : s.status === "pass"
                ? `<span class="badge">Abstained</span>`
                : s.status === "timed_out"
                  ? `<span class="badge badge-destructive">Timed out</span>`
                  : !s.qualified
                    ? `<span class="badge badge-destructive">Below threshold</span>`
                    : `<span class="badge">Outscored</span>`;
          }
          return `
            <tr>
              <td class="mono">${esc(s.agent_id)}</td>
              <td class="mono">${esc(raw)}</td>
              <td class="mono">${esc(pen)}</td>
              <td class="mono"><strong>${esc(adj)}</strong></td>
              <td class="mono">${esc(thrCell)}</td>
              <td>${resultText}</td>
            </tr>
          `;
        })
        .join("");

      const bidObsDetails = Object.entries(bidObsMap)
        .map(
          ([agentId, bobs]) => `
            <details>
              <summary class="mono" style="cursor:pointer;font-size:0.78rem;">
                Reopen ${esc(agentId)} bid prompt (${esc(bobs.observation_id)})
              </summary>
              <pre class="prompt-pre">${esc(bobs.assembled_input)}</pre>
            </details>
          `
        )
        .join("");

      const recentLabel =
        stageIdx >= 2 ? `[${(b.recent_two_authors || []).join(", ")}]` : "[tracing…]";
      awardBody = `
        <div class="brand-subtitle">
          Score Breakdown · Round <code>${esc(b.round_id)}</code> · Consecutive bots = ${esc(b.consecutive_bots)},
          recent two speakers = ${esc(recentLabel)}
        </div>
        <table class="data-table" data-testid="award-bid-table">
          <thead>
            <tr><th>Agent</th><th>Raw</th><th>Recency</th><th>Final</th><th>Thr</th><th>Result</th></tr>
          </thead>
          <tbody>${rows}</tbody>
        </table>
        ${bidObsDetails}
      `;
    } else if (award.basis.kind === "direct_request") {
      const b = award.basis;
      awardBody = `
        <div class="brand-subtitle" data-testid="direct-award-note">
          Granted directly via FIFO <code>MentionRequest</code> <code>${esc(b.request_id)}</code> targeting
          <strong>@${esc(b.target_agent_id)}</strong> from human message <code>${esc(b.origin_message_id)}</code>.
          No bidding round was opened or invented.
        </div>
      `;
    }
  }

  const endedHtml =
    chain.grant_ended_by_human_message &&
    !(
      stageProgress &&
      stageProgress.eventClass === "human_interruption" &&
      stageProgress.stageIndex < 4
    )
      ? `
      <div class="inspector-box" data-testid="grant-ended-by-box">
        <h3 class="inspector-box-title">
          <span>Grant Ended By Human Interruption</span>
          <span class="badge badge-destructive">${esc(chain.grant_ended_by_human_message.message_id)}</span>
        </h3>
        <div>
          <strong>${esc(chain.grant_ended_by_human_message.author_id)}</strong> (${esc(chain.grant_ended_by_human_message.posted_at_ms)} ms, epoch → ${esc(chain.grant_ended_by_human_message.epoch_at_post)}):
          “${esc(chain.grant_ended_by_human_message.text)}”
        </div>
      </div>
    `
      : "";

  let leaseHtml = "";
  if (lease) {
    if (isResolvingMidStage) {
      leaseHtml = `
        <div class="brand-subtitle mono" data-testid="progressive-lease-pending">
          ${
            stageIdx < 5
              ? `Arbitrating floor round (Stage ${esc(stageIdx)}/${esc(stageProgress.totalStages)}) — winning lease not yet granted.`
              : `Retiring completed round before materializing FloorLease (Stage ${esc(stageIdx)}/${esc(stageProgress.totalStages)})…`
          }
        </div>
      `;
    } else {
      leaseHtml = `
        <table class="kv-table">
          <tbody>
            <tr><th>Lease ID &amp; Status</th><td class="mono">${esc(lease.lease_id)} · <strong>${esc(lease.status)}</strong></td></tr>
            <tr><th>Holder &amp; Epoch</th><td class="mono">${esc(lease.holder_agent_id)} · epoch ${esc(lease.epoch)}</td></tr>
            <tr><th>Typing Jitter</th><td class="mono">${esc(lease.jitter_ms)} ms (granted ${esc(lease.granted_at_ms)} ms → typing due ${esc(lease.typing_deadline_ms)} ms)</td></tr>
            ${lease.reissued_from_lease_id ? `<tr><th>Rebound On Fork</th><td class="mono">from parent ${esc(lease.reissued_from_lease_id)}</td></tr>` : ""}
            ${lease.ended_at_cut_id ? `<tr><th>Ended At Cut</th><td class="mono">${esc(lease.ended_at_cut_id)}</td></tr>` : ""}
          </tbody>
        </table>
      `;
    }
  }

  return `
    ${endedHtml}
    <div class="inspector-box" data-testid="award-lease-box">
      <h3 class="inspector-box-title">
        <span>${isResolvingMidStage ? "Floor Arbitration In Progress" : "Floor Grant &amp; Score Breakdown"}</span>
        ${award ? `<span class="badge mono">${esc(award.award_decision_id)}</span>` : ""}
      </h3>
      ${leaseHtml}
      ${awardBody}
    </div>
  `;
}

function buildProvenanceInnerHtml(provenance, room, stageProgress = null) {
  const kind = provenance.focus_kind;

  if (kind === "refused_candidate") {
    const cand = provenance.candidate || {};
    const disp = cand.disposition || {};
    const isRefusalMidStage =
      stageProgress &&
      stageProgress.eventClass === "stale_completion_refusal" &&
      stageProgress.stageIndex < 3;
    const stIdx = isRefusalMidStage ? stageProgress.stageIndex : 99;
    const reasonBadge = isRefusalMidStage
      ? stIdx === 1
        ? "Arrival · Admission Gate"
        : "Checking Epoch Gate…"
      : disp.outcome === "refused_pre_tick"
        ? `RefusedPreTick · ${disp.code}`
        : `DisplacedByConflict · beat by ${disp.winner_candidate_id}`;
    const reasonDetail = disp.detail || "";
    const invEpoch = provenance.chain?.invocation?.expected_epoch;

    return `
      <div class="inspector-box" data-testid="refused-candidate-summary">
        <h3 class="inspector-box-title">
          <span>${isRefusalMidStage ? "Evaluating Late Submission at Admission Gate" : "Admission Boundary Refusal"}</span>
          <span class="badge ${isRefusalMidStage ? "mono" : "badge-destructive"}">${esc(reasonBadge)}</span>
        </h3>
        <div class="brand-subtitle">
          Evaluated at <code>${esc(provenance.refused_at_cut_id)}</code> (${esc(provenance.refused_at_time_ms)} ms) ·
          Actor: <strong>${esc(cand.actor_id || "unknown")}</strong>
          ${cand.fixture_label ? `· <span role="img" aria-label="AI fixture">🤖</span> <code>[AI · Fixture: ${esc(cand.fixture_label)}]</code>` : ""}
        </div>
        ${
          invEpoch !== undefined && stIdx >= 2
            ? `<div class="mono" style="font-size:0.8rem;">Expected epoch: <strong>${esc(invEpoch)}</strong> · Room epoch at arrival: <strong>${esc(room?.floor?.epoch)}</strong>${
                stIdx >= 3
                  ? ` · Echo tick: <strong>${esc(room?.echo_tick)} (${room?.room_mutated ? "mutated" : "unchanged"})</strong>`
                  : ""
              }</div>`
            : ""
        }
        ${
          cand.attempted_text
            ? `<blockquote style="margin:0.25rem 0;padding:0.45rem 0.65rem;border-left:3px solid ${
                isRefusalMidStage ? "var(--primary)" : "var(--destructive)"
              };background:var(--muted);">“${esc(cand.attempted_text)}”</blockquote>`
            : ""
        }
        ${
          isRefusalMidStage
            ? `<div class="brand-subtitle mono">Verifying invocation lease &amp; epoch authority before engine ingress…</div>`
            : `<div><strong>Why it stayed out of the transcript:</strong> ${esc(reasonDetail)}</div>
               <div class="live-actions">
                 <button type="button" class="btn" data-action="compare-w0-w1">Compare w0 vs w1</button>
               </div>`
        }
      </div>
      ${renderAwardAndLeaseBlock(provenance.chain, stageProgress)}
      ${renderObservationBlock(provenance.chain?.generation_observation, "Generation Context Received Before Cancellation", "gen")}
    `;
  }

  if (kind === "agent_message") {
    const msg = provenance.message || {};
    return `
      <div class="inspector-box" data-testid="agent-message-summary">
        <h3 class="inspector-box-title">
          <span>Published Agent Reply · ${esc(msg.message_id?.toUpperCase())}</span>
          <span class="badge badge-primary"><span role="img" aria-label="AI fixture">🤖</span> [AI · Fixture]</span>
        </h3>
        <div><strong>${esc(msg.author_id)}</strong> at ${esc(msg.posted_at_ms)} ms (epoch ${esc(msg.epoch_at_post)}):</div>
        <div>“${esc(msg.text)}”</div>
        <div class="brand-subtitle">Fixture provenance: <code>${esc(provenance.fixture_label)}</code></div>
      </div>
      ${renderAwardAndLeaseBlock(provenance.chain, stageProgress)}
      ${renderObservationBlock(provenance.chain?.generation_observation, "Exact Generation Context (ObservationRecord)", "gen")}
    `;
  }

  if (kind === "human_message") {
    const msg = provenance.message || {};
    return `
      <div class="inspector-box" data-testid="human-message-summary">
        <h3 class="inspector-box-title">
          <span>Human Message · ${esc(msg.message_id?.toUpperCase())}</span>
          <span class="badge">[Human Submission]</span>
        </h3>
        <div><strong>${esc(msg.author_id)}</strong> at ${esc(msg.posted_at_ms)} ms (epoch → ${esc(msg.epoch_at_post)}):</div>
        <div>“${esc(msg.text)}”</div>
        <table class="kv-table">
          <tbody>
            <tr><th>Submission ID</th><td class="mono">${esc(msg.submission_id)}</td></tr>
            <tr><th>Mentioned Agents</th><td class="mono">${esc((msg.mentioned_agents || []).join(", ") || "none")}</td></tr>
            <tr><th>External Human Context</th><td class="mono">${esc(provenance.unobserved_human_context)} (recorded as unknown per RFC 0007)</td></tr>
          </tbody>
        </table>
      </div>
    `;
  }

  if (kind === "invocation") {
    const inv = provenance.chain?.invocation || {};
    const isInterruptMidStage =
      stageProgress &&
      stageProgress.eventClass === "human_interruption" &&
      stageProgress.stageIndex < 4;
    const statusLabel = isInterruptMidStage
      ? `active (interrupt arriving · Stage ${stageProgress.stageIndex}/${stageProgress.totalStages})`
      : inv.status;
    return `
      <div class="inspector-box">
        <h3 class="inspector-box-title">
          <span>Generation Invocation</span>
          <span class="badge mono">${esc(inv.invocation_id)}</span>
        </h3>
        <table class="kv-table">
          <tbody>
            <tr><th>Status</th><td class="mono"><strong>${esc(statusLabel)}</strong></td></tr>
            <tr><th>Holder &amp; Epoch</th><td class="mono">${esc(inv.holder_agent_id)} · expected epoch ${esc(inv.expected_epoch)}</td></tr>
            <tr><th>Window</th><td class="mono">${esc(inv.issued_at_ms)} ms → deadline ${esc(inv.generation_deadline_ms)} ms</td></tr>
            ${inv.reissued_from_invocation_id ? `<tr><th>Reissued On Fork</th><td class="mono">from parent ${esc(inv.reissued_from_invocation_id)}</td></tr>` : ""}
            ${!isInterruptMidStage && inv.ended_at_cut_id ? `<tr><th>Ended At Cut</th><td class="mono">${esc(inv.ended_at_cut_id)}</td></tr>` : ""}
          </tbody>
        </table>
      </div>
      ${renderAwardAndLeaseBlock(provenance.chain, stageProgress)}
      ${renderObservationBlock(provenance.chain?.generation_observation, "Exact Generation Context", "gen")}
    `;
  }

  if (kind === "observation") {
    return renderObservationBlock(provenance.observation, "Inspecting ObservationRecord", "obs");
  }

  if (kind === "floor_lease") {
    return renderAwardAndLeaseBlock(
      {
        lease: provenance.lease,
        award_decision: provenance.award,
        bid_observations: provenance.bid_observations,
      },
      stageProgress
    );
  }

  if (kind === "award_decision") {
    const aw = provenance.award_decision;
    return renderAwardAndLeaseBlock(
      {
        lease: null,
        award_decision: aw,
        bid_observations: {},
      },
      stageProgress
    );
  }

  if (kind === "mention_request") {
    const r = provenance.mention_request || {};
    return `
      <div class="inspector-box">
        <h3 class="inspector-box-title">
          <span>Direct @Mention Request</span>
          <span class="badge mono">${esc(r.request_id)}</span>
        </h3>
        <table class="kv-table">
          <tbody>
            <tr><th>Target Agent</th><td class="mono">@${esc(r.target_agent_id)}</td></tr>
            <tr><th>Status</th><td class="mono"><strong>${esc(r.status)}</strong></td></tr>
            <tr><th>Origin Message</th><td class="mono">${esc(r.origin_message_id)} (${esc(r.origin_submission_id)})</td></tr>
            ${r.fulfilled_by_message_id ? `<tr><th>Fulfilled By</th><td class="mono">${esc(r.fulfilled_by_message_id)}</td></tr>` : ""}
          </tbody>
        </table>
      </div>
    `;
  }

  return `
    <div class="inspector-box">
      <h3 class="inspector-box-title"><span>Room Causal Ledger Overview</span></h3>
      <div class="brand-subtitle">
        Cut <code>${esc(room?.cut_id)}</code> · Observations recorded: <strong>${esc(provenance.observation_count)}</strong> ·
        Awards: <strong>${esc(provenance.award_count)}</strong> · Invocations: <strong>${esc(provenance.invocation_count)}</strong>.
      </div>
      <div>Click any published message, refused attempt in the Activity Rail, or graph node to inspect its full provenance chain.</div>
    </div>
  `;
}

export function renderProvenanceTab(container, provenance, room, callbacks, stageContext = null) {
  if (!provenance) {
    container.innerHTML = `<div class="inspector-box">Select any transcript message, refused reply, or graph node to inspect its causal chain.</div>`;
    return;
  }

  const stageProgress = stageContext?.stageProgress || null;
  const committedExpanded = Boolean(stageContext?.committedExpanded);
  const progressiveHtml = buildProvenanceInnerHtml(provenance, room, stageProgress);
  const dirState = stageContext?.directorState || null;
  const dirMasked = Boolean(dirState?.current_cut?.snapshot?.mask_winner_spoilers);
  const a1Chain = dirState?.active ? dirState?.trusted_a1_causal_chain || null : null;
  const a1LeaseChainHtml =
    provenance.focus_kind === "floor_lease" &&
    a1Chain &&
    (!dirMasked || !a1Chain.focus || a1Chain.focus.lease_id === provenance.lease?.lease_id)
      ? renderA1CausalChainBlock(a1Chain, dirMasked, dirState?.current_cut?.snapshot?.due_time_ms)
      : "";
  const needsDisclosure =
    stageProgress &&
    stageProgress.stageIndex < stageProgress.totalStages &&
    (stageProgress.eventClass === "bid_resolution" ||
      stageProgress.eventClass === "human_interruption" ||
      stageProgress.eventClass === "stale_completion_refusal");
  const disclosureHtml = needsDisclosure
    ? renderCommittedEvidenceDisclosure(
        buildProvenanceInnerHtml(provenance, room, null),
        stageProgress,
        committedExpanded
      )
    : "";

  container.innerHTML = `${a1LeaseChainHtml}${progressiveHtml}${disclosureHtml}`;
  container.querySelectorAll('[data-action="compare-w0-w1"]').forEach((btn) => {
    btn.addEventListener("click", () => {
      callbacks?.onOpenCompare?.("w0", "w1");
    });
  });
  wireCommittedDisclosure(container, callbacks);
}

function renderCandidateAccessDetail(candId, candMap, observedMap) {
  const cand = candMap.get(candId);
  const obs = observedMap.get(candId);
  const title = cand ? `${cand.label} (${candId})` : candId;
  if (obs) {
    return `
      <div class="inspector-box">
        <div class="mono" style="font-weight:700;font-size:0.78rem;">${esc(title)} · Rule <code>${esc(obs.rule_name)}</code> (${esc(obs.posture)})</div>
        <table class="kv-table">
          <tbody>
            <tr><th>Declared Reads (${esc(obs.declared_reads.length)})</th><td class="mono">${esc(obs.declared_reads.join(", ") || "∅")}</td></tr>
            <tr><th>Observed Reads (${esc(obs.observed_exec_reads.length)})</th><td class="mono">${esc(obs.observed_exec_reads.join(", ") || "∅")}</td></tr>
            <tr><th>Declared Writes (${esc(obs.declared_writes.length)})</th><td class="mono">${esc(obs.declared_writes.join(", ") || "∅")}</td></tr>
            <tr><th>Observed Writes (${esc(obs.observed_exec_writes.length)})</th><td class="mono">${esc(obs.observed_exec_writes.join(", ") || "∅")}</td></tr>
          </tbody>
        </table>
      </div>
    `;
  }
  if (cand) {
    return `
      <div class="inspector-box">
        <div class="mono" style="font-weight:700;font-size:0.78rem;">${esc(title)} · Pre-Engine Candidate (not executed in commit)</div>
        <table class="kv-table">
          <tbody>
            <tr><th>Declared Reads (${esc((cand.declared_reads || []).length)})</th><td class="mono">${esc((cand.declared_reads || []).join(", ") || "∅")}</td></tr>
            <tr><th>Declared Writes (${esc((cand.declared_writes || []).length)})</th><td class="mono">${esc((cand.declared_writes || []).join(", ") || "∅")}</td></tr>
            <tr><th>Observed Execution</th><td class="mono">Displaced before engine ingress (zero observed graph accesses)</td></tr>
          </tbody>
        </table>
      </div>
    `;
  }
  return "";
}

function buildFootprintsInnerHtml(decision, footprints, selectedMatrixPair, stageProgress = null) {
  const candidates = decision.candidate_outcomes || [];
  const candMap = new Map(candidates.map((c) => [c.candidate_id, c]));
  const observedList = footprints?.observed_accesses || [];
  const observedMap = new Map(observedList.map((a) => [a.candidate_id, a]));
  const pairs = footprints?.pairwise_independence || [];

  const isBidCommitMidStage =
    stageProgress &&
    stageProgress.eventClass === "concurrent_bid_commit" &&
    stageProgress.stageIndex < stageProgress.totalStages;
  const stIdx = isBidCommitMidStage ? stageProgress.stageIndex : 99;

  // Build N×N interactive Footprint Independence Matrix with explicit 3-property representation
  // (`Shared reads`, `Conflicting accesses`, `Independent` — never conflating Independent with Disjoint!)
  let matrixSectionHtml = "";
  if (pairs.length > 0) {
    if (stIdx < 4) {
      matrixSectionHtml = `
        <div class="inspector-box" data-testid="progressive-matrix-pending">
          <h3 class="inspector-box-title">
            <span>Pairwise Footprint Analysis In Progress</span>
            <span class="badge mono">Stage ${esc(stIdx)}/${esc(stageProgress.totalStages)}</span>
          </h3>
          <div class="brand-subtitle">
            ${
              stIdx === 1
                ? "Collecting incoming candidate bid envelopes…"
                : stIdx === 2
                  ? "Inspecting shared read dependencies (Floor &amp; BidRound)…"
                  : "Inspecting candidate slot write targets before pairwise conflict check…"
            }
          </div>
        </div>
      `;
    } else {
      const involvedIds = [];
      for (const p of pairs) {
        if (!involvedIds.includes(p.candidate_a)) {
          involvedIds.push(p.candidate_a);
        }
        if (!involvedIds.includes(p.candidate_b)) {
          involvedIds.push(p.candidate_b);
        }
      }
      const pairLookup = new Map();
      for (const p of pairs) {
        pairLookup.set(`${p.candidate_a}::${p.candidate_b}`, p);
        pairLookup.set(`${p.candidate_b}::${p.candidate_a}`, p);
      }

      const activePairKey =
        selectedMatrixPair && pairLookup.has(selectedMatrixPair)
          ? selectedMatrixPair
          : `${pairs[0].candidate_a}::${pairs[0].candidate_b}`;
      const activeCell = pairLookup.get(activePairKey);

      const shortLabel = (cid) => {
        const c = candMap.get(cid);
        if (!c) {
          return cid.replace("cand-sub-", "");
        }
        return c.actor_id ? `${c.actor_id} (${c.ingress_ordinal ?? "t"})` : c.kind;
      };

      const headerCols = involvedIds.map((id) => `<th class="mono">${esc(shortLabel(id))}</th>`).join("");
      const gridRows = involvedIds
        .map((rowId, rIdx) => {
          const cols = involvedIds
            .map((colId, cIdx) => {
              if (rowId === colId) {
                return `<td class="mono" style="text-align:center;color:var(--muted-foreground);">self</td>`;
              }
              const cell = pairLookup.get(`${rowId}::${colId}`);
              if (!cell) {
                return `<td>—</td>`;
              }
              const canonicalKey = `${cell.candidate_a}::${cell.candidate_b}`;
              const isSel = canonicalKey === activePairKey;
              const cls = cell.classification || (cell.independent ? "independent" : "write_write_conflict");
              const props = summarizeThreeProperties(cell);
              return `
                <td>
                  <button
                    type="button"
                    class="matrix-cell-btn cls-${esc(cls)} ${isSel ? "is-selected" : ""}"
                    data-testid="matrix-cell-${rIdx}-${cIdx}"
                    data-matrix-pair="${esc(canonicalKey)}"
                  >
                    <div>${esc(props.cellHeadline)}</div>
                    <div style="font-size:0.67rem;font-weight:500;opacity:0.88;">${esc(props.cellSubline)}</div>
                  </button>
                </td>
              `;
            })
            .join("");
          return `<tr><th class="mono">${esc(shortLabel(rowId))}</th>${cols}</tr>`;
        })
        .join("");

      let cellDetailHtml = "";
      if (activeCell) {
        const props = summarizeThreeProperties(activeCell);
        const postureLabel =
          activeCell.evidence_posture === "pre_admission_displacement"
            ? "Pre-Admission Displacement"
            : activeCell.evidence_posture || "declared";
        cellDetailHtml = `
          <div class="inspector-box" data-testid="matrix-cell-detail">
            <h4 class="inspector-box-title">
              <span>Selected Pair: <code>${esc(shortLabel(activeCell.candidate_a))} × ${esc(shortLabel(activeCell.candidate_b))}</code></span>
              <span class="badge mono" data-testid="matrix-cell-posture">${esc(postureLabel)}</span>
            </h4>
            <table class="kv-table" data-testid="matrix-three-properties">
              <tbody>
                <tr><th>Shared reads</th><td class="mono"><strong>${esc(props.sharedReadsText)}</strong>${
                  (activeCell.shared_reads || []).length > 0
                    ? ` — ${esc(activeCell.shared_reads.join(", "))}`
                    : ""
                }</td></tr>
                <tr><th>Conflicting accesses</th><td class="mono"><strong>${esc(props.conflictsText)}</strong>${
                  (activeCell.ww_conflicts || []).length + (activeCell.rw_conflicts || []).length > 0
                    ? ` — ${esc([...(activeCell.ww_conflicts || []), ...(activeCell.rw_conflicts || [])].join(", "))}`
                    : ""
                }</td></tr>
                <tr><th>Independent</th><td class="mono"><span class="badge ${
                  activeCell.independent ? "badge-primary" : "badge-destructive"
                }">${esc(props.independentText)}</span></td></tr>
              </tbody>
            </table>
            ${renderCandidateAccessDetail(activeCell.candidate_a, candMap, observedMap)}
            ${renderCandidateAccessDetail(activeCell.candidate_b, candMap, observedMap)}
          </div>
        `;
      }

      matrixSectionHtml = `
        <div class="inspector-box" data-testid="footprint-matrix-box">
          <h3 class="inspector-box-title">
            <span>Pairwise Footprint Independence Matrix</span>
            <span class="badge">Click cell to inspect</span>
          </h3>
          <div class="brand-subtitle">
            Two operations can share read footprints (<code>R/R</code>) and remain completely independent when their writes do not conflict.
          </div>
          <div style="overflow-x:auto;">
            <table class="matrix-grid" data-testid="footprint-matrix-grid">
              <thead><tr><th>Candidate</th>${headerCols}</tr></thead>
              <tbody>${gridRows}</tbody>
            </table>
          </div>
          ${cellDetailHtml}
        </div>
      `;
    }
  }

  const candRows = candidates
    .map((c) => {
      const d = c.disposition || {};
      let status;
      if (stIdx < 5) {
        const rdCount = (c.declared_reads || []).length;
        const wrCount = (c.declared_writes || []).length;
        status = `<span class="badge mono">EVALUATING</span> <span class="mono">${esc(rdCount)} reads · ${esc(wrCount)} writes</span>`;
      } else {
        status =
          d.outcome === "accepted"
            ? `<span class="badge badge-primary">ACCEPTED</span> ${esc(d.effect_summary)}`
            : d.outcome === "refused_pre_tick"
              ? `<span class="badge badge-destructive">REFUSED (${esc(d.code)})</span> ${esc(d.detail)}`
              : `<span class="badge badge-destructive" data-testid="pre-admission-displacement-badge">PRE-ADMISSION DISPLACEMENT</span> ${esc(d.detail)}`;
      }
      return `
        <tr>
          <td class="mono">R${esc(c.rank)}</td>
          <td class="mono">${esc(c.ingress_ordinal ?? "timer")}</td>
          <td>${esc(c.label)}</td>
          <td>${status}</td>
        </tr>
      `;
    })
    .join("");

  const native = decision.native_echo;
  let nativeHtml;
  if (stIdx < 6 && native) {
    nativeHtml = `
      <div class="inspector-box" data-testid="progressive-commit-pending">
        <h3 class="inspector-box-title">
          <span>Transaction Commit Pending</span>
          <span class="badge mono">Seals at Stage 6–7</span>
        </h3>
        <div class="brand-subtitle">
          Awaiting pairwise footprint admission before sealing <code>CommitOutcome</code> &amp; <code>TickReceipt</code>.
        </div>
      </div>
    `;
  } else {
    nativeHtml = native
      ? `
        <div class="inspector-box" data-testid="native-commit-box">
          <h3 class="inspector-box-title">
            <span>Native Echo <code>CommitOutcome</code></span>
            <span class="badge badge-primary mono">tx ${esc(native.tx_id)}</span>
          </h3>
          <table class="kv-table">
            <tbody>
              <tr><th>Echo Tick</th><td class="mono">${esc(decision.echo_tick_before)} → ${esc(decision.echo_tick_after)}</td></tr>
              <tr><th>Commit Hash</th><td class="mono" title="${esc(native.commit_hash_hex)}">${esc(shortHex(native.commit_hash_hex, 22))}</td></tr>
              <tr><th>State Root</th><td class="mono" title="${esc(native.state_root_hex)}">${esc(shortHex(native.state_root_hex, 22))}</td></tr>
              <tr><th>Patch Digest</th><td class="mono" title="${esc(native.patch_digest_hex)}">${esc(shortHex(native.patch_digest_hex, 22))} (${esc(native.patch_op_count)} WarpOps)</td></tr>
              <tr><th>Receipt Entries</th><td class="mono">${esc(
                (native.receipt_entries || [])
                  .map((e) => `#${e.entry_index} ${e.rule_name} [${e.disposition}]`)
                  .join(" · ")
              )}</td></tr>
            </tbody>
          </table>
          <details>
            <summary class="mono" style="cursor:pointer;font-size:0.78rem;">Inspect ${esc(native.patch_op_count)} canonical WarpTickPatchV1 ops</summary>
            <pre class="prompt-pre">${esc((native.patch_ops || []).join("\n"))}</pre>
          </details>
        </div>
      `
      : `
        <div class="inspector-box" data-testid="zero-commit-box">
          <h3 class="inspector-box-title">
            <span>Zero-Mutation Refusal Step</span>
            <span class="badge badge-destructive">Echo Root Unchanged</span>
          </h3>
          <div>
            Experiment cut advanced to <code>${esc(decision.cut_id)}</code>, while Echo committed tick remained
            <code>${esc(decision.echo_tick_after)}</code> and <code>state_root</code> stayed
            <code title="${esc(decision.post_root_hex)}">${esc(shortHex(decision.post_root_hex, 20))}</code>.
          </div>
        </div>
      `;
  }

  const accessBlocks =
    stIdx < 6
      ? candidates
          .map(
            (c) => `
              <div class="inspector-box">
                <h3 class="inspector-box-title">
                  <span class="mono">${esc(c.label)}</span>
                  <span class="badge mono">Declared Footprint</span>
                </h3>
                <table class="kv-table">
                  <tbody>
                    <tr><th>Declared Reads (${esc((c.declared_reads || []).length)})</th><td class="mono">${esc((c.declared_reads || []).join(", ") || "∅")}</td></tr>
                    <tr><th>Declared Writes (${esc((c.declared_writes || []).length)})</th><td class="mono">${esc((c.declared_writes || []).join(", ") || "∅")}</td></tr>
                  </tbody>
                </table>
              </div>
            `
          )
          .join("")
      : observedList
          .map(
            (a) => `
              <div class="inspector-box" data-testid="footprint-rule-card">
                <h3 class="inspector-box-title">
                  <span class="mono">${esc(a.rule_name)}</span>
                  <span class="badge badge-primary">${esc(a.sound ? "Sound · Enforced" : "Unsound")}</span>
                </h3>
                <div class="brand-subtitle mono">Posture: ${esc(a.posture)} · Undeclared: ${esc(a.undeclared_accesses?.length || 0)}</div>
                <table class="kv-table">
                  <tbody>
                    <tr><th>Declared Reads (${esc(a.declared_reads.length)})</th><td class="mono">${esc(a.declared_reads.join(", "))}</td></tr>
                    <tr><th>Declared Writes (${esc(a.declared_writes.length)})</th><td class="mono">${esc(a.declared_writes.join(", "))}</td></tr>
                    <tr><th>Observed Exec Reads (${esc(a.observed_exec_reads.length)})</th><td class="mono">${esc(a.observed_exec_reads.join(", "))}</td></tr>
                    <tr><th>Observed Exec Writes (${esc(a.observed_exec_writes.length)})</th><td class="mono">${esc(a.observed_exec_writes.join(", "))}</td></tr>
                  </tbody>
                </table>
              </div>
            `
          )
          .join("");

  return `
    ${matrixSectionHtml}
    <div class="inspector-box">
      <h3 class="inspector-box-title">
        <span>Step Admission &amp; Arbitration (${esc(decision.cut_id)})</span>
        <span class="badge mono">${esc(decision.logical_time_ms)} ms</span>
      </h3>
      <div>${esc(stIdx < 6 ? "Evaluating candidate footprint independence…" : decision.summary)}</div>
      <table class="data-table">
        <thead>
          <tr><th>Rank</th><th>Ord</th><th>Candidate</th><th>Disposition</th></tr>
        </thead>
        <tbody>${candRows || `<tr><td colspan="4">Genesis cut (no candidates)</td></tr>`}</tbody>
      </table>
    </div>
    ${nativeHtml}
    ${accessBlocks}
  `;
}

export function renderFootprintsTab(
  container,
  decision,
  footprints,
  selectedMatrixPair,
  callbacks,
  stageContext = null
) {
  if (!decision) {
    container.innerHTML = `<div class="inspector-box">No step decision loaded.</div>`;
    return;
  }

  const stageProgress = stageContext?.stageProgress || null;
  const committedExpanded = Boolean(stageContext?.committedExpanded);
  const progressiveHtml = buildFootprintsInnerHtml(
    decision,
    footprints,
    selectedMatrixPair,
    stageProgress
  );
  const needsDisclosure =
    stageProgress &&
    stageProgress.eventClass === "concurrent_bid_commit" &&
    stageProgress.stageIndex < stageProgress.totalStages;
  const disclosureHtml = needsDisclosure
    ? renderCommittedEvidenceDisclosure(
        buildFootprintsInnerHtml(decision, footprints, selectedMatrixPair, null),
        stageProgress,
        committedExpanded
      )
    : "";

  container.innerHTML = `${progressiveHtml}${disclosureHtml}`;
  container.querySelectorAll("[data-matrix-pair]").forEach((btn) => {
    btn.addEventListener("click", () => {
      callbacks?.onSelectMatrixCell?.(btn.getAttribute("data-matrix-pair"));
    });
  });
  wireCommittedDisclosure(container, callbacks);
}

export function renderCompareTab(container, comparison, branches, leftId, rightId, callbacks) {
  const optionsHtml = (selectedId) =>
    (branches || [])
      .map(
        (b) =>
          `<option value="${esc(b.worldline_id)}" ${b.worldline_id === selectedId ? "selected" : ""}>${esc(b.worldline_id)} · ${esc(b.label)}</option>`
      )
      .join("");

  if (!comparison) {
    container.innerHTML = `<div class="inspector-box">Select two worldlines to compare.</div>`;
    return;
  }

  const fmtPointOrTuple = (point, tuple, isRoot = false) => {
    if (point) {
      const lStr = isRoot
        ? `${point.left_cut_id || "—"} (${shortHex(point.left_detail, 14)})`
        : point.left_detail;
      const rStr = isRoot
        ? `${point.right_cut_id || "—"} (${shortHex(point.right_detail, 14)})`
        : point.right_detail;
      const tag = point.post_fork_ordinal > 0 ? `Event +${point.post_fork_ordinal}` : "Activation";
      return `${tag} — Left: ${lStr} vs Right: ${rStr}`;
    }
    if (!tuple) {
      return "None (identical)";
    }
    const [cutIdx, lVal, rVal] = tuple;
    return `Cut #${cutIdx} — Left: ${isRoot ? shortHex(lVal, 16) : lVal} vs Right: ${isRoot ? shortHex(rVal, 16) : rVal}`;
  };

  const activationText = comparison.branch_activation_cut
    ? `${comparison.branch_activation_cut[0]} — ${comparison.branch_activation_cut[1]}`
    : "None";

  const alignedRowsHtml = (comparison.aligned_rows || [])
    .map((row) => {
      const l = row.left;
      const r = row.right;
      const rowLabel = row.row_label || `#${row.cut_index}`;
      return `
        <tr>
          <td class="mono">${esc(rowLabel)}</td>
          <td>
            ${
              l
                ? `<button type="button" class="btn" style="width:100%;justify-content:flex-start;text-align:left;" data-seek-wl="${esc(comparison.left_worldline_id)}" data-seek-cut="${esc(l.cut_index)}">
                    <span class="mono">${esc(l.cut_id)}</span> · ${esc(l.summary)}
                  </button>`
                : `<span class="brand-subtitle">—</span>`
            }
          </td>
          <td>
            ${
              r
                ? `<button type="button" class="btn" style="width:100%;justify-content:flex-start;text-align:left;" data-seek-wl="${esc(comparison.right_worldline_id)}" data-seek-cut="${esc(r.cut_index)}">
                    <span class="mono">${esc(r.cut_id)}</span> · ${esc(r.summary)}
                  </button>`
                : `<span class="brand-subtitle">—</span>`
            }
          </td>
          <td>${row.equal_roots ? `<span class="badge">Equal Root</span>` : `<span class="badge badge-accent">Diverged</span>`}</td>
        </tr>
      `;
    })
    .join("");

  container.innerHTML = `
    <div class="inspector-box" data-testid="compare-summary-box">
      <h3 class="inspector-box-title"><span>Side-by-Side Worldline Comparison</span></h3>
      <div class="toolbar-group">
        <label class="brand-subtitle" for="cmp-left-select">Left</label>
        <select id="cmp-left-select" data-testid="cmp-left-select" class="select-input">${optionsHtml(leftId)}</select>
        <label class="brand-subtitle" for="cmp-right-select">Right</label>
        <select id="cmp-right-select" data-testid="cmp-right-select" class="select-input">${optionsHtml(rightId)}</select>
      </div>
      <table class="kv-table">
        <tbody>
          <tr><th>Common Ancestor Cut</th><td class="mono" data-testid="cmp-common-cut">${esc(comparison.common_cut_id)} (${esc(shortHex(comparison.common_root_hex, 18))})</td></tr>
          <tr><th>Branch Activation Step</th><td class="mono" data-testid="cmp-branch-activation">${esc(activationText)}</td></tr>
          <tr><th>First Changed Input</th><td data-testid="cmp-first-input">${esc(
            fmtPointOrTuple(comparison.first_changed_input_point, comparison.first_changed_input)
          )}</td></tr>
          <tr><th>First Changed Decision</th><td data-testid="cmp-first-decision">${esc(
            fmtPointOrTuple(comparison.first_changed_decision_point, comparison.first_changed_decision)
          )}</td></tr>
          <tr><th>First Changed State Root</th><td class="mono" data-testid="cmp-first-root">${esc(
            fmtPointOrTuple(comparison.first_changed_root_point, comparison.first_changed_root, true)
          )}</td></tr>
        </tbody>
      </table>
    </div>
    <div class="inspector-box">
      <h3 class="inspector-box-title"><span>Post-Ancestor Event Alignment (from ${esc(comparison.common_cut_id)})</span></h3>
      <table class="data-table" data-testid="cmp-aligned-table">
        <thead>
          <tr><th>Stage</th><th>${esc(comparison.left_worldline_id)}</th><th>${esc(comparison.right_worldline_id)}</th><th>Root</th></tr>
        </thead>
        <tbody>${alignedRowsHtml}</tbody>
      </table>
    </div>
  `;

  const leftSel = container.querySelector("#cmp-left-select");
  const rightSel = container.querySelector("#cmp-right-select");
  const triggerChange = () => {
    callbacks?.onChangeComparePair?.(leftSel.value, rightSel.value);
  };
  leftSel?.addEventListener("change", triggerChange);
  rightSel?.addEventListener("change", triggerChange);

  container.querySelectorAll("[data-seek-wl]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const wl = btn.getAttribute("data-seek-wl");
      const cut = Number(btn.getAttribute("data-seek-cut"));
      callbacks?.onSeekCut?.(wl, cut);
    });
  });
}

export function renderA1CausalChainBlock(chain, masked = false, dueTimeMs = 23600) {
  if (!chain || !chain.director_consumer_entry || !chain.chat_producer_entry) {
    return "";
  }
  const focus = chain.focus || null;
  const dirEntry = chain.director_consumer_entry;
  const chatEntry = chain.chat_producer_entry;
  const award = chain.rederived_chat_award || null;
  const parentHex = chain.cited_chat_parent_ref_hex || "";
  const bidRows = (chain.round_bid_scores || [])
    .map((b) => {
      const rawTxt = b.raw_score_tenths == null ? "Pass" : String(b.raw_score_tenths);
      const penTxt = b.raw_score_tenths == null ? "—" : b.recency_penalty_tenths > 0 ? `-${b.recency_penalty_tenths}` : "0";
      const finalTxt = b.final_score_tenths == null ? "—" : String(b.final_score_tenths);
      const winCell = masked
        ? "[MASKED]"
        : b.is_winner
          ? `<strong>WINNER (&gt;= ${esc(b.threshold_tenths)})</strong>`
          : b.final_score_tenths == null
            ? "Abstained"
            : `Below ${esc(b.threshold_tenths)}`;
      return `
        <tr>
          <td class="mono">${esc(b.agent_id)}</td>
          <td class="mono">${esc(rawTxt)}</td>
          <td class="mono">${esc(penTxt)}</td>
          <td class="mono">${esc(finalTxt)}</td>
          <td class="mono">${winCell}</td>
        </tr>
      `;
    })
    .join("");

  return `
    <div class="inspector-box" data-testid="a1-causal-chain-box">
      <h3 class="inspector-box-title">
        <span>A.1 Ticketed Causal Receipt Chain</span>
        <span class="badge badge-primary mono" data-testid="a1-completeness-badge">${esc(chain.history_completeness)}</span>
      </h3>
      <table class="kv-table">
        <tbody>
          <tr>
            <th>1. <code>FocusLeaseV1</code></th>
            <td class="mono" data-testid="a1-chain-focus">${
              masked || !focus
                ? `[PENDING / MASKED UNTIL ${esc(dueTimeMs)} ms]`
                : `<strong>${esc(focus.lease_id)}</strong> (<code>${esc(focus.winner_agent_id)}</code> · target <code>${esc(focus.target_graph_node_id)}</code>)`
            }</td>
          </tr>
          <tr>
            <th>2. <code>W_director</code> Consumer Receipt</th>
            <td class="mono" data-testid="a1-chain-director-entry">tick ${esc(dirEntry.worldline_tick_after)} · global ${esc(dirEntry.commit_global_tick)} · sub ${esc(shortHex(dirEntry.submission_id_hex, 14))}</td>
          </tr>
          <tr>
            <th>3. <code>CausalTickReceiptRef</code> Parent</th>
            <td class="mono" data-testid="a1-chain-parent-ref">176B ref ${esc(shortHex(parentHex, 24))}…</td>
          </tr>
          <tr>
            <th>4. <code>W_chat</code> Producer Receipt</th>
            <td class="mono" data-testid="a1-chain-chat-entry">tick ${esc(chatEntry.worldline_tick_after)} · global ${esc(chatEntry.commit_global_tick)} · commit ${esc(shortHex(chatEntry.commit_hash_hex, 16))}</td>
          </tr>
          <tr>
            <th>5. <code>derive_floor_award</code></th>
            <td class="mono" data-testid="a1-chain-derived-award">${
              award
                ? masked
                  ? `round <code>${esc(award.round_id)}</code> (ord #${esc(chain.resolved_bid_round_ordinal)}, bots_before=${esc(chain.consecutive_bots_before)}) · [WINNER MASKED]`
                  : `round <code>${esc(award.round_id)}</code> (ord #${esc(chain.resolved_bid_round_ordinal)}, bots_before=${esc(chain.consecutive_bots_before)}) → <strong>${esc(award.winner_agent_id)}</strong> (<code>${esc(award.lease_id)}</code>)`
                : "none"
            }</td>
          </tr>
          <tr>
            <th>6. Fresh-Host WAL Recovery</th>
            <td class="mono" data-testid="a1-chain-wal-status">${
              chain.in_memory_wal_fresh_restore_verified ? "VERIFIED (1:1 live vs restored fresh host)" : "UNVERIFIED"
            }</td>
          </tr>
        </tbody>
      </table>
      <table class="data-table" style="margin-top:0.5rem;" data-testid="a1-chain-bids-table">
        <thead><tr><th>Agent</th><th>Raw</th><th>Recency</th><th>Final</th><th>Outcome</th></tr></thead>
        <tbody>${bidRows}</tbody>
      </table>
    </div>
  `;
}

export function renderLyingBridgeAttemptBlock(lie) {
  if (!lie) {
    return "";
  }
  return `
    <div class="inspector-box" data-testid="lying-bridge-inspector-box" style="border-color:var(--destructive);">
      <h3 class="inspector-box-title">
        <span>Lying Bridge Inspector · Live Consumer Pre-Commit Guard</span>
        <span class="badge badge-destructive mono" data-testid="lying-bridge-withheld-badge">FOCUS WITHHELD</span>
      </h3>
      <div class="brand-subtitle" data-testid="lying-bridge-fixture-disclosure">
        <code>[SYNTHETIC LYING COURIER INJECTION]</code> Four distinct architectural operations separated:
      </div>
      <table class="kv-table">
        <tbody>
          <tr>
            <th>1. Citation Recording</th>
            <td class="mono" data-testid="lying-bridge-citation-recorded">
              <code>TrustedRuntimeHost</code> intake records 176B <code>IngressCausalParent::TickReceipt</code> citation (does not evaluate domain award semantics at admission)
            </td>
          </tr>
          <tr>
            <th>2. Retained Parent Check</th>
            <td class="mono" data-testid="lying-bridge-parent-green" style="color:var(--success, #16a34a);">
              <strong>GREEN · VALID</strong> (176B <code>CausalTickReceiptRef</code> ${esc(shortHex(lie.cited_parent_receipt_ref_hex, 20))}… resolved in <code>W_chat</code> retained provenance at tick ${esc(lie.cited_parent_chat_tick_after)})
            </td>
          </tr>
          <tr>
            <th>3. <code>derive_floor_award</code> Law</th>
            <td class="mono" data-testid="lying-bridge-award-red" style="color:var(--destructive);">
              <strong>RED · MISMATCH</strong> (domain award law on cited <code>W_chat</code> transition derived <code>${esc(lie.derived_expected_winner)}</code> / <code>${esc(lie.derived_expected_lease_id)}</code>; courier claimed <code>${esc(lie.claimed_payload_winner)}</code>)
            </td>
          </tr>
          <tr>
            <th>4. Live Consumer Guard</th>
            <td class="mono" data-testid="lying-bridge-guard-detail">
              <code>W_director</code> tick ${esc(lie.director_tick_unchanged)} unchanged · <code>FocusLease == None</code> · ${esc(lie.guard_rejection_reason)}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  `;
}

export function renderDirectorTab(container, directorState, coldReplayReport) {
  if (!directorState || !directorState.active) {
    container.innerHTML = `
      <div class="inspector-box" data-testid="director-inactive-box">
        <h3 class="inspector-box-title"><span>Director Worldline (<code>w_director</code>)</span></h3>
        <div class="brand-subtitle">
          Click <strong>Rehearse Award (Gate A)</strong> in the top toolbar to run Scene 04's independent
          director worldline alongside <code>W_chat</code>.
        </div>
      </div>
    `;
    return;
  }

  const cur = directorState.current_cut || {};
  const snap = cur.snapshot || {};
  const masked = Boolean(snap.mask_winner_spoilers);
  const obs = snap.observed || null;
  const focus = snap.focus || null;
  const obstr = snap.obstruction || null;
  const subjectCut = directorState.subject_award_cut || {};
  const subjectNative = subjectCut.native_echo || null;
  const dirNative = cur.native_echo || null;

  const obstructionHtml = obstr
    ? `
      <div class="inspector-box" data-testid="director-obstruction-box" style="border-color:var(--destructive);">
        <h3 class="inspector-box-title">
          <span>Reveal Frozen · Late Evidence Obstruction</span>
          <span class="badge badge-destructive mono">${esc(obstr.missing_predicate)}</span>
        </h3>
        <table class="kv-table">
          <tbody>
            <tr><th>Cue ID</th><td class="mono">${esc(obstr.cue_id)}</td></tr>
            <tr><th>Frozen At Director Cut</th><td class="mono">c${esc(obstr.frozen_at_director_cut)} (${esc(obstr.frozen_at_playhead_ms)} ms)</td></tr>
            <tr><th>Missing Predicate</th><td class="mono"><code>${esc(obstr.missing_predicate)}</code></td></tr>
          </tbody>
        </table>
      </div>
    `
    : "";

  const focusHtml = focus
    ? `
      <div class="inspector-box" data-testid="director-focus-box">
        <h3 class="inspector-box-title">
          <span>Committed Camera Decision · <code>FocusLeaseV1</code></span>
          <span class="badge badge-primary mono">${esc(focus.committed_by_rule)}</span>
        </h3>
        <table class="kv-table">
          <tbody>
            <tr><th>Focused Lease</th><td class="mono"><strong>${esc(focus.lease_id)}</strong> (winner: <code>${esc(focus.winner_agent_id)}</code>)</td></tr>
            <tr><th>Consumed Observation</th><td class="mono">${esc(focus.consumed_observation_id)} (req <code>${esc(focus.request_id)}</code>)</td></tr>
            <tr><th>Subject Cut Coordinate</th><td class="mono">${esc(focus.subject_branch)} tick ${esc(focus.subject_tick_after)}</td></tr>
            <tr><th>Committed At Playhead</th><td class="mono">${esc(focus.committed_at_playhead_ms)} ms (policy rev ${esc(focus.camera_policy_revision)})</td></tr>
            <tr><th>Pointer Motion Window</th><td class="mono">${esc(focus.pointer_motion_start_ms)} ms → press ${esc(focus.pointer_press_ms)} ms → release ${esc(focus.pointer_release_ms)} ms (${esc(focus.path_easing_version)})</td></tr>
          </tbody>
        </table>
      </div>
    `
    : `
      <div class="inspector-box" data-testid="director-focus-pending-box">
        <h3 class="inspector-box-title">
          <span>Camera Focus Pending</span>
          <span class="badge mono">${esc(snap.reveal_phase)}</span>
        </h3>
        <div class="brand-subtitle">
          <code>FocusLeaseV1</code> requires BOTH <code>ObservedFloorAward</code> and <code>playhead_ms &gt;= ${esc(snap.due_time_ms)}</code>.
          Winning actor &amp; lease remain masked across all panes until both prerequisites hold.
        </div>
      </div>
    `;

  const obsHtml = obs
    ? `
      <div class="inspector-box" data-testid="director-observation-box">
        <h3 class="inspector-box-title">
          <span>Director <code>ObservedFloorAward</code></span>
          <span class="badge mono">${esc(obs.source_posture)}</span>
        </h3>
        <table class="kv-table">
          <tbody>
            <tr><th>Observation ID</th><td class="mono">${esc(obs.observation_id)}</td></tr>
            <tr><th>Round &amp; Epoch</th><td class="mono">${esc(obs.round_id)} · epoch ${esc(obs.epoch)}</td></tr>
            <tr><th>Observed Winner &amp; Lease</th><td class="mono">${
              masked
                ? `<span data-testid="director-masked-winner">[MASKED UNTIL DUE TIME ${esc(snap.due_time_ms)} ms]</span>`
                : `<strong>${esc(obs.winner_agent_id)}</strong> → <code>${esc(obs.lease_id)}</code>`
            }</td></tr>
            <tr><th>Subject Commit &amp; Root</th><td class="mono">${esc(shortHex(obs.subject_commit_hash_hex, 16))} / ${esc(shortHex(obs.subject_state_root_hex, 16))}</td></tr>
            <tr><th>Canonical Envelope Digest</th><td class="mono">${esc(shortHex(obs.bound_envelope_digest_hex, 20))}</td></tr>
          </tbody>
        </table>
      </div>
    `
    : "";

  const journalRows = (directorState.bridge?.journal || [])
    .map((j) => {
      const stKey = typeof j.status === "object" ? Object.keys(j.status)[0] : String(j.status);
      return `
        <tr>
          <td class="mono">${esc(j.action_id)} (#${esc(j.attempt)})</td>
          <td class="mono">${esc(j.provenance_posture)}</td>
          <td class="mono">${esc(shortHex(j.response_digest_hex, 14))}</td>
          <td class="mono">${esc(stKey)}</td>
        </tr>
      `;
    })
    .join("");

  container.innerHTML = `
    <div class="inspector-box" data-testid="director-summary-box">
      <h3 class="inspector-box-title">
        <span><code>W_director</code> State (${esc(cur.cut_id)})</span>
        <span class="badge badge-primary mono">${esc(directorState.provenance_posture)}</span>
      </h3>
      <table class="kv-table">
        <tbody>
          <tr><th>Separate WarpIds</th><td class="mono">dir=${esc(shortHex(directorState.director_warp_id_hex, 12))} ≠ chat=${esc(shortHex(directorState.subject_warp_id_hex, 12))}</td></tr>
          <tr><th>Playhead &amp; Reveal Phase</th><td class="mono">${esc(snap.playhead_ms)} ms · <strong>${esc(snap.reveal_phase)}</strong></td></tr>
          <tr><th>Crossed Markers</th><td class="mono">${esc((snap.crossed_markers || []).join(", ") || "none")}</td></tr>
          <tr><th>Director Echo Tick &amp; Root</th><td class="mono">tick ${esc(cur.echo_tick_after)} · ${esc(shortHex(cur.post_root_hex, 18))}</td></tr>
          ${
            dirNative
              ? `<tr><th>Director CommitReceipt</th><td class="mono">tx ${esc(dirNative.tx_id)} · ${esc(shortHex(dirNative.decision_digest_hex, 16))}</td></tr>`
              : ""
          }
          ${
            subjectNative
              ? `<tr><th>Subject Award Commit</th><td class="mono">${esc(subjectCut.cut_id)} · tx ${esc(subjectNative.tx_id)} · ${esc(shortHex(subjectNative.commit_hash_hex, 16))}</td></tr>`
              : ""
          }
          ${
            coldReplayReport
              ? `<tr><th>Disconnected Cold Replay</th><td class="mono" data-testid="director-cold-replay-status">${
                  coldReplayReport.passed
                    ? `PASSED (${esc(coldReplayReport.cuts_verified)} cuts · subject_access_disabled=true)`
                    : `FAILED`
                }</td></tr>`
              : ""
          }
        </tbody>
      </table>
    </div>
    ${renderLyingBridgeAttemptBlock(directorState.lying_bridge_attempt)}
    ${obstructionHtml}
    ${focusHtml}
    ${obsHtml}
    ${renderA1CausalChainBlock(directorState.trusted_a1_causal_chain, masked, snap.due_time_ms)}
    <div class="inspector-box" data-testid="director-bridge-journal-box">
      <h3 class="inspector-box-title">
        <span>Bridge Delivery Journal</span>
        <span class="badge mono">${esc((directorState.bridge?.grants || []).join(", "))}</span>
      </h3>
      <table class="data-table">
        <thead><tr><th>Action</th><th>Posture</th><th>Bytes Digest</th><th>Status</th></tr></thead>
        <tbody>${journalRows || `<tr><td colspan="4">No bridge deliveries yet</td></tr>`}</tbody>
      </table>
    </div>
  `;
}
