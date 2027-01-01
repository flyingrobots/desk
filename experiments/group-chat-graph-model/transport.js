// Browser host & transport coordinator talking exclusively to real Echo `warp-core` WASM (`./pkg/group_chat_kernel.js`).
// Implements Cinematic contention pacing (§2), persistent camera controls (§1), stage HUD (§3–§5),
// and auto-following pinned inspector explanations (§6). No `engine.js` fallback exists.

import { GraphWorkbenchView, prefersReducedMotion } from "./graph-view.js";
import {
  renderCompareTab,
  renderDirectorTab,
  renderFootprintsTab,
  renderProvenanceTab,
} from "./inspector.js";
import { evaluatePointerWitness } from "./pointer-witness.js";
import { createDeck, precedingAward } from "./rewind.mjs";
import { playTapeView } from "./tape-view.mjs";

// Application `KernelPort::dispatch_intent` EINT operation IDs (matching `rust/chat-kernel/src/protocol.rs`)
const APP_OP_STEP_BATCH = 0x4341_0001;
const APP_OP_FORK_FROM_CUT = 0x4341_0002;
const APP_OP_SEEK_CUT = 0x4341_0003;
const APP_OP_RESET_CURSOR = 0x4341_0004;
const APP_OP_LOAD_SCENARIO = 0x4341_0005;
const APP_OP_REHEARSE_AWARD_START = 0x4341_000a;
const APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE = 0x4341_000b;
const APP_OP_REHEARSE_AWARD_ADVANCE_TIME = 0x4341_000c;
const APP_OP_REHEARSE_AWARD_SCRUB = 0x4341_000d;
const APP_OP_REHEARSE_AWARD_RECONCILE = 0x4341_000e;
const APP_OP_REHEARSE_AWARD_EXIT = 0x4341_000f;
const APP_OP_REHEARSE_AWARD_INJECT_LIE = 0x4341_0010;

// Application `KernelPort::observe` Query IDs (matching `rust/chat-kernel/src/protocol.rs`)
const QUERY_CHAT_ROOM = 0x4351_0001;
const QUERY_CHAT_GRAPH = 0x4351_0002;
const QUERY_CHAT_DECISION = 0x4351_0003;
const QUERY_CHAT_FOOTPRINTS = 0x4351_0004;
const QUERY_CHAT_PROVENANCE = 0x4351_0005;
const QUERY_CHAT_HISTORY = 0x4351_0006;
const QUERY_CHAT_COMPARE = 0x4351_0007;
const QUERY_CHAT_COLD_REPLAY = 0x4351_0008;
const QUERY_CHAT_RAW_LEDGER = 0x4351_000a;
const QUERY_CHAT_ENGINE_CONFLICT_CONTROL = 0x4351_000b;
const QUERY_DIRECTOR_STATE = 0x4351_000c;
const QUERY_DIRECTOR_COLD_REPLAY = 0x4351_000d;
const QUERY_TRUSTED_HOST_A1_SMOKE = 0x4351_000e;
const QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY = 0x4351_000f;
const QUERY_PRESENT_EXPORT_BUNDLE = 0x4351_0010;
const QUERY_PRESENT_RECOVER_BUNDLE = 0x4351_0011;
const QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE = 0x4351_0012;

// Tunable presentation defaults (§2 — completely independent of WASM simulation logical_time_ms!)
export const CINEMATIC_DURATIONS_MS = {
  genesis: 400,
  routine_transition: 400,
  message_append: 800,
  round_creation: 1200,
  concurrent_bid_commit: 2500,
  bid_resolution: 3000,
  human_interruption: 2500,
  stale_completion_refusal: 3000,
  worldline_divergence: 3000,
};

function esc(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function shortHex(hexStr, len = 12) {
  const s = String(hexStr ?? "");
  return s.length > len ? `${s.slice(0, len)}…` : s;
}

function formatMs(msStr) {
  const n = Number(msStr ?? 0);
  return `${Number.isFinite(n) ? n.toLocaleString("en-US") : msStr} ms`;
}

const state = {
  wasm: null,
  ready: false,
  loadedScenario: "wallet",
  history: null,
  room: null,
  graph: null,
  decision: null,
  footprints: null,
  provenance: null,
  comparison: null,
  directorState: null,
  directorColdReplay: null,
  displayPlayheadMs: 0,
  shotPlaying: false,
  shotRafId: 0,
  shotAnchorPerfMs: 0,
  shotAnchorPlayheadMs: 0,
  lastPointerWitness: null,
  dispatchIntentCount: 0,
  selectedFocusId: null,
  selectedMatrixPair: null,
  selectableIds: [],
  graphMode: "room_state",
  cameraMode: "follow", // "follow" | "fit" | "free"
  playbackMode: "cinematic", // "cinematic" | "normal" | "instant" | "manual"
  cinematicSpeedScale: 1.0,
  inspectorTab: "provenance",
  inspectorPinned: false,
  activeStageProgress: null,
  committedEvidenceExpanded: false,
  presentationMode: false,
  presTranscriptOpen: false,
  presInspectorOpen: true,
  presInspectorManualOverride: null,
  compareLeft: "w0",
  compareRight: "w1",
  autoplayActive: false,
  autoplayTimeout: null,
  spaceLeaderArmedUntil: 0,
  liveSeq: 1,
  graphView: null,
  themePreference: localStorage.getItem("echo-chat-theme") || "system",
};

// --- Theme handling ---
function applyTheme(pref) {
  state.themePreference = pref;
  try {
    localStorage.setItem("echo-chat-theme", pref);
  } catch {
    // ignore storage errors in private contexts
  }
  const sel = document.getElementById("theme-select");
  if (sel && sel.value !== pref) {
    sel.value = pref;
  }
  const prefersDark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
  const useDark = pref === "dark" || (pref === "system" && prefersDark);
  document.documentElement.classList.toggle("dark", useDark);
}

function cycleTheme() {
  const order = ["system", "light", "dark"];
  const next = order[(order.indexOf(state.themePreference) + 1) % order.length];
  applyTheme(next);
}

// --- Real Echo WASM ABI calls ---
function dispatchAppOp(opId, varsObj = null, { rewind = false } = {}) {
  if (!rewind) clearPreview();
  state.dispatchIntentCount += 1;
  const jsonVars = varsObj === null ? "" : JSON.stringify(varsObj);
  const eintBytes = state.wasm.pack_app_intent_eint(opId, jsonVars);
  const respCbor = state.wasm.dispatch_intent(eintBytes);
  const decoded = JSON.parse(state.wasm.decode_dispatch_envelope_json(respCbor));
  if (!decoded.ok) {
    throw new Error(`ABI dispatch error (${decoded.code}): ${decoded.message}`);
  }
  return decoded;
}

function observeHead(worldlineId = "w0") {
  const reqCbor = state.wasm.pack_head_observe_cbor(worldlineId);
  const obsCbor = state.wasm.observe(reqCbor);
  const decoded = JSON.parse(state.wasm.decode_observe_envelope_json(obsCbor));
  if (!decoded.ok) {
    throw new Error(`ABI observe(Head) error (${decoded.code}): ${decoded.message}`);
  }
  return decoded;
}

function observeQuery(worldlineId, queryId, varsObj = null) {
  const jsonVars = varsObj === null ? "" : JSON.stringify(varsObj);
  const reqCbor = state.wasm.pack_query_observe_cbor(worldlineId, queryId, jsonVars);
  const obsCbor = state.wasm.observe(reqCbor);
  const decoded = JSON.parse(state.wasm.decode_observe_envelope_json(obsCbor));
  if (!decoded.ok) {
    throw new Error(`ABI observe(Query) error (${decoded.code}): ${decoded.message}`);
  }
  return decoded.payload?.data;
}

// --- Duration Calculation (§2) ---
function computeAnimationDurationMs(choreo, forStepChoreo = true) {
  if (state.playbackMode === "instant" || prefersReducedMotion()) {
    return 0;
  }
  if (state.playbackMode === "normal") {
    return 520;
  }
  if (state.playbackMode === "manual") {
    return forStepChoreo ? 450 : 0;
  }
  const evClass = choreo?.event_class || "routine_transition";
  const base = CINEMATIC_DURATIONS_MS[evClass] ?? choreo?.suggested_duration_ms ?? 400;
  return Math.max(0, Math.round(base * state.cinematicSpeedScale));
}

// --- Inspector Pin & Auto-Follow (§6) ---
function setInspectorPinned(pinned) {
  state.inspectorPinned = Boolean(pinned);
  const btn = document.getElementById("btn-pin-inspector");
  if (!btn) {
    return;
  }
  btn.setAttribute("aria-pressed", String(state.inspectorPinned));
  btn.classList.toggle("btn-active", state.inspectorPinned);
  btn.textContent = state.inspectorPinned ? "Pinned (Manual)" : "Auto-Follow";
}

function applyAutoFollowInspector(choreo) {
  if (state.inspectorPinned || !choreo?.recommended_inspector) {
    return;
  }
  const rec = choreo.recommended_inspector;
  if (rec.tab) {
    state.inspectorTab = rec.tab;
  }
  if (rec.focus_id) {
    state.selectedFocusId = rec.focus_id;
  }
  if (rec.compare_left) {
    state.compareLeft = rec.compare_left;
  }
  if (rec.compare_right) {
    state.compareRight = rec.compare_right;
  }
}

function isInspectorRelevantForCut(choreo, room, decision) {
  if (state.inspectorPinned) {
    return true;
  }
  const ev = choreo?.event_class || "";
  if (
    ev === "concurrent_bid_commit" ||
    ev === "bid_resolution" ||
    ev === "human_interruption" ||
    ev === "stale_completion_refusal" ||
    ev === "worldline_divergence"
  ) {
    return true;
  }
  const tag = decision?.milestone_tag || "";
  if (
    tag === "bot_reply_published" ||
    tag === "generation_started" ||
    tag === "direct_request_granted" ||
    (room && !room.room_mutated && room.cut_index > 0)
  ) {
    return true;
  }
  return false;
}

function updatePresentationToast() {
  const toast = document.getElementById("presentation-msg-toast");
  if (!toast) {
    return;
  }
  const unchangedShowing = !document.getElementById("unchanged-root-callout")?.hidden;
  if (!state.presentationMode || state.presTranscriptOpen || unchangedShowing) {
    toast.hidden = true;
    toast.textContent = "";
    return;
  }
  const msgs = state.room?.transcript?.messages || [];
  if (msgs.length === 0) {
    toast.hidden = true;
    toast.textContent = "";
    return;
  }
  const tail = msgs[msgs.length - 1];
  const prefix = tail.is_agent ? "🤖 " : "";
  toast.hidden = false;
  toast.textContent = `Latest (${tail.message_id}) · ${tail.author_id}: ${prefix}${tail.text}`;
}

function syncPresentationLayout({ animateInspectorSlide = true } = {}) {
  const shell = document.querySelector(".app-shell");
  if (!shell) {
    return;
  }
  const shouldShowInspector = state.presentationMode
    ? state.presInspectorManualOverride !== null
      ? state.presInspectorManualOverride
      : isInspectorRelevantForCut(state.graph?.step_choreography, state.room, state.decision)
    : true;

  const prevInspectorOpen = state.presInspectorOpen;
  state.presInspectorOpen = shouldShowInspector;

  shell.classList.toggle("is-presentation", state.presentationMode);
  shell.classList.toggle("has-pres-transcript", state.presentationMode && state.presTranscriptOpen);
  shell.classList.toggle("has-pres-inspector", state.presentationMode && shouldShowInspector);

  const presBtn = document.getElementById("btn-presentation");
  if (presBtn) {
    presBtn.setAttribute("aria-pressed", String(state.presentationMode));
    presBtn.classList.toggle("btn-active", state.presentationMode);
    presBtn.innerHTML = state.presentationMode
      ? `Exit Present <kbd>v</kbd>`
      : `Present <kbd>v</kbd>`;
  }

  const txBtn = document.getElementById("btn-pres-transcript");
  if (txBtn) {
    const msgCount = state.room?.transcript?.messages?.length || 0;
    txBtn.setAttribute("aria-pressed", String(state.presTranscriptOpen));
    txBtn.classList.toggle("btn-active", state.presTranscriptOpen);
    txBtn.textContent = `Transcript (${msgCount})`;
  }

  const inspBtn = document.getElementById("btn-pres-inspector");
  if (inspBtn) {
    inspBtn.setAttribute("aria-pressed", String(shouldShowInspector));
    inspBtn.classList.toggle("btn-active", shouldShowInspector);
    inspBtn.textContent = shouldShowInspector ? "Hide Inspector" : "Show Inspector";
  }

  updatePresentationToast();

  if (
    state.presentationMode &&
    animateInspectorSlide &&
    !prevInspectorOpen &&
    shouldShowInspector &&
    !prefersReducedMotion() &&
    state.playbackMode !== "instant" &&
    typeof window.gsap !== "undefined"
  ) {
    const pane = document.getElementById("right-inspector-pane");
    if (pane) {
      window.gsap.fromTo(
        pane,
        { x: 24, opacity: 0.25 },
        { x: 0, opacity: 1, duration: 0.24, ease: "power2.out", clearProps: "transform,opacity" }
      );
    }
  }
}

function togglePresentationMode(forceVal = null) {
  state.presentationMode =
    typeof forceVal === "boolean" ? forceVal : !state.presentationMode;
  if (state.presentationMode) {
    state.presTranscriptOpen = false;
    state.presInspectorManualOverride = null;
  }
  syncPresentationLayout({ animateInspectorSlide: true });
  if (state.graphView && state.cameraMode !== "free" && state.graphView.lastPositioned) {
    state.graphView.applyCameraForPositioned(state.graphView.lastPositioned, {
      animate: state.playbackMode !== "instant",
      forceReframe: true,
    });
  }
}

function computeProgressiveExplanation(choreo, decision, stageInfo) {
  const baseExp = choreo?.deterministic_explanation;
  const isRefusalSettled = choreo?.event_class === "stale_completion_refusal";
  if (!stageInfo || stageInfo.stageIndex >= stageInfo.totalStages) {
    return {
      headline: baseExp?.headline || decision?.summary || "Room state loaded",
      detail: baseExp?.detail || "",
      isRefusal: isRefusalSettled,
    };
  }

  const ev = stageInfo.eventClass;
  const s = stageInfo.stageIndex;

  if (ev === "bid_resolution" && choreo?.arbitration_card) {
    const arb = choreo.arbitration_card;
    if (s === 1) {
      return {
        headline: "Stage 1/7 · Inspecting recency window",
        detail: "Checking the last 2 published transcript messages before scoring agent bids.",
        isRefusal: false,
      };
    }
    if (s === 2) {
      return {
        headline: "Stage 2/7 · Tracing recent message authors",
        detail: `Following authorship edges on the last 2 messages: [${(arb.recent_two_authors || []).join(", ")}].`,
        isRefusal: false,
      };
    }
    if (s === 3) {
      return {
        headline: "Stage 3/7 · Applying −20 recency penalty",
        detail: "Agents who spoke in the last 2 turns receive a −20 score penalty to prevent floor monopoly.",
        isRefusal: false,
      };
    }
    if (s === 4) {
      return {
        headline: `Stage 4/7 · Revealing qualifying threshold (${arb.threshold_tenths})`,
        detail: "Threshold escalates with consecutive bot turns (70 + 15 × consecutive_bots).",
        isRefusal: false,
      };
    }
    if (s === 5) {
      return {
        headline: arb.winner_agent_id
          ? `Stage 5/7 · @${arb.winner_agent_id} clears qualifying threshold`
          : "Stage 5/7 · No candidate cleared qualifying threshold",
        detail: `Comparing penalized scores against threshold ${arb.threshold_tenths}.`,
        isRefusal: false,
      };
    }
    return {
      headline: "Stage 6/7 · Retiring BidRound & BidSlots",
      detail: `Archiving round ${arb.round_id} outcomes into the causal ledger before updating Floor authority.`,
      isRefusal: false,
    };
  }

  if (ev === "concurrent_bid_commit") {
    const steps = [
      ["Stage 1/7 · Incoming bid submissions", "External bid envelopes arrive at the host admission boundary."],
      ["Stage 2/7 · Shared read dependencies (R/R)", "Candidates read Floor and BidRound concurrently; shared reads never conflict."],
      ["Stage 3/7 · Slot write targets", "Checking whether each candidate writes to an isolated per-agent BidSlot."],
      ["Stage 4/7 · Pairwise footprint independence matrix", "Computing R/W and W/W resource intersections across all candidate pairs."],
      ["Stage 5/7 · Selecting pairwise-independent set", "Admitting non-conflicting candidates in deterministic rank/ordinal order."],
      ["Stage 6/7 · Executing atomic transaction", "Applying independent cmd/chat/record_bid rewrites in a single Echo commit."],
    ];
    const picked = steps[s - 1] || steps[steps.length - 1];
    return { headline: picked[0], detail: picked[1], isRefusal: false };
  }

  if (ev === "human_interruption" && choreo?.interruption_card) {
    const ic = choreo.interruption_card;
    const steps = [
      [
        "Stage 1/5 · Active agent authority in flight",
        `@${ic.revoked_holder_agent_id || "agent"} currently holds an active lease and generation invocation.`,
      ],
      [
        "Stage 2/5 · Rank 1 human message arrives",
        "Human submissions preempt in-flight bot activity at arbitration Rank 1.",
      ],
      [
        `Stage 3/5 · Advancing Floor epoch ${ic.epoch_before} → ${ic.epoch_after}`,
        `Monotonic epoch bump invalidates any late completion bound to epoch ${ic.epoch_before}.`,
      ],
      [
        "Stage 4/5 · Revoking active lease & invocation",
        "Authority terminates on Floor while full provenance remains preserved in the causal ledger.",
      ],
    ];
    const picked = steps[s - 1] || steps[steps.length - 1];
    return { headline: picked[0], detail: picked[1], isRefusal: false };
  }

  if (ev === "stale_completion_refusal" && choreo?.refusal_card) {
    const rc = choreo.refusal_card;
    const steps = [
      [
        "Stage 1/4 · Late completion arrives at host boundary",
        `@${rc.actor_id || "agent"} submits a reply generated under an earlier invocation.`,
        false,
      ],
      [
        "Stage 2/4 · Checking expected vs current Floor epoch",
        `Completion expected epoch ${rc.expected_epoch ?? "stale"}, while Floor is now at epoch ${rc.actual_epoch}.`,
        false,
      ],
      [
        `Stage 3/4 · Rejected pre-ingress (${rc.code})`,
        "Filtered before Engine::commit_with_state so zero stale ingress nodes enter WARP state.",
        true,
      ],
    ];
    const picked = steps[s - 1] || steps[steps.length - 1];
    return { headline: picked[0], detail: picked[1], isRefusal: picked[2] };
  }

  return {
    headline: stageInfo.label,
    detail: baseExp?.detail || "",
    isRefusal: false,
  };
}

// --- State Refresh & Rendering ---
function refreshAllFromWasm({
  playChoreography = false,
  forceCameraReframe = false,
  applyInspectorRecommendation = false,
} = {}) {
  state.graphView?.settleImmediately();
  state.activeStageProgress = null;
  state.committedEvidenceExpanded = false;

  state.history = observeQuery("w0", QUERY_CHAT_HISTORY);
  const wl = state.history.cursor_worldline_id;
  const cutIdx = state.history.cursor_cut_index;

  state.room = observeQuery(wl, QUERY_CHAT_ROOM, { worldline_id: wl, cut_index: cutIdx });
  state.graph = observeQuery(wl, QUERY_CHAT_GRAPH, { worldline_id: wl, cut_index: cutIdx });
  state.decision = observeQuery(wl, QUERY_CHAT_DECISION, { worldline_id: wl, cut_index: cutIdx });
  state.footprints = observeQuery(wl, QUERY_CHAT_FOOTPRINTS, { worldline_id: wl, cut_index: cutIdx });

  const msgIds = (state.room.transcript?.messages || []).map((m) => m.message_id);
  const refusedIds = (state.room.refused_attempts || []).map((r) => r.candidate.candidate_id);
  state.selectableIds = [...refusedIds, ...msgIds];

  const choreo = state.graph?.step_choreography;
  if (applyInspectorRecommendation) {
    applyAutoFollowInspector(choreo);
  }

  const currentCutRefusal = (state.decision.candidate_outcomes || []).find(
    (c) => c.disposition?.outcome !== "accepted"
  );
  if (!state.inspectorPinned && currentCutRefusal) {
    state.selectedFocusId = currentCutRefusal.candidate_id;
  } else if (!state.selectedFocusId && msgIds.length > 0) {
    state.selectedFocusId = msgIds[msgIds.length - 1];
  }

  state.provenance = observeQuery(wl, QUERY_CHAT_PROVENANCE, {
    worldline_id: wl,
    cut_index: cutIdx,
    focus_id: state.selectedFocusId || null,
  });

  state.directorState = observeQuery(wl, QUERY_DIRECTOR_STATE);
  if (state.directorState?.active) {
    state.directorColdReplay = observeQuery(wl, QUERY_DIRECTOR_COLD_REPLAY);
    const snap = state.directorState.current_cut?.snapshot;
    if (!state.shotPlaying) {
      state.displayPlayheadMs = Number(snap?.playhead_ms ?? 0);
    }
    if (snap?.focus && !snap.mask_winner_spoilers && !state.inspectorPinned) {
      state.selectedFocusId = snap.focus.lease_id;
      state.provenance = observeQuery(wl, QUERY_CHAT_PROVENANCE, {
        worldline_id: wl,
        cut_index: cutIdx,
        focus_id: state.selectedFocusId,
      });
    }
  } else {
    stopShotPlayback();
    state.directorColdReplay = null;
    state.displayPlayheadMs = 0;
  }

  const branchIds = (state.history.branches || []).map((b) => b.worldline_id);
  if (!branchIds.includes(state.compareLeft)) {
    state.compareLeft = branchIds[0] || "w0";
  }
  if (!branchIds.includes(state.compareRight) || (branchIds.length > 1 && state.compareRight === state.compareLeft)) {
    state.compareRight = branchIds.find((b) => b !== state.compareLeft) || state.compareLeft;
  }
  state.comparison = observeQuery(wl, QUERY_CHAT_COMPARE, {
    left_worldline_id: state.compareLeft,
    right_worldline_id: state.compareRight,
  });

  renderTopBar();
  renderGateARehearsalBar();
  renderLeftPane();
  syncPresentationLayout({ animateInspectorSlide: true });
  renderExplanationBanner(choreo, state.activeStageProgress);
  renderRightInspector();
  renderCenterGraph({ playChoreography, forceCameraReframe });
  renderPointerWitnessAtDisplayPlayhead(state.displayPlayheadMs);
}

function setStageCursorOwned(owned) {
  const wrap = document.querySelector(".graph-stage-wrap");
  if (wrap) {
    wrap.classList.toggle("synthetic-cursor-owned", Boolean(owned));
  }
}

function stopShotPlayback() {
  if (state.shotRafId) {
    cancelAnimationFrame(state.shotRafId);
    state.shotRafId = 0;
  }
  state.shotPlaying = false;
  setStageCursorOwned(false);
  const playBtn = document.getElementById("btn-gate-a-play");
  if (playBtn) {
    playBtn.textContent = "Play Shot";
  }
}

function findCommittedCutForPlayhead(playheadMs) {
  const cuts = state.directorState?.director_cuts || [];
  if (cuts.length === 0) {
    return null;
  }
  let chosen = cuts[0];
  for (const c of cuts) {
    if (Number(c.snapshot?.playhead_ms ?? 0) <= playheadMs) {
      chosen = c;
    }
  }
  return chosen;
}

// Pure display-playhead interpolation (`flyingrobots/desk#129`, Gate A.1 §5):
// Evaluates committed director state + synthetic stage pointer witness at `playheadMs` WITHOUT
// calling `dispatch_intent`, synthesizing DOM `.click()`, or advancing Echo ticks!
function setDisplayPlayheadPure(playheadMs) {
  const clamped = Math.max(0, Math.min(27000, Number(playheadMs ?? 0)));
  state.displayPlayheadMs = clamped;

  const slider = document.getElementById("gate-a-scrub-slider");
  if (slider && document.activeElement !== slider) {
    slider.value = String(Math.max(18500, clamped));
  }
  const readout = document.getElementById("gate-a-playhead-readout");
  if (readout) {
    readout.textContent = `${Math.round(clamped).toLocaleString("en-US")} ms`;
  }

  if (state.directorState?.active) {
    const chosenCut = findCommittedCutForPlayhead(clamped);
    if (chosenCut && chosenCut.cut_index !== state.directorState.current_cut?.cut_index) {
      state.directorState.cursor_cut_index = chosenCut.cut_index;
      state.directorState.current_cut = chosenCut;
      renderGateARehearsalBar();
      renderExplanationBanner(state.graph?.step_choreography, null);
      renderRightInspector();
      renderCenterGraph({ playChoreography: false, forceCameraReframe: false });
    }
  }
  return renderPointerWitnessAtDisplayPlayhead(clamped);
}

function renderPointerWitnessAtDisplayPlayhead(playheadMs) {
  const overlay = document.getElementById("stage-pointer-overlay");
  const cursorG = document.getElementById("stage-pointer-cursor");
  const rippleEl = document.getElementById("stage-pointer-ripple");
  const wrap = document.querySelector(".graph-stage-wrap");
  if (!overlay || !cursorG || !rippleEl || !wrap) {
    return null;
  }

  const snap = state.directorState?.active ? state.directorState.current_cut?.snapshot : null;
  const focus = snap && !snap.mask_winner_spoilers ? snap.focus : null;
  if (!focus || state.graphMode !== "room_state") {
    overlay.hidden = true;
    state.lastPointerWitness = {
      visible: false,
      phase: "hidden",
      pressed: false,
      rippleActive: false,
      targetNodeId: focus?.target_graph_node_id || null,
    };
    if (!state.shotPlaying) {
      setStageCursorOwned(false);
    }
    return state.lastPointerWitness;
  }

  const stageRect = wrap.getBoundingClientRect();
  const escapedNodeId =
    typeof CSS !== "undefined" && typeof CSS.escape === "function"
      ? CSS.escape(String(focus.target_graph_node_id))
      : String(focus.target_graph_node_id).replace(/["\\]/g, "\\$&");
  const targetNode = document.querySelector(
    `#graph-svg g.graph-node[data-node-id="${escapedNodeId}"] rect.node-rect`
  );
  const targetRect = targetNode ? targetNode.getBoundingClientRect() : null;
  const witness = evaluatePointerWitness(
    playheadMs,
    focus,
    stageRect,
    targetRect,
    prefersReducedMotion()
  );
  state.lastPointerWitness = witness;

  if (!witness.visible) {
    overlay.hidden = true;
    return witness;
  }

  overlay.hidden = false;
  cursorG.setAttribute(
    "transform",
    `translate(${witness.x}, ${witness.y}) scale(${witness.scale})`
  );
  cursorG.setAttribute("data-pointer-phase", witness.phase);
  cursorG.setAttribute("data-pointer-pressed", String(witness.pressed));

  if (witness.rippleActive) {
    rippleEl.setAttribute("cx", String(witness.targetX));
    rippleEl.setAttribute("cy", String(witness.targetY));
    rippleEl.setAttribute("r", String(witness.rippleRadius));
    rippleEl.setAttribute("opacity", String(witness.rippleOpacity));
  } else {
    rippleEl.setAttribute("r", "0");
    rippleEl.setAttribute("opacity", "0");
  }

  return witness;
}

function toggleShotPlayback() {
  if (!state.directorState?.active) {
    return;
  }
  if (state.shotPlaying) {
    stopShotPlayback();
    return;
  }
  const startAt =
    state.displayPlayheadMs >= 26800 || state.displayPlayheadMs < 19000
      ? 23400
      : state.displayPlayheadMs;
  state.shotPlaying = true;
  state.shotAnchorPerfMs = performance.now();
  state.shotAnchorPlayheadMs = startAt;
  setStageCursorOwned(true);
  const playBtn = document.getElementById("btn-gate-a-play");
  if (playBtn) {
    playBtn.textContent = "Pause Shot";
  }

  const tick = (nowPerf) => {
    if (!state.shotPlaying) {
      return;
    }
    const nextMs = state.shotAnchorPlayheadMs + (nowPerf - state.shotAnchorPerfMs);
    if (nextMs >= 27000) {
      setDisplayPlayheadPure(27000);
      stopShotPlayback();
      return;
    }
    setDisplayPlayheadPure(nextMs);
    state.shotRafId = requestAnimationFrame(tick);
  };
  state.shotRafId = requestAnimationFrame(tick);
}

function renderGateARehearsalBar() {
  const bar = document.getElementById("gate-a-rehearsal-bar");
  const btn = document.getElementById("btn-rehearse-award");
  const active = Boolean(state.directorState?.active);
  if (btn) {
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-pressed", String(active));
  }
  if (!bar) return;
  bar.hidden = !active;
  if (!active) return;

  const snap = state.directorState.current_cut?.snapshot || {};
  const phaseEl = document.getElementById("gate-a-phase-badge");
  if (phaseEl) {
    phaseEl.textContent = snap.reveal_phase || "pre_scene_masked";
    phaseEl.className =
      snap.reveal_phase === "winner_focused"
        ? "badge badge-primary mono"
        : snap.reveal_phase === "frozen_awaiting_evidence"
          ? "badge badge-destructive mono"
          : "badge mono";
  }
  const slider = document.getElementById("gate-a-scrub-slider");
  if (slider && snap.playhead_ms !== undefined && document.activeElement !== slider) {
    slider.value = String(Math.max(18500, Math.min(27000, Number(snap.playhead_ms))));
  }
  const readout = document.getElementById("gate-a-playhead-readout");
  if (readout) {
    readout.textContent = `${Number(snap.playhead_ms ?? 0).toLocaleString("en-US")} ms`;
  }
}

function renderExplanationBanner(choreo, stageInfo = null) {
  const card = document.getElementById("deterministic-explanation-card");
  const headEl = document.getElementById("explanation-headline");
  const detEl = document.getElementById("explanation-detail");

  if (state.directorState?.active) {
    const snap = state.directorState.current_cut?.snapshot || {};
    const lie = state.directorState.lying_bridge_attempt || null;
    if (lie && !snap.focus) {
      headEl.textContent = `Lying Bridge Blocked · Parent CausalTickReceiptRef GREEN, derive_floor_award RED (expected @${lie.derived_expected_winner}, claimed @${lie.claimed_payload_winner})`;
      detEl.textContent = `Live guard withheld FocusLeaseV1 (W_director tick ${lie.director_tick_unchanged} unchanged): ${lie.guard_rejection_reason}.`;
      card.style.borderLeftColor = "var(--destructive)";
      return;
    }
    const phase = snap.reveal_phase;
    if (phase === "winner_focused" && snap.focus) {
      headEl.textContent = `Director FocusLeaseV1 committed · @${snap.focus.winner_agent_id} won (${snap.focus.lease_id})`;
      detEl.textContent = `Committed by ${snap.focus.committed_by_rule} at playhead ${snap.focus.committed_at_playhead_ms} ms from observation ${snap.focus.consumed_observation_id}.`;
      card.style.borderLeftColor = "var(--primary)";
      return;
    }
    if (phase === "frozen_awaiting_evidence" && snap.obstruction) {
      headEl.textContent = `Reveal Frozen at ${snap.obstruction.frozen_at_playhead_ms} ms · Awaiting ${snap.obstruction.missing_predicate}`;
      detEl.textContent = `Cue ${snap.obstruction.cue_id} reached due time ${snap.due_time_ms} ms at director cut c${snap.obstruction.frozen_at_director_cut} without ObservedFloorAward. Winner remains masked.`;
      card.style.borderLeftColor = "var(--destructive)";
      return;
    }
    headEl.textContent = `Scene 04 Director (${snap.playhead_ms} ms · ${phase}) — outcome masked until due time & evidence`;
    detEl.textContent = `Delivering early award evidence keeps the winning actor and lease masked across all panes until playhead_ms >= ${snap.due_time_ms} ms.`;
    card.style.borderLeftColor = "var(--primary)";
    return;
  }

  const prog = computeProgressiveExplanation(choreo, state.decision, stageInfo);
  card.classList.toggle("is-refusal", prog.isRefusal);
  headEl.textContent = prog.headline;
  detEl.textContent = prog.detail;
}

function updateChoreographyHud(stageInfo) {
  const hud = document.getElementById("choreography-hud");
  const badge = document.getElementById("hud-event-badge");
  const label = document.getElementById("hud-stage-label");
  const dots = document.getElementById("hud-stage-dots");

  if (!stageInfo) {
    const choreo = state.graph?.step_choreography;
    if (!choreo || state.room?.cut_index === 0) {
      hud.hidden = true;
      return;
    }
    hud.hidden = false;
    badge.textContent = String(choreo.event_class || "step").toUpperCase().replaceAll("_", " ");
    label.textContent = `Settled at ${state.room.cut_id}`;
    dots.innerHTML = "";
    return;
  }

  hud.hidden = false;
  badge.textContent = String(stageInfo.eventClass || "step").toUpperCase().replaceAll("_", " ");
  label.textContent = stageInfo.label;
  let dotsHtml = "";
  for (let i = 1; i <= stageInfo.totalStages; i++) {
    const cls = i < stageInfo.stageIndex ? "is-done" : i === stageInfo.stageIndex ? "is-active" : "";
    dotsHtml += `<span class="stage-dot ${cls}"></span>`;
  }
  dots.innerHTML = dotsHtml;
}

function updateUnchangedRootCallout(stageInfo = null) {
  const callout = document.getElementById("unchanged-root-callout");
  const detail = document.getElementById("unchanged-root-detail");
  const room = state.room;
  const holdHiddenDuringEarlyRefusalStage =
    stageInfo &&
    stageInfo.eventClass === "stale_completion_refusal" &&
    stageInfo.stageIndex < stageInfo.totalStages;
  const unchangedRefusal =
    room && !room.room_mutated && room.cut_index > 0 && !holdHiddenDuringEarlyRefusalStage;
  if (!unchangedRefusal) {
    callout.hidden = true;
    document.getElementById("coord-card-echo")?.classList.remove("is-pulsing");
    document.getElementById("coord-card-root")?.classList.remove("is-pulsing");
    updatePresentationToast();
    return;
  }
  callout.hidden = false;
  detail.textContent = `Cut advanced to ${room.cut_id}; Echo tick remained ${room.echo_tick} and root remained ${shortHex(room.state_root_hex, 14)}.`;
  document.getElementById("coord-card-echo")?.classList.add("is-pulsing");
  document.getElementById("coord-card-root")?.classList.add("is-pulsing");
  updatePresentationToast();
}

let currentQuickDeliverHandler = null;

function describeNextStepAction(room) {
  if (!room) {
    return {
      mode: "idle",
      enabled: false,
      btnHtml: "Step → <kbd>l</kbd>",
      btnTitle: "Kernel loading",
      statusText: "",
      quickDeliver: null,
      runStep: null,
    };
  }

  if (room.cut_index < room.tip_cut_index) {
    return {
      mode: "history",
      enabled: true,
      btnHtml: "Step → <kbd>l</kbd>",
      btnTitle: `Advance recorded history to ${room.worldline_id}@c${room.cut_index + 1}`,
      statusText: "",
      quickDeliver: null,
      runStep: (playChoreo = true) =>
        seekCut(room.worldline_id, room.cut_index + 1, playChoreo, false),
    };
  }

  const fl = room.floor || {};
  const nowMs = BigInt(room.logical_time_ms || "0");
  const dlMs = fl.deadline_ms ? BigInt(fl.deadline_ms) : nowMs;
  const targetMs = dlMs > nowMs ? dlMs : nowMs;
  const targetLabel = formatMs(targetMs.toString());

  if (fl.phase === "debouncing") {
    return {
      mode: "scheduled",
      enabled: true,
      btnHtml: `Step: Debounce → <kbd>l</kbd>`,
      btnTitle: `Advance clock to ${targetLabel} and evaluate floor debounce`,
      statusText: `Scheduled: debounce due @ ${targetLabel}`,
      quickDeliver: null,
      runStep: () =>
        stepLiveBatch({
          logicalTimeMs: targetMs.toString(),
          leaseJitterMs: "900",
          submissions: [],
        }),
    };
  }

  if (fl.phase === "typing") {
    const who = fl.typing_agent_id || fl.active_lease?.holder_agent_id || "agent";
    return {
      mode: "scheduled",
      enabled: true,
      btnHtml: `Step: Start Gen → <kbd>l</kbd>`,
      btnTitle: `Advance clock to ${targetLabel} and begin @${who} generation`,
      statusText: `Scheduled: @${who} typing due @ ${targetLabel}`,
      quickDeliver: null,
      runStep: () =>
        stepLiveBatch({
          logicalTimeMs: targetMs.toString(),
          leaseJitterMs: null,
          submissions: [],
        }),
    };
  }

  if (fl.phase === "bidding" && fl.active_round) {
    const pendingSlots = (fl.active_round.slots || []).filter(
      (s) => s.state?.status === "pending"
    );
    if (pendingSlots.length === 0) {
      return {
        mode: "scheduled",
        enabled: true,
        btnHtml: `Step: Resolve Bids → <kbd>l</kbd>`,
        btnTitle: `All bids recorded; arbitrate floor round ${fl.active_round.round_id}`,
        statusText: `Scheduled: all bids settled · ready to arbitrate`,
        quickDeliver: null,
        runStep: () =>
          stepLiveBatch({
            logicalTimeMs: nowMs.toString(),
            leaseJitterMs: "900",
            submissions: [],
          }),
      };
    }
    const names = pendingSlots.map((s) => `@${s.agent_id}`).join(", ");
    return {
      mode: "awaiting_external",
      enabled: true,
      btnHtml: `Step: Timeout (${targetLabel}) → <kbd>l</kbd>`,
      btnTitle: `Advance clock to ${targetLabel} to expire unanswered bid slot(s)`,
      statusText: `Awaiting ${pendingSlots.length} external bid(s): ${names}`,
      quickDeliver: {
        label: `Deliver ${pendingSlots.length} Bid(s)`,
        title: `Deliver synthetic [🤖 Fixture] bids for ${names}`,
        run: () => deliverSyntheticBids(room, pendingSlots),
      },
      runStep: () =>
        stepLiveBatch({
          logicalTimeMs: targetMs.toString(),
          leaseJitterMs: "900",
          submissions: [],
        }),
    };
  }

  if (fl.phase === "generating" && fl.active_invocation) {
    const inv = fl.active_invocation;
    return {
      mode: "awaiting_external",
      enabled: true,
      btnHtml: `Step: Timeout (${targetLabel}) → <kbd>l</kbd>`,
      btnTitle: `Advance clock to ${targetLabel} to expire @${inv.holder_agent_id}'s generation lease`,
      statusText: `Awaiting @${inv.holder_agent_id} reply (expires ${targetLabel})`,
      quickDeliver: {
        label: `Deliver @${inv.holder_agent_id} Reply`,
        title: `Deliver synthetic [🤖 Fixture] reply for ${inv.invocation_id}`,
        run: () => deliverSyntheticReply(room, inv),
      },
      runStep: () =>
        stepLiveBatch({
          logicalTimeMs: targetMs.toString(),
          leaseJitterMs: null,
          submissions: [],
        }),
    };
  }

  const idleReason =
    Number(fl.consecutive_bots ?? 0) >= 3
      ? "Idle · 3/3 bot cap reached — awaiting human message"
      : "Idle · awaiting human message";
  return {
    mode: "idle",
    enabled: false,
    btnHtml: "Step (Idle)",
    btnTitle: idleReason,
    statusText: idleReason,
    quickDeliver: null,
    runStep: null,
  };
}

function renderTopBar() {
  const room = state.room;
  const branches = state.history.branches || [];

  const scenSel = document.getElementById("scenario-select");
  if (scenSel && scenSel.value !== state.loadedScenario) {
    scenSel.value = state.loadedScenario;
  }

  const pbSel = document.getElementById("playback-mode-select");
  if (pbSel && pbSel.value !== state.playbackMode) {
    pbSel.value = state.playbackMode;
  }

  const wlSelect = document.getElementById("worldline-select");
  wlSelect.innerHTML = branches
    .map(
      (b) =>
        `<option value="${esc(b.worldline_id)}" ${b.worldline_id === room.worldline_id ? "selected" : ""}>${esc(b.worldline_id)} · ${esc(b.label)} (${b.cuts.length - 1} steps)</option>`
    )
    .join("");

  document.getElementById("coord-cut").textContent = `${room.cut_id} (${room.cut_index} / ${room.tip_cut_index})`;

  const unchangedStep = !room.room_mutated && room.cut_index > 0;
  document.getElementById("coord-echo-tick").textContent = unchangedStep
    ? `tick ${room.echo_tick} (unchanged)`
    : `tick ${room.echo_tick}`;

  document.getElementById("coord-time").textContent = formatMs(room.logical_time_ms);
  document.getElementById("coord-floor").textContent =
    `epoch ${room.floor.epoch} · ${room.floor.phase} · bots ${room.floor.consecutive_bots}/3`;

  const rootEl = document.getElementById("coord-root");
  rootEl.textContent = unchangedStep
    ? `${shortHex(room.state_root_hex, 14)} (same root)`
    : shortHex(room.state_root_hex, 16);
  rootEl.title = `post_root=${room.state_root_hex}\npre_root=${room.pre_root_hex}`;

  document.getElementById("btn-prev").disabled = room.cut_index <= 0;
  const rewind = document.getElementById("btn-rewind");
  rewind.disabled = state.directorState?.active || !precedingAward(state.history);
  document.getElementById("preview-audio").disabled = rewind.disabled || muted();

  const nextAction = describeNextStepAction(room);
  const nextBtn = document.getElementById("btn-next");
  nextBtn.disabled = !nextAction.enabled;
  nextBtn.innerHTML = nextAction.btnHtml;
  nextBtn.title = nextAction.btnTitle;
  nextBtn.setAttribute("data-step-mode", nextAction.mode);

  const quickBtn = document.getElementById("btn-quick-deliver");
  if (quickBtn) {
    if (nextAction.quickDeliver) {
      quickBtn.hidden = false;
      quickBtn.disabled = false;
      quickBtn.textContent = nextAction.quickDeliver.label;
      quickBtn.title = nextAction.quickDeliver.title;
      currentQuickDeliverHandler = nextAction.quickDeliver.run;
    } else {
      quickBtn.hidden = true;
      quickBtn.disabled = true;
      currentQuickDeliverHandler = null;
    }
  }

  const statusPill = document.getElementById("pending-step-status");
  if (statusPill) {
    if (nextAction.statusText) {
      statusPill.hidden = false;
      statusPill.textContent = nextAction.statusText;
      statusPill.title = nextAction.statusText;
    } else {
      statusPill.hidden = true;
      statusPill.textContent = "";
    }
  }

  updateUnchangedRootCallout();

  const activeBranch = branches.find((b) => b.worldline_id === room.worldline_id);
  const rail = document.getElementById("milestone-rail");
  rail.innerHTML = (activeBranch?.cuts || [])
    .map((c) => {
      const isCurrent = c.cut_index === room.cut_index;
      const isRefusal = !c.room_mutated && c.cut_index > 0;
      const cls = [
        "milestone-chip",
        isCurrent ? "is-current" : "",
        isRefusal ? "is-refusal" : "",
      ]
        .filter(Boolean)
        .join(" ");
      const tag = isRefusal ? `${c.cut_id} · REFUSED` : `${c.cut_id} · ${c.milestone_tag}`;
      return `<button type="button" class="${cls}" data-cut-chip="${c.cut_index}" title="${esc(c.summary)}">${esc(tag)}</button>`;
    })
    .join("");

  rail.querySelectorAll("[data-cut-chip]").forEach((chip) => {
    chip.addEventListener("click", () => {
      stopAutoplay();
      seekCut(room.worldline_id, Number(chip.getAttribute("data-cut-chip")), false);
    });
  });
  rail.querySelector(".milestone-chip.is-current")?.scrollIntoView({
    block: "nearest",
    inline: "center",
  });
}

function renderLeftPane() {
  const room = state.room;
  document.getElementById("room-policy-badge").textContent = room.policy_version;

  const reqWrap = document.getElementById("request-queue");
  const reqs = room.floor.requests || [];
  if (reqs.length === 0) {
    reqWrap.innerHTML = "";
  } else {
    const pills = reqs
      .map((r) => {
        const badgeCls =
          r.state === "suspended"
            ? "badge badge-destructive"
            : r.state === "assigned"
              ? "badge badge-primary"
              : "badge badge-accent";
        const stateText =
          r.state === "suspended" ? "SUSPENDED AT 3-BOT CAP" : r.state.toUpperCase();
        return `<button type="button" class="${badgeCls}" data-focus-req="${esc(r.request_id)}">@${esc(r.target_agent_id)} · ${esc(stateText)} (${esc(r.origin_message_id)})</button>`;
      })
      .join(" ");
    reqWrap.innerHTML = `<div class="section-heading"><span>Queued @Mention Requests</span></div><div class="live-actions">${pills}</div>`;
    reqWrap.querySelectorAll("[data-focus-req]").forEach((btn) => {
      btn.addEventListener("click", () => selectEntityManually(btn.getAttribute("data-focus-req")));
    });
  }

  const txEl = document.getElementById("transcript-list");
  const msgs = room.transcript?.messages || [];
  if (msgs.length === 0) {
    txEl.innerHTML = `<div class="inspector-box">No published messages yet at <code>${esc(room.cut_id)}</code>. Send a message below or step forward.</div>`;
  } else {
    txEl.innerHTML = msgs
      .map((m) => {
        const isSelected = state.selectedFocusId === m.message_id;
        const provBadge = m.is_agent
          ? `<span class="badge"><span role="img" aria-label="AI fixture">🤖</span> [AI · Fixture]</span>`
          : `<span class="badge">[Human]</span>`;
        return `
          <button
            type="button"
            class="msg-card ${isSelected ? "is-selected" : ""}"
            data-testid="msg-${esc(m.message_id)}"
            data-focus-msg="${esc(m.message_id)}"
          >
            <div class="msg-meta">
              <span><span class="msg-author">${esc(m.author_id)}</span> · <span class="mono">${esc(m.message_id)}</span> · ${esc(formatMs(m.posted_at_ms))}</span>
              ${provBadge}
            </div>
            <div class="msg-text">${esc(m.text)}</div>
          </button>
        `;
      })
      .join("");
    txEl.querySelectorAll("[data-focus-msg]").forEach((btn) => {
      btn.addEventListener("click", () => selectEntityManually(btn.getAttribute("data-focus-msg")));
    });
  }

  const typingBanner = document.getElementById("typing-indicator");
  if (room.floor.typing_agent_id && room.floor.active_lease) {
    typingBanner.hidden = false;
    if (room.floor.phase === "typing") {
      typingBanner.innerHTML = `<span role="img" aria-label="AI fixture">🤖</span> <strong>${esc(room.floor.typing_agent_id)}</strong> is typing… <span class="mono">(lease ${esc(room.floor.active_lease.lease_id)}, due ${esc(formatMs(room.floor.active_lease.typing_deadline_ms))})</span>`;
    } else {
      const invId = room.floor.active_invocation?.invocation_id || "pending";
      typingBanner.innerHTML = `<span role="img" aria-label="AI fixture">🤖</span> <strong>${esc(room.floor.typing_agent_id)}</strong> holds floor &amp; is generating… <span class="mono">(${esc(invId)})</span>`;
    }
  } else {
    typingBanner.hidden = true;
    typingBanner.textContent = "";
  }

  const refusedList = room.refused_attempts || [];
  document.getElementById("refused-count-badge").textContent = String(refusedList.length);
  const railEl = document.getElementById("activity-rail");
  if (refusedList.length === 0) {
    railEl.innerHTML = `<div class="brand-subtitle">No refused or displaced attempts up through <code>${esc(room.cut_id)}</code>.</div>`;
  } else {
    railEl.innerHTML = refusedList
      .map((item) => {
        const c = item.candidate;
        const isSelected = state.selectedFocusId === c.candidate_id;
        const isReply = c.kind === "generation_completion";
        const disp = c.disposition || {};
        const tag =
          disp.outcome === "refused_pre_tick" ? `REFUSED · ${disp.code}` : "DISPLACED BY CONFLICT";
        const callout = isReply ? "Click the reply that never appeared" : "Inspect refused submission";
        return `
          <button
            type="button"
            class="refused-card ${isSelected ? "is-selected" : ""}"
            data-testid="refused-${esc(c.candidate_id)}"
            data-focus-refused="${esc(c.candidate_id)}"
          >
            <div class="msg-meta">
              <span><strong>${esc(callout)}</strong> · <span class="mono">${esc(item.cut_id)}</span></span>
              <span class="badge badge-destructive">${esc(tag)}</span>
            </div>
            <div class="msg-text">
              <span role="img" aria-label="AI fixture">🤖</span> <strong>${esc(c.actor_id || c.kind)}:</strong>
              ${esc(c.attempted_text || c.label)}
            </div>
          </button>
        `;
      })
      .join("");
    railEl.querySelectorAll("[data-focus-refused]").forEach((btn) => {
      btn.addEventListener("click", () => selectEntityManually(btn.getAttribute("data-focus-refused")));
    });
  }

  const atHistoricalCut = room.cut_index < room.tip_cut_index;
  document.getElementById("composer-hint").textContent = atHistoricalCut
    ? `Viewing historical cut ${room.cut_id}: sending a message here forks a new child worldline automatically while keeping ${room.worldline_id} intact.`
    : `At live tip ${room.cut_id}: post as James or trigger the next scheduled timer / synthetic fixture below.`;

  renderLiveActionButtons(room, atHistoricalCut);
}

function renderLiveActionButtons(room, atHistoricalCut) {
  const actionsEl = document.getElementById("live-actions");
  if (atHistoricalCut) {
    actionsEl.innerHTML = `
      <button type="button" class="btn" data-testid="btn-inline-fork" id="btn-inline-fork">
        Fork child worldline from ${esc(room.cut_id)}
      </button>
    `;
    actionsEl.querySelector("#btn-inline-fork")?.addEventListener("click", () => forkCurrentCut());
    return;
  }

  const buttons = [];
  const fl = room.floor;
  const nowMs = BigInt(room.logical_time_ms);

  if (fl.active_round) {
    const pendingSlots = (fl.active_round.slots || []).filter((s) => s.state?.status === "pending");
    if (pendingSlots.length > 0) {
      buttons.push({
        id: "btn-deliver-bids",
        label: `Deliver ${pendingSlots.length} synthetic bid(s) [🤖 Fixture]`,
        handler: () => deliverSyntheticBids(room, pendingSlots),
      });
    } else {
      buttons.push({
        id: "btn-resolve-round",
        label: `Resolve completed round (${fl.active_round.round_id})`,
        handler: () =>
          stepLiveBatch({
            logicalTimeMs: nowMs.toString(),
            leaseJitterMs: "900",
            submissions: [],
          }),
      });
    }
  }

  if (fl.active_invocation) {
    buttons.push({
      id: "btn-deliver-reply",
      label: `Deliver ${fl.active_invocation.holder_agent_id} reply [🤖 Fixture]`,
      handler: () => deliverSyntheticReply(room, fl.active_invocation),
    });
  }

  if (fl.deadline_ms) {
    const dl = BigInt(fl.deadline_ms);
    const targetMs = dl > nowMs ? dl : nowMs;
    const isDebounce = fl.phase === "debouncing";
    buttons.push({
      id: "btn-advance-deadline",
      label: `Advance clock to ${fl.phase} deadline (${Number(targetMs).toLocaleString("en-US")} ms)`,
      handler: () =>
        stepLiveBatch({
          logicalTimeMs: targetMs.toString(),
          leaseJitterMs: isDebounce ? "900" : null,
          submissions: [],
        }),
    });
  }

  actionsEl.innerHTML = buttons
    .map(
      (b) =>
        `<button type="button" class="btn" id="${esc(b.id)}" data-testid="${esc(b.id)}">${esc(b.label)}</button>`
    )
    .join("");

  for (const b of buttons) {
    actionsEl.querySelector(`#${b.id}`)?.addEventListener("click", b.handler);
  }
}

function syncCameraModeControls() {
  const mode = state.cameraMode;
  document.getElementById("cam-mode-follow").classList.toggle("is-active", mode === "follow");
  document.getElementById("cam-mode-fit").classList.toggle("is-active", mode === "fit");
  document.getElementById("cam-mode-free").classList.toggle("is-active", mode === "free");
  document.getElementById("btn-resume-follow").hidden = mode === "follow";
}

function renderCenterGraph({ playChoreography = false, forceCameraReframe = false } = {}) {
  document.getElementById("graph-tab-room").classList.toggle("is-active", state.graphMode === "room_state");
  document.getElementById("graph-tab-room").setAttribute("aria-selected", String(state.graphMode === "room_state"));
  document.getElementById("graph-tab-evidence").classList.toggle("is-active", state.graphMode === "causal_evidence");
  document.getElementById("graph-tab-evidence").setAttribute("aria-selected", String(state.graphMode === "causal_evidence"));
  document.getElementById("graph-tab-history").classList.toggle("is-active", state.graphMode === "worldline_history");
  document.getElementById("graph-tab-history").setAttribute("aria-selected", String(state.graphMode === "worldline_history"));

  syncCameraModeControls();

  state.graphView.mode = state.graphMode;
  state.graphView.selectedFocusId = state.selectedFocusId;

  const toggleBtn = document.getElementById("btn-toggle-older-msgs");
  if (toggleBtn) {
    toggleBtn.textContent = state.graphView.getWindowToggleLabel();
  }

  const badge = document.getElementById("graph-structure-badge");
  if (state.graphMode === "room_state") {
    badge.textContent =
      "WARP State Graph · Cyclic next/prev navigational links legal · External submissions overlaid";
  } else if (state.graphMode === "causal_evidence") {
    const c = state.graph?.causal_evidence?.contract;
    if (c) {
      const covTag = c.complete_coverage_verified
        ? "100% Ledger Coverage"
        : "INCOMPLETE COVERAGE";
      const counts =
        c.ledger_counts && c.dag_counts
          ? ` (Obs ${c.dag_counts.observations}/${c.ledger_counts.observations} · Awards ${c.dag_counts.awards}/${c.ledger_counts.awards} · Inv ${c.dag_counts.invocations}/${c.ledger_counts.invocations})`
          : "";
      badge.textContent = `Causal Evidence DAG · ${c.acyclic_verified ? "Strictly Acyclic" : "CYCLE ERROR"} · ${covTag}${counts}`;
    } else {
      badge.textContent =
        "Causal Evidence DAG · Strictly Acyclic · Complete ledger coverage across all outcomes";
    }
  } else {
    const hc = state.graph?.worldline_history?.contract;
    const branchCount = hc?.branch_count ?? (state.history?.branches?.length || 1);
    const cutCount = hc?.cut_count ?? (state.graph?.worldline_history?.nodes?.length || 0);
    badge.textContent = `Worldline History Swimlanes · ${branchCount} branch(es) · ${cutCount} cuts · Strictly Acyclic`;
  }

  const choreo = state.graph?.step_choreography;
  const durationMs = playChoreography ? computeAnimationDurationMs(choreo, true) : 0;

  if (state.directorState?.active) {
    state.activeStageProgress = null;
    state.graphView.renderDirectorControlled(
      state.graph,
      state.directorState.current_cut?.snapshot,
      { forceCameraReframe, selectedFocusId: state.selectedFocusId }
    );
    updateChoreographyHud(null);
    updateUnchangedRootCallout(null);
    renderExplanationBanner(choreo, null);
  } else if (playChoreography && durationMs > 0 && state.graphMode === "room_state") {
    state.graphView.playStepChoreography(
      state.graph,
      state.footprints,
      state.decision,
      durationMs,
      {
        onStage: (stageInfo) => {
          state.activeStageProgress = stageInfo;
          updateChoreographyHud(stageInfo);
          updateUnchangedRootCallout(stageInfo);
          renderExplanationBanner(state.graph?.step_choreography, stageInfo);
          renderRightInspector();
        },
        onSettled: () => {
          state.activeStageProgress = null;
          updateChoreographyHud(null);
          updateUnchangedRootCallout(null);
          renderExplanationBanner(state.graph?.step_choreography, null);
          renderRightInspector();
        },
      }
    );
  } else {
    state.activeStageProgress = null;
    state.graphView.renderCanonical(state.graph, state.selectedFocusId, {
      animateLayout: durationMs > 0,
      updateCamera: true,
      forceCameraReframe,
    });
    updateChoreographyHud(null);
    updateUnchangedRootCallout(null);
    renderExplanationBanner(state.graph?.step_choreography, null);
  }

  if (toggleBtn) {
    toggleBtn.textContent = state.graphView.getWindowToggleLabel();
  }
}

function renderRightInspector() {
  document.getElementById("insp-tab-provenance").classList.toggle("is-active", state.inspectorTab === "provenance");
  document.getElementById("insp-tab-provenance").setAttribute("aria-selected", String(state.inspectorTab === "provenance"));
  document.getElementById("insp-tab-footprints").classList.toggle("is-active", state.inspectorTab === "footprints");
  document.getElementById("insp-tab-footprints").setAttribute("aria-selected", String(state.inspectorTab === "footprints"));
  document.getElementById("insp-tab-compare").classList.toggle("is-active", state.inspectorTab === "compare");
  document.getElementById("insp-tab-compare").setAttribute("aria-selected", String(state.inspectorTab === "compare"));
  const dirTabEl = document.getElementById("insp-tab-director");
  if (dirTabEl) {
    dirTabEl.classList.toggle("is-active", state.inspectorTab === "director");
    dirTabEl.setAttribute("aria-selected", String(state.inspectorTab === "director"));
  }

  const stageContext = {
    stageProgress: state.directorState?.active && state.directorState.current_cut?.snapshot?.mask_winner_spoilers
      ? {
          eventClass: "bid_resolution",
          stageIndex:
            state.directorState.current_cut.snapshot.reveal_phase === "pre_scene_masked"
              ? 1
              : state.directorState.current_cut.snapshot.reveal_phase === "raw_bids_only"
                ? 2
                : state.directorState.current_cut.snapshot.reveal_phase === "penalty_applied_masked"
                  ? 3
                  : 4,
          totalStages: 7,
        }
      : state.activeStageProgress,
    committedExpanded: state.committedEvidenceExpanded,
    directorState: state.directorState,
  };
  const onToggleCommittedEvidence = (isOpen) => {
    state.committedEvidenceExpanded = Boolean(isOpen);
  };

  const container = document.getElementById("inspector-content");
  if (state.inspectorTab === "provenance") {
    renderProvenanceTab(
      container,
      state.provenance,
      state.room,
      {
        onOpenCompare: (left, right) => {
          setInspectorPinned(true);
          state.compareLeft = left;
          state.compareRight = right;
          state.inspectorTab = "compare";
          refreshAllFromWasm({ playChoreography: false });
        },
        onToggleCommittedEvidence,
      },
      stageContext
    );
    renderAlternateRequests(container);
  } else if (state.inspectorTab === "footprints") {
    renderFootprintsTab(
      container,
      state.decision,
      state.footprints,
      state.selectedMatrixPair,
      {
        onSelectMatrixCell: (pairKey) => {
          setInspectorPinned(true);
          state.selectedMatrixPair = pairKey;
          renderRightInspector();
        },
        onToggleCommittedEvidence,
      },
      stageContext
    );
  } else if (state.inspectorTab === "director") {
    renderDirectorTab(container, state.directorState, state.directorColdReplay);
  } else {
    renderCompareTab(
      container,
      state.comparison,
      state.history?.branches || [],
      state.compareLeft,
      state.compareRight,
      {
        onChangeComparePair: (left, right) => {
          setInspectorPinned(true);
          state.compareLeft = left;
          state.compareRight = right;
          refreshAllFromWasm({ playChoreography: false });
        },
        onSeekCut: (wl, cutIdx) => {
          stopAutoplay();
          seekCut(wl, cutIdx, false);
        },
      }
    );
  }
}

// --- Navigation, Autoplay & User Actions ---
function renderAlternateRequests(container) {
  const { room, provenance } = state;
  if (state.directorState?.active || state.activeStageProgress ||
      state.decision?.milestone_tag !== "round_resolved_winner" ||
      provenance?.focus_kind !== "floor_lease" ||
      provenance.lease.lease_id !== room.floor.active_lease?.lease_id ||
      room.cut_index < 1) return;
  const box = container.querySelector('[data-testid="award-lease-box"]');
  if (!box) return;
  for (const slot of provenance.award?.basis?.slot_outcomes ?? []) {
    if (slot.won || slot.status !== "score") continue;
    const action = document.createElement("button");
    action.className = "btn";
    action.type = "button";
    action.textContent = `Fork & ask @${slot.agent_id} (fixture)`;
    action.title = "Fork before the award and send a new direct request in the child";
    action.addEventListener("click", () => {
      if (state.room !== room || state.directorState?.active) return;
      stopAutoplay();
      seekCut(room.worldline_id, room.cut_index - 1);
      const child = forkCurrentCut(`Ask @${slot.agent_id} before ${room.cut_id}`);
      if (child && child !== room.worldline_id) {
        submitHumanMessage(`@${slot.agent_id} What would you have said?`);
      }
    });
    box.appendChild(action);
  }
}

// Opt-in sound design bench only. The debugger and ordinary seeks stay silent.
const previewAudio = new URLSearchParams(location.search).get("preview") === "rewind";
const deck = previewAudio ? createDeck(message => {
  document.getElementById("rewind-status").textContent = muted()
    ? "Preview muted"
    : message || "R reverses a local clip or plays a tape cue";
}) : null;
let stopTape = () => {};

function muted() {
  return document.getElementById("rewind-mute").getAttribute("aria-pressed") === "true";
}

function clearPreview() {
  stopTape();
  deck?.cancel();
}

function rewindBids() {
  const target = precedingAward(state.history);
  if (!target || state.directorState?.active) return;
  stopAutoplay();
  stopTape();
  const { worldline_id, cut_id } = state.room;
  const coord = { worldline_id, cut_index: target.cut_index };
  // Frontier queries must name the committed cursor. Seek before reading
  // the lease and verify the recorded award before releasing preview effects.
  state.graphView?.settleImmediately();
  dispatchAppOp(APP_OP_SEEK_CUT, coord, { rewind: true });
  const awardRoom = observeQuery(worldline_id, QUERY_CHAT_ROOM, coord);
  const lease = awardRoom.floor.active_lease;
  if (!lease || awardRoom.cut_id !== target.cut_id || awardRoom.state_root_hex !== target.post_root_hex) {
    clearPreview();
    refreshAllFromWasm({ forceCameraReframe: true });
    return;
  }
  state.selectedFocusId = lease.lease_id;
  state.inspectorTab = "provenance";
  setInspectorPinned(true);
  if (state.presentationMode) state.presInspectorManualOverride = true;
  refreshAllFromWasm({ forceCameraReframe: true });
  document.getElementById("inspector-content").scrollTop = 0;
  if (state.room.cut_id !== target.cut_id || state.room.state_root_hex !== target.post_root_hex) {
    clearPreview();
    return;
  }
  if (!document.hidden && !muted()) void deck?.rewind();
  if (!prefersReducedMotion() && state.playbackMode !== "instant") {
    stopTape = playTapeView(cut_id, target.cut_id, 1180);
  }
}

function seekCut(worldlineId, cutIndex, playChoreography = false, forceCameraReframe = false) {
  state.graphView?.settleImmediately();
  dispatchAppOp(APP_OP_SEEK_CUT, {
    worldline_id: worldlineId,
    cut_index: cutIndex,
  });
  refreshAllFromWasm({
    playChoreography,
    forceCameraReframe,
    applyInspectorRecommendation: true,
  });
}

function stepPrev() {
  if (!state.room || state.room.cut_index <= 0) {
    return;
  }
  seekCut(state.room.worldline_id, state.room.cut_index - 1, false);
}

function stepNext(playChoreography = true) {
  if (!state.room || state.room.cut_index >= state.room.tip_cut_index) {
    return;
  }
  seekCut(state.room.worldline_id, state.room.cut_index + 1, playChoreography);
}

function triggerSmartStep(playChoreography = true) {
  const action = describeNextStepAction(state.room);
  if (!action.enabled || !action.runStep) {
    return false;
  }
  action.runStep(playChoreography);
  return true;
}

function scheduleNextAutoplayTick() {
  if (!state.autoplayActive) {
    return;
  }
  if (!state.room || state.room.cut_index >= state.room.tip_cut_index) {
    stopAutoplay();
    return;
  }
  const choreo = state.graph?.step_choreography;
  let waitMs = computeAnimationDurationMs(choreo, true);
  if (state.playbackMode === "instant") {
    waitMs = 12;
  } else if (waitMs < 120) {
    waitMs = 380;
  } else {
    waitMs += 120; // brief breath after stage settlement
  }

  state.autoplayTimeout = window.setTimeout(() => {
    if (!state.autoplayActive) {
      return;
    }
    if (!state.room || state.room.cut_index >= state.room.tip_cut_index) {
      stopAutoplay();
      return;
    }
    stepNext(state.playbackMode !== "instant");
    if (
      state.room.cut_index >= state.room.tip_cut_index ||
      (state.room.floor.phase === "idle" &&
        state.room.cut_index > 0 &&
        state.decision?.milestone_tag !== "genesis")
    ) {
      stopAutoplay();
      return;
    }
    scheduleNextAutoplayTick();
  }, waitMs);
}

function startAutoplay() {
  clearPreview();
  if (!state.room) {
    return;
  }
  // If already at the tip, rewind to genesis of active branch so pressing Autoplay immediately plays the story!
  if (state.room.cut_index >= state.room.tip_cut_index && state.room.tip_cut_index > 0) {
    seekCut(state.room.worldline_id, 0, false);
  }
  if (state.playbackMode === "manual") {
    state.playbackMode = "cinematic";
    const pbSel = document.getElementById("playback-mode-select");
    if (pbSel) {
      pbSel.value = "cinematic";
    }
  }
  state.autoplayActive = true;
  const btn = document.getElementById("btn-autoplay");
  btn.classList.add("btn-active");
  btn.innerHTML = `Pause <kbd>Space p</kbd>`;

  // Advance first step immediately so the user sees instant responsiveness
  if (state.room.cut_index < state.room.tip_cut_index) {
    stepNext(state.playbackMode !== "instant");
  }
  scheduleNextAutoplayTick();
}

function stopAutoplay() {
  state.autoplayActive = false;
  if (state.autoplayTimeout) {
    window.clearTimeout(state.autoplayTimeout);
    state.autoplayTimeout = null;
  }
  const btn = document.getElementById("btn-autoplay");
  if (btn) {
    btn.classList.remove("btn-active");
    btn.innerHTML = `Autoplay <kbd>Space p</kbd>`;
  }
}

function toggleAutoplay() {
  if (state.autoplayActive) {
    stopAutoplay();
  } else {
    startAutoplay();
  }
}

function selectEntityManually(focusId) {
  setInspectorPinned(true);
  if (state.presentationMode && state.presInspectorManualOverride === false) {
    state.presInspectorManualOverride = null;
  }
  state.selectedFocusId = focusId;
  state.inspectorTab = "provenance";
  refreshAllFromWasm({ playChoreography: false });
}

function cycleSelection(delta) {
  if (state.selectableIds.length === 0) {
    return;
  }
  const curIdx = state.selectableIds.indexOf(state.selectedFocusId);
  const nextIdx =
    curIdx < 0
      ? 0
      : (curIdx + delta + state.selectableIds.length) % state.selectableIds.length;
  selectEntityManually(state.selectableIds[nextIdx]);
}

function forkCurrentCut(customLabel = null) {
  if (!state.room) {
    return null;
  }
  stopAutoplay();
  state.graphView?.settleImmediately();

  const parentWl = state.room.worldline_id;
  const parentCut = state.room.cut_index;
  dispatchAppOp(APP_OP_FORK_FROM_CUT, {
    parent_worldline_id: parentWl,
    parent_cut_index: parentCut,
    child_worldline_id: null,
    label: customLabel,
  });
  state.compareLeft = parentWl;
  const tmpHist = observeQuery("w0", QUERY_CHAT_HISTORY);
  state.compareRight = tmpHist.cursor_worldline_id;
  refreshAllFromWasm({
    playChoreography: true,
    forceCameraReframe: true,
    applyInspectorRecommendation: true,
  });
  return state.room.worldline_id;
}

function stepLiveBatch({ logicalTimeMs, leaseJitterMs = null, submissions = [] }) {
  stopAutoplay();
  state.graphView?.settleImmediately();
  const seq = state.liveSeq++;
  const wl = state.room.worldline_id;
  dispatchAppOp(APP_OP_STEP_BATCH, {
    batch: {
      batch_id: `ui-batch-${wl}-${seq}`,
      worldline_id: wl,
      logical_time_ms: String(logicalTimeMs),
      lease_jitter_ms: leaseJitterMs !== null ? String(leaseJitterMs) : null,
      submissions,
    },
  });
  refreshAllFromWasm({
    playChoreography: true,
    applyInspectorRecommendation: true,
  });
}

function submitHumanMessage(rawText) {
  const text = String(rawText ?? "").trim();
  if (!text || !state.room) {
    return;
  }
  stopAutoplay();
  state.graphView?.settleImmediately();

  if (state.room.cut_index < state.room.tip_cut_index) {
    forkCurrentCut(`Live fork from ${state.room.cut_id}`);
  }

  const nextTime = (BigInt(state.room.logical_time_ms) + 150n).toString();
  const seq = state.liveSeq++;
  stepLiveBatch({
    logicalTimeMs: nextTime,
    leaseJitterMs: null,
    submissions: [
      {
        submission_id: `ui-human-${seq}`,
        ingress_ordinal: "1",
        payload: {
          type: "human_post",
          author_id: "james",
          text,
        },
      },
    ],
  });
}

function deliverSyntheticBids(room, pendingSlots) {
  const round = room.floor.active_round;
  const nextTime = (BigInt(room.logical_time_ms) + 200n).toString();
  const defaultScores = { agy: 91, codex: 88, local: 84 };
  const submissions = pendingSlots.map((slot, idx) => {
    const seq = state.liveSeq++;
    const score = defaultScores[slot.agent_id] ?? 86;
    return {
      submission_id: `ui-bid-${slot.agent_id}-${seq}`,
      ingress_ordinal: String(idx + 1),
      payload: {
        type: "bid_result",
        worldline_id: room.worldline_id,
        round_id: round.round_id,
        slot_id: slot.slot_id,
        actor_id: slot.agent_id,
        expected_epoch: String(round.epoch),
        bid_observation_id: slot.bid_observation_id,
        bid: { kind: "score", score_tenths: score },
        fixture_label: `synthetic:${room.worldline_id}:${slot.agent_id}:bid`,
      },
    };
  });
  stepLiveBatch({
    logicalTimeMs: nextTime,
    leaseJitterMs: null,
    submissions,
  });
}

function deliverSyntheticReply(room, inv) {
  const nextTime = (BigInt(room.logical_time_ms) + 350n).toString();
  const seq = state.liveSeq++;
  const tailMsg = room.transcript?.messages?.[room.transcript.messages.length - 1];
  const promptEcho = tailMsg ? `re "${tailMsg.text.slice(0, 44)}"` : "on empty room";
  const replyText = `[Synthetic ${inv.holder_agent_id} fixture on ${room.worldline_id}] Checked logs ${promptEcho} under ${inv.invocation_id}.`;

  stepLiveBatch({
    logicalTimeMs: nextTime,
    leaseJitterMs: null,
    submissions: [
      {
        submission_id: `ui-reply-${inv.holder_agent_id}-${seq}`,
        ingress_ordinal: "1",
        payload: {
          type: "generation_completion",
          worldline_id: room.worldline_id,
          invocation_id: inv.invocation_id,
          lease_id: inv.lease_id,
          expected_epoch: String(inv.epoch),
          generation_observation_id: inv.generation_observation_id,
          actor_id: inv.holder_agent_id,
          text: replyText,
          fixture_label: `synthetic:${room.worldline_id}:${inv.invocation_id}`,
        },
      },
    ],
  });
}

function resetCursorToGenesis() {
  stopAutoplay();
  state.graphView?.settleImmediately();
  dispatchAppOp(APP_OP_RESET_CURSOR);
  refreshAllFromWasm({ playChoreography: false, forceCameraReframe: true });
}

function loadNamedScenario(scenarioName) {
  stopAutoplay();
  state.graphView?.settleImmediately();
  state.loadedScenario = scenarioName;
  state.selectedFocusId = null;
  state.selectedMatrixPair = null;
  setInspectorPinned(false);
  dispatchAppOp(APP_OP_LOAD_SCENARIO, { scenario: scenarioName });
  refreshAllFromWasm({
    playChoreography: false,
    forceCameraReframe: true,
    applyInspectorRecommendation: true,
  });
}

// --- Command Palette ---
function openPalette() {
  const backdrop = document.getElementById("palette-backdrop");
  const list = document.getElementById("palette-list");
  const commands = [
    {
      label: "Toggle Presentation Mode (~70% graph stage + slide-in inspector) (v)",
      run: () => togglePresentationMode(),
    },
    {
      label: "Play Cinematic Autoplay from Genesis (w0@c0)",
      run: () => {
        state.playbackMode = "cinematic";
        resetCursorToGenesis();
        startAutoplay();
      },
    },
    {
      label: "Jump to w0@c19 — Click Codex's refused reply ('the reply that never appeared')",
      run: () => {
        stopAutoplay();
        seekCut("w0", 19, true);
      },
    },
    {
      label: "Jump to w0@c16 — Watch Floor Arbitration recency penalty (Agy 95 → 75 vs Codex 88)",
      run: () => {
        stopAutoplay();
        seekCut("w0", 16, true);
      },
    },
    {
      label: "Load Negative Control Scenario — Competing Submissions Targeting Same BidSlot",
      run: () => loadNamedScenario("duplicate_bid_control"),
    },
    {
      label: "Resume Follow Activity Camera (g)",
      run: () => state.graphView?.setCameraMode("follow", true),
    },
    {
      label: "Fit Entire World in Graph Camera",
      run: () => state.graphView?.setCameraMode("fit", true),
    },
    {
      label: "Compare w0 (Interrupted) vs w1 (Codex Finishes First)",
      run: () => {
        setInspectorPinned(true);
        state.compareLeft = "w0";
        state.compareRight = "w1";
        state.inspectorTab = "compare";
        refreshAllFromWasm({ playChoreography: false });
      },
    },
    {
      label: "Reload default Wallet Walkthrough scenario",
      run: () => loadNamedScenario("wallet"),
    },
    {
      label: "Load clean Empty Room scenario (w0@c0)",
      run: () => loadNamedScenario("empty"),
    },
  ];

  list.innerHTML = commands
    .map(
      (cmd, idx) =>
        `<button type="button" class="btn" style="justify-content:flex-start;text-align:left;" data-cmd-idx="${idx}">${esc(cmd.label)}</button>`
    )
    .join("");

  list.querySelectorAll("[data-cmd-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.getAttribute("data-cmd-idx"));
      closePalette();
      commands[idx]?.run();
    });
  });

  backdrop.hidden = false;
  list.querySelector("button")?.focus();
}

function closePalette() {
  document.getElementById("palette-backdrop").hidden = true;
}

function isEditableElement(el) {
  if (!el) {
    return false;
  }
  const tag = el.tagName?.toLowerCase();
  return tag === "input" || tag === "textarea" || tag === "select" || el.isContentEditable;
}

function wireDomEvents() {
  document.getElementById("rewind-preview").hidden = !previewAudio;
  const file = document.getElementById("rewind-wav");
  const sound = document.getElementById("rewind-mute");
  document.getElementById("btn-rewind").addEventListener("click", rewindBids);
  document.getElementById("preview-audio").addEventListener("click", () => {
    stopAutoplay();
    clearPreview();
    file.click();
  });
  file.addEventListener("change", () => {
    const clip = file.files[0];
    file.value = "";
    if (clip && !document.hidden && !muted() && !document.getElementById("btn-rewind").disabled) {
      void deck?.preview(clip);
    }
  });
  sound.addEventListener("click", () => {
    sound.setAttribute("aria-pressed", String(!muted()));
    sound.textContent = muted() ? "Unmute rewind" : "Mute rewind";
    deck?.cancel();
    renderTopBar();
  });
  window.addEventListener("pagehide", clearPreview);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) clearPreview();
  });
  document.getElementById("theme-select").addEventListener("change", (e) => {
    applyTheme(e.target.value);
  });

  document.getElementById("scenario-select").addEventListener("change", (e) => {
    loadNamedScenario(e.target.value);
  });

  document.getElementById("playback-mode-select").addEventListener("change", (e) => {
    state.playbackMode = e.target.value;
    if (state.playbackMode === "manual" && state.autoplayActive) {
      stopAutoplay();
    }
    if (state.playbackMode === "instant") {
      state.graphView?.settleImmediately();
    }
  });

  document.getElementById("worldline-select").addEventListener("change", (e) => {
    stopAutoplay();
    const wl = e.target.value;
    const branch = (state.history?.branches || []).find((b) => b.worldline_id === wl);
    seekCut(wl, branch ? branch.tip_cut_index : 0, false, true);
  });

  document.getElementById("btn-prev").addEventListener("click", () => {
    stopAutoplay();
    stepPrev();
  });
  document.getElementById("btn-next").addEventListener("click", () => {
    stopAutoplay();
    triggerSmartStep(true);
  });
  document.getElementById("btn-quick-deliver")?.addEventListener("click", () => {
    stopAutoplay();
    currentQuickDeliverHandler?.();
  });
  document.getElementById("btn-autoplay").addEventListener("click", () => toggleAutoplay());
  document.getElementById("btn-fork").addEventListener("click", () => forkCurrentCut());
  document.getElementById("btn-compare").addEventListener("click", () => {
    setInspectorPinned(true);
    state.inspectorTab = "compare";
    renderRightInspector();
  });
  document.getElementById("btn-reset").addEventListener("click", () => resetCursorToGenesis());
  document.getElementById("btn-palette").addEventListener("click", () => openPalette());
  document.getElementById("palette-close").addEventListener("click", () => closePalette());
  document.getElementById("palette-backdrop").addEventListener("click", (e) => {
    if (e.target.id === "palette-backdrop") {
      closePalette();
    }
  });

  document.getElementById("cam-mode-follow").addEventListener("click", () => {
    state.graphView?.setCameraMode("follow", state.playbackMode !== "instant");
  });
  document.getElementById("cam-mode-fit").addEventListener("click", () => {
    state.graphView?.setCameraMode("fit", state.playbackMode !== "instant");
  });
  document.getElementById("cam-mode-free").addEventListener("click", () => {
    state.graphView?.setCameraMode("free", false);
  });
  document.getElementById("btn-resume-follow").addEventListener("click", () => {
    state.graphView?.setCameraMode("follow", state.playbackMode !== "instant");
  });

  document.getElementById("btn-toggle-older-msgs").addEventListener("click", () => {
    state.graphView.toggleCompressionWindow();
    document.getElementById("btn-toggle-older-msgs").textContent =
      state.graphView.getWindowToggleLabel();
  });

  document.getElementById("btn-pin-inspector").addEventListener("click", () => {
    setInspectorPinned(!state.inspectorPinned);
    state.presInspectorManualOverride = state.inspectorPinned ? true : null;
    syncPresentationLayout({ animateInspectorSlide: true });
  });

  document.getElementById("btn-presentation")?.addEventListener("click", () => {
    togglePresentationMode();
  });
  document.getElementById("btn-pres-transcript")?.addEventListener("click", () => {
    state.presTranscriptOpen = !state.presTranscriptOpen;
    syncPresentationLayout({ animateInspectorSlide: false });
  });
  document.getElementById("btn-pres-inspector")?.addEventListener("click", () => {
    state.presInspectorManualOverride = !state.presInspectorOpen;
    syncPresentationLayout({ animateInspectorSlide: true });
  });

  document.getElementById("composer-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const input = document.getElementById("composer-input");
    const val = input.value;
    input.value = "";
    submitHumanMessage(val);
  });

  document.getElementById("graph-tab-room").addEventListener("click", () => {
    state.graphMode = "room_state";
    renderCenterGraph({ playChoreography: false, forceCameraReframe: true });
  });
  document.getElementById("graph-tab-evidence").addEventListener("click", () => {
    state.graphMode = "causal_evidence";
    renderCenterGraph({ playChoreography: false, forceCameraReframe: true });
  });
  document.getElementById("graph-tab-history").addEventListener("click", () => {
    state.graphMode = "worldline_history";
    renderCenterGraph({ playChoreography: false, forceCameraReframe: true });
  });

  document.getElementById("insp-tab-provenance").addEventListener("click", () => {
    setInspectorPinned(true);
    state.inspectorTab = "provenance";
    renderRightInspector();
  });
  document.getElementById("insp-tab-footprints").addEventListener("click", () => {
    setInspectorPinned(true);
    state.inspectorTab = "footprints";
    renderRightInspector();
  });
  document.getElementById("insp-tab-compare").addEventListener("click", () => {
    setInspectorPinned(true);
    state.inspectorTab = "compare";
    renderRightInspector();
  });
  document.getElementById("insp-tab-director")?.addEventListener("click", () => {
    setInspectorPinned(true);
    state.inspectorTab = "director";
    renderRightInspector();
  });

  document.getElementById("btn-rehearse-award")?.addEventListener("click", () => {
    stopAutoplay();
    if (state.directorState?.active) {
      dispatchAppOp(APP_OP_REHEARSE_AWARD_EXIT);
      state.inspectorTab = "provenance";
    } else {
      dispatchAppOp(APP_OP_REHEARSE_AWARD_START, {});
      state.inspectorTab = "director";
      state.graphMode = "room_state";
    }
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: true });
  });
  document.getElementById("btn-gate-a1-inject-lie")?.addEventListener("click", () => {
    dispatchAppOp(APP_OP_REHEARSE_AWARD_INJECT_LIE);
    state.inspectorTab = "director";
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: false });
  });
  document.getElementById("btn-gate-a1-export-session")?.addEventListener("click", () => {
    const statusEl = document.getElementById("gate-a1-export-status");
    try {
      const res = observeQuery("w0", QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE);
      const hexStr = String(res.bundle_cbor_hex || "");
      const bytes = new Uint8Array(hexStr.length / 2);
      for (let i = 0; i < bytes.length; i += 1) {
        bytes[i] = parseInt(hexStr.slice(i * 2, i * 2 + 2), 16);
      }
      const blob = new Blob([bytes], { type: "application/cbor" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `${res.session_id || "active-rehearsal"}.bundle.cbor`;
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
      if (statusEl) {
        statusEl.textContent = `Exported ${res.bundle_byte_len}B (${res.session_id})`;
      }
    } catch (err) {
      if (statusEl) {
        statusEl.textContent = `Export withheld: ${err?.message || String(err)}`;
      }
    }
  });
  document.getElementById("btn-gate-a-deliver")?.addEventListener("click", () => {
    dispatchAppOp(APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: true });
  });
  document.getElementById("btn-gate-a-time-20000")?.addEventListener("click", () => {
    dispatchAppOp(APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 20000 });
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: false });
  });
  document.getElementById("btn-gate-a-time-22000")?.addEventListener("click", () => {
    dispatchAppOp(APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 22000 });
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: false });
  });
  document.getElementById("btn-gate-a-time-23600")?.addEventListener("click", () => {
    dispatchAppOp(APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 23600 });
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: true });
  });
  document.getElementById("btn-gate-a-play")?.addEventListener("click", () => {
    toggleShotPlayback();
  });
  document.getElementById("gate-a-scrub-slider")?.addEventListener("input", (e) => {
    stopShotPlayback();
    setDisplayPlayheadPure(Number(e.target.value));
  });
  document.getElementById("btn-gate-a-exit")?.addEventListener("click", () => {
    stopShotPlayback();
    dispatchAppOp(APP_OP_REHEARSE_AWARD_EXIT);
    state.inspectorTab = "provenance";
    refreshAllFromWasm({ playChoreography: false, forceCameraReframe: true });
  });

  window.addEventListener("keydown", (e) => {
    if (!state.ready) {
      return;
    }
    const paletteOpen = !document.getElementById("palette-backdrop").hidden;
    if (e.key === "Escape") {
      e.preventDefault();
      if (state.shotPlaying) {
        stopShotPlayback();
        return;
      }
      if (paletteOpen) {
        closePalette();
      } else {
        openPalette();
      }
      return;
    }
    if (paletteOpen || isEditableElement(e.target) || e.metaKey || e.ctrlKey || e.altKey) {
      return;
    }

    const now = performance.now();
    if (state.spaceLeaderArmedUntil > now) {
      state.spaceLeaderArmedUntil = 0;
      if (e.key === "p") {
        e.preventDefault();
        toggleAutoplay();
        return;
      }
      if (e.key === "r") {
        e.preventDefault();
        resetCursorToGenesis();
        return;
      }
      if (e.key === "t") {
        e.preventDefault();
        cycleTheme();
        return;
      }
      if (e.key === "v") {
        e.preventDefault();
        togglePresentationMode();
        return;
      }
    }

    if (e.key === "r") {
      e.preventDefault();
      if (!e.repeat) rewindBids();
      return;
    }
    if (e.key === " ") {
      e.preventDefault();
      state.spaceLeaderArmedUntil = now + 1400;
      return;
    }
    if (e.key === "v") {
      e.preventDefault();
      togglePresentationMode();
      return;
    }
    if (e.key === "h" || e.key === "ArrowLeft") {
      e.preventDefault();
      stopAutoplay();
      stepPrev();
    } else if (e.key === "l" || e.key === "ArrowRight") {
      e.preventDefault();
      stopAutoplay();
      triggerSmartStep(true);
    } else if (e.key === "j" || e.key === "ArrowDown") {
      e.preventDefault();
      cycleSelection(1);
    } else if (e.key === "k" || e.key === "ArrowUp") {
      e.preventDefault();
      cycleSelection(-1);
    } else if (e.key === "f") {
      e.preventDefault();
      forkCurrentCut();
    } else if (e.key === "g") {
      // f-adjacent shortcut to resume Follow Activity camera without conflicting with Fork (f) (§1)!
      e.preventDefault();
      state.graphView?.setCameraMode("follow", true);
    } else if (e.key === "c") {
      e.preventDefault();
      setInspectorPinned(true);
      if (state.presentationMode && state.presInspectorManualOverride === false) {
        state.presInspectorManualOverride = null;
      }
      state.inspectorTab = "compare";
      syncPresentationLayout({ animateInspectorSlide: true });
      renderRightInspector();
    }
  });
}

function enableInteractiveControls() {
  const ids = [
    "scenario-select",
    "worldline-select",
    "btn-prev",
    "rewind-mute",
    "btn-next",
    "playback-mode-select",
    "btn-autoplay",
    "btn-fork",
    "btn-compare",
    "btn-reset",
    "btn-presentation",
    "btn-rehearse-award",
    "btn-palette",
    "composer-input",
    "composer-send",
    "graph-tab-room",
    "graph-tab-evidence",
    "graph-tab-history",
    "cam-mode-follow",
    "cam-mode-fit",
    "cam-mode-free",
    "btn-toggle-older-msgs",
    "btn-pin-inspector",
    "insp-tab-provenance",
    "insp-tab-footprints",
    "insp-tab-compare",
    "insp-tab-director",
  ];
  for (const id of ids) {
    const el = document.getElementById(id);
    if (el) {
      el.disabled = false;
    }
  }
}

function showWasmFailure(err) {
  state.ready = false;
  const banner = document.getElementById("wasm-error-banner");
  const detail = document.getElementById("wasm-error-detail");
  const badge = document.getElementById("kernel-status-badge");
  if (banner) {
    banner.hidden = false;
  }
  if (detail) {
    detail.textContent = `Echo WASM kernel failed to load (${err?.message || String(err)}). No JavaScript fallback simulator exists; interactive stepping and room controls remain disabled.`;
  }
  if (badge) {
    badge.textContent = "WASM Init Failed";
    badge.classList.add("badge-destructive");
  }
}

async function boot() {
  applyTheme(state.themePreference);
  wireDomEvents();

  state.graphView = new GraphWorkbenchView(document.getElementById("graph-svg"), {
    onSelectEntity: (focusId) => selectEntityManually(focusId),
    onSelectHistoryCut: (wl, cutIdx) => {
      stopAutoplay();
      seekCut(wl, cutIdx, false, true);
    },
    onCameraModeChanged: (newMode) => {
      state.cameraMode = newMode;
      syncCameraModeControls();
    },
    onToggleOlderMessages: () => {
      state.graphView.toggleCompressionWindow();
      document.getElementById("btn-toggle-older-msgs").textContent =
        state.graphView.getWindowToggleLabel();
    },
    onViewportTransformed: () => {
      if (state.directorState?.active) {
        renderPointerWitnessAtDisplayPlayhead(state.displayPlayheadMs);
      }
    },
  });

  try {
    const wasmModule = await import("./pkg/group_chat_kernel.js");
    await wasmModule.default();

    const params = new URLSearchParams(window.location.search);
    const initialScenario = params.get("scenario") || "wallet";
    state.loadedScenario = initialScenario;

    // Install `GroupChatKernel` via `warp_wasm::install_kernel` — NEVER call default `wasmModule.init()` afterwards!
    wasmModule.init_chat(initialScenario);

    state.wasm = wasmModule;
    state.ready = true;

    const statusBadge = document.getElementById("kernel-status-badge");
    statusBadge.textContent = "Echo warp-core WASM · Ready";
    statusBadge.classList.add("badge-primary");

    enableInteractiveControls();

    const requestedWl = params.get("wl");
    const requestedCut = params.get("cut");
    if (requestedWl || requestedCut !== null) {
      const hist = observeQuery("w0", QUERY_CHAT_HISTORY);
      const targetWl = requestedWl || hist.cursor_worldline_id;
      const branch = (hist.branches || []).find((b) => b.worldline_id === targetWl);
      const targetCut = requestedCut !== null ? Number(requestedCut) : (branch?.tip_cut_index ?? 0);
      dispatchAppOp(APP_OP_SEEK_CUT, { worldline_id: targetWl, cut_index: targetCut });
    }

    refreshAllFromWasm({
      playChoreography: false,
      forceCameraReframe: true,
      applyInspectorRecommendation: true,
    });

    window.__ECHO_CHAT_DEBUG__ = {
      ready: true,
      cinematicDurationsMs: CINEMATIC_DURATIONS_MS,
      getStateSummary: () => ({
        loadedScenario: state.loadedScenario,
        worldlineId: state.room?.worldline_id,
        cutIndex: state.room?.cut_index,
        cutId: state.room?.cut_id,
        stateRootHex: state.room?.state_root_hex,
        cameraMode: state.cameraMode,
        cameraTransform: {
          x: state.graphView.currentTransform.x,
          y: state.graphView.currentTransform.y,
          k: state.graphView.currentTransform.k,
        },
        playbackMode: state.playbackMode,
        autoplayActive: state.autoplayActive,
        inspectorTab: state.inspectorTab,
        inspectorPinned: state.inspectorPinned,
        activeStageProgress: state.activeStageProgress,
        presentationMode: state.presentationMode,
        presTranscriptOpen: state.presTranscriptOpen,
        presInspectorOpen: state.presInspectorOpen,
        selectedFocusId: state.selectedFocusId,
        isStepAnimating: Boolean(state.graphView.stepTimeline),
        directorActive: Boolean(state.directorState?.active),
        directorRevealPhase: state.directorState?.current_cut?.snapshot?.reveal_phase || null,
        directorPlayheadMs: state.directorState?.current_cut?.snapshot?.playhead_ms ?? null,
        displayPlayheadMs: state.displayPlayheadMs,
        shotPlaying: state.shotPlaying,
        pointerWitness: state.lastPointerWitness,
        dispatchIntentCount: state.dispatchIntentCount,
      }),
      setDisplayPlayheadPure,
      toggleShotPlayback,
      stopShotPlayback,
      setCinematicSpeedScale: (scale) => {
        state.cinematicSpeedScale = Number(scale);
      },
      togglePresentationMode,
      ops: {
        APP_OP_STEP_BATCH,
        APP_OP_FORK_FROM_CUT,
        APP_OP_SEEK_CUT,
        APP_OP_RESET_CURSOR,
        APP_OP_LOAD_SCENARIO,
        APP_OP_REHEARSE_AWARD_START,
        APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE,
        APP_OP_REHEARSE_AWARD_ADVANCE_TIME,
        APP_OP_REHEARSE_AWARD_SCRUB,
        APP_OP_REHEARSE_AWARD_RECONCILE,
        APP_OP_REHEARSE_AWARD_EXIT,
        APP_OP_REHEARSE_AWARD_INJECT_LIE,
      },
      queries: {
        QUERY_CHAT_ROOM,
        QUERY_CHAT_GRAPH,
        QUERY_CHAT_DECISION,
        QUERY_CHAT_FOOTPRINTS,
        QUERY_CHAT_PROVENANCE,
        QUERY_CHAT_HISTORY,
        QUERY_CHAT_COMPARE,
        QUERY_CHAT_COLD_REPLAY,
        QUERY_CHAT_RAW_LEDGER,
        QUERY_CHAT_ENGINE_CONFLICT_CONTROL,
        QUERY_DIRECTOR_STATE,
        QUERY_DIRECTOR_COLD_REPLAY,
        QUERY_TRUSTED_HOST_A1_SMOKE,
        QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY,
        QUERY_PRESENT_EXPORT_BUNDLE,
        QUERY_PRESENT_RECOVER_BUNDLE,
        QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE,
      },
      // Self-contained reference Scene 04 bundle generators (`exportActiveRehearsalBundle` reads live `self.rehearsal`).
      exportHonestBundleBytes: () => state.wasm.export_honest_presentation_bundle_cbor(),
      exportHonestBundleWithOrderBytes: (sessionId, orderOrBool) =>
        state.wasm.export_honest_bundle_with_arrival_order_cbor(
          sessionId,
          typeof orderOrBool === "string"
            ? orderOrBool
            : orderOrBool
              ? "evidence-first"
              : "time-first"
        ),
      exportActiveRehearsalBundle: () => observeQuery("w0", QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE),
      dispatchAppOp,
      observeHead,
      observeQuery,
      seekCut,
      triggerSmartStep,
      describeNextStepAction: () => describeNextStepAction(state.room),
      loadNamedScenario,
      startAutoplay,
      stopAutoplay,
      refresh: () => refreshAllFromWasm({ playChoreography: false }),
      registryMeta: () => ({
        codecId: state.wasm.get_codec_id(),
        registryVersion: state.wasm.get_registry_version(),
        schemaSha256Hex: state.wasm.get_schema_sha256_hex(),
        rawRegistryCborLen: state.wasm.get_registry_info().length,
        rawSchedulerStatusCborLen: state.wasm.scheduler_status().length,
      }),
    };
  } catch (err) {
    stopShotPlayback();
    showWasmFailure(err);
    window.__ECHO_CHAT_DEBUG__ = {
      ready: false,
      error: err?.message || String(err),
    };
  }
}

boot();
