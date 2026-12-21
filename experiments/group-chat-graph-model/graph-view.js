// D3.js + GSAP renderer with:
// - Persistent 3-mode camera (`follow` [default], `fit` [unclamped full-world bounds], `free`) with hysteresis & readable zoom (§1)
// - Seat-anchored spatial continuity & sliding/collapsible historical transcript window (§1, §7)
// - Git-style Worldline History horizontal swimlanes with DFS nested-branch ordering & collapsible linear stretches
// - Evidence-backed stage-by-stage choreography for parallel bidding (§3), floor arbitration (§4), and cancellation/refusal (§5)

/* global d3, gsap */

const MIN_FOLLOW_SCALE = 0.74;
const MAX_FOLLOW_SCALE = 1.18;
const FOLLOW_PAD = 64;
const HYSTERESIS_INNER_MARGIN = 24;

export function prefersReducedMotion() {
  return Boolean(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);
}

function truncateText(text, maxLen) {
  const raw = String(text ?? "");
  return raw.length > maxLen ? `${raw.slice(0, maxLen - 1)}…` : raw;
}

function isTerminalCanceledOrExpired(status) {
  return status === "expired" || status === "canceled_by_human" || status === "canceled_explicitly";
}

function fillForNode(d, isSelected) {
  if (d.retired) {
    return "var(--muted)";
  }
  if (isSelected) {
    return "var(--secondary)";
  }
  if (d.kind === "collapsed_transcript" || d.kind === "collapsed_history_run") {
    return "var(--muted)";
  }
  if (d.kind === "branch_activation") {
    return "var(--accent)";
  }
  return "var(--card)";
}

function strokeForNode(d, isSelected) {
  if (d.retired || isTerminalCanceledOrExpired(d.status)) {
    return "var(--destructive)";
  }
  if (d.status === "retired_on_fork") {
    return "var(--chart-1)";
  }
  if (isSelected) {
    return "var(--primary)";
  }
  switch (d.kind) {
    case "chat_root":
    case "floor":
      return "var(--primary)";
    case "participant":
      return "var(--chart-3)";
    case "transcript":
    case "message":
    case "collapsed_transcript":
      return "var(--chart-4)";
    case "mention_request":
    case "collapsed_history_run":
      return "var(--chart-1)";
    case "bid_round":
    case "bid_slot":
    case "bid_outcome":
    case "award_decision":
      return "var(--chart-2)";
    case "floor_lease":
    case "invocation":
      return "var(--chart-5)";
    case "observation_gen":
    case "observation_bid":
      return "var(--chart-3)";
    case "refused_completion":
    case "refusal_cut":
      return "var(--destructive)";
    case "branch_activation":
      return "var(--chart-1)";
    default:
      return "var(--border)";
  }
}

export class GraphWorkbenchView {
  constructor(svgEl, callbacks) {
    this.svgEl = svgEl;
    this.callbacks = callbacks;
    this.svg = d3.select(svgEl);
    this.mode = "room_state";
    this.cameraMode = "follow"; // "follow" | "fit" | "free"
    this.expandOlderMessages = false;
    this.focusChainOnly = false;
    this.lastEvidenceTotalCount = 0;
    this.lastEvidenceVisibleCount = 0;
    this.collapseHistoryRuns = true;
    this.expandedHistoryRunIds = new Set();
    this.lastGraphData = null;
    this.selectedFocusId = null;

    this.currentTransform = d3.zoomIdentity;
    this.isProgrammaticZoom = false;
    this.cameraTween = null;
    this.stepTimeline = null;
    this.lastPositioned = null;

    this.svg.selectAll("*").remove();

    const defs = this.svg.append("defs");
    const addMarker = (id, colorVar) => {
      defs
        .append("marker")
        .attr("id", id)
        .attr("viewBox", "0 -5 10 10")
        .attr("refX", 9)
        .attr("refY", 0)
        .attr("markerWidth", 6)
        .attr("markerHeight", 6)
        .attr("orient", "auto")
        .append("path")
        .attr("d", "M0,-4L10,0L0,4")
        .attr("fill", colorVar);
    };
    addMarker("arrow-solid", "var(--muted-foreground)");
    addMarker("arrow-cyclic", "var(--chart-1)");
    addMarker("arrow-fork", "var(--chart-1)");
    addMarker("arrow-highlight", "var(--primary)");
    addMarker("arrow-danger", "var(--destructive)");

    this.viewport = this.svg.append("g").attr("class", "graph-viewport");
    this.swimlaneLayer = this.viewport.append("g").attr("class", "graph-swimlanes");
    this.haloLayer = this.viewport.append("g").attr("class", "graph-halos");
    this.edgeLayer = this.viewport.append("g").attr("class", "graph-edges");
    this.nodeLayer = this.viewport.append("g").attr("class", "graph-nodes");
    this.overlayLayer = this.viewport.append("g").attr("class", "graph-overlays");
    this.stageCardLayer = this.viewport.append("g").attr("class", "graph-stage-cards");

    // Allow zooming down to 0.05x so `Fit World` can ALWAYS fit arbitrarily deep/wide worldline trees!
    this.zoom = d3
      .zoom()
      .scaleExtent([0.05, 2.6])
      .on("zoom", (event) => {
        this.currentTransform = event.transform;
        this.viewport.attr("transform", event.transform);
        this.callbacks?.onViewportTransformed?.();
        if (!this.isProgrammaticZoom && event.sourceEvent) {
          this.killCameraTween();
          if (this.cameraMode !== "free") {
            this.cameraMode = "free";
            this.callbacks?.onCameraModeChanged?.("free");
          }
        }
      });

    this.svg.call(this.zoom);

    if (typeof ResizeObserver !== "undefined") {
      let rafId = 0;
      this.resizeObserver = new ResizeObserver(() => {
        if (rafId) cancelAnimationFrame(rafId);
        rafId = requestAnimationFrame(() => {
          rafId = 0;
          if (this.cameraMode !== "free" && this.lastPositioned) {
            this.applyCameraForPositioned(this.lastPositioned, {
              animate: false,
              forceReframe: true,
            });
          }
        });
      });
      this.resizeObserver.observe(this.svgEl);
    }
  }

  killCameraTween() {
    if (this.cameraTween) {
      this.cameraTween.kill();
      this.cameraTween = null;
    }
  }

  killStepTimeline() {
    if (this.stepTimeline) {
      this.stepTimeline.kill();
      this.stepTimeline = null;
    }
    this.haloLayer.selectAll("*").remove();
    this.stageCardLayer.selectAll("*").remove();
    if (this.nodeLayer && this.edgeLayer) {
      this.setHiddenNodeIds(new Set());
    }
  }

  settleImmediately() {
    const wasAnimating = Boolean(this.stepTimeline);
    this.killStepTimeline();
    if (wasAnimating && this.lastGraphData) {
      this.renderCanonical(this.lastGraphData, this.selectedFocusId, {
        animateLayout: false,
        updateCamera: false,
      });
    }
  }

  setMode(mode) {
    this.killStepTimeline();
    this.mode = mode;
    if (this.lastGraphData) {
      if (this.activeDirectorSnapshot) {
        this.renderDirectorControlled(this.lastGraphData, this.activeDirectorSnapshot, {
          forceCameraReframe: true,
          selectedFocusId: this.selectedFocusId,
        });
      } else {
        this.renderCanonical(this.lastGraphData, this.selectedFocusId, {
          animateLayout: false,
          updateCamera: true,
          forceCameraReframe: true,
        });
      }
    }
  }

  setCameraMode(cameraMode, animate = true) {
    this.killCameraTween();
    this.cameraMode = cameraMode;
    this.callbacks?.onCameraModeChanged?.(cameraMode);
    if (cameraMode !== "free" && this.lastPositioned) {
      this.applyCameraForPositioned(this.lastPositioned, {
        animate,
        forceReframe: true,
      });
    }
  }

  toggleOlderMessages() {
    this.toggleCompressionWindow();
    return this.expandOlderMessages;
  }

  toggleCompressionWindow() {
    this.killStepTimeline();
    if (this.mode === "worldline_history") {
      this.collapseHistoryRuns = !this.collapseHistoryRuns;
      this.expandedHistoryRunIds.clear();
    } else if (this.mode === "causal_evidence") {
      this.focusChainOnly = !this.focusChainOnly;
    } else {
      this.expandOlderMessages = !this.expandOlderMessages;
    }
    if (this.lastGraphData) {
      if (this.activeDirectorSnapshot) {
        this.renderDirectorControlled(this.lastGraphData, this.activeDirectorSnapshot, {
          forceCameraReframe: true,
          selectedFocusId: this.selectedFocusId,
        });
      } else {
        this.renderCanonical(this.lastGraphData, this.selectedFocusId, {
          animateLayout: true,
          updateCamera: this.cameraMode !== "free",
          forceCameraReframe: true,
        });
      }
    }
  }

  getWindowToggleLabel() {
    if (this.mode === "worldline_history") {
      return this.collapseHistoryRuns ? "History: Compact" : "History: All Cuts";
    }
    if (this.mode === "causal_evidence") {
      const tot = this.lastEvidenceTotalCount;
      const vis = this.lastEvidenceVisibleCount;
      if (this.focusChainOnly) {
        return tot > 0 ? `Evidence: Focused (${vis}/${tot})` : "Evidence: Focused";
      }
      return tot > 0 ? `Evidence: All (${tot}/${tot})` : "Evidence: All";
    }
    return this.expandOlderMessages ? "Window: All Messages" : "Window: Sliding";
  }

  // --- Camera Framing with Unclamped Fit World, Bounded Follow Zoom & Hysteresis (§1) ---
  applyTransformProgrammatically(tx, ty, tk) {
    this.isProgrammaticZoom = true;
    try {
      this.svg.call(this.zoom.transform, d3.zoomIdentity.translate(tx, ty).scale(tk));
    } finally {
      this.isProgrammaticZoom = false;
    }
  }

  tweenCameraTo(target, animate = true) {
    this.killCameraTween();
    if (!animate || prefersReducedMotion() || typeof gsap === "undefined") {
      this.applyTransformProgrammatically(target.x, target.y, target.k);
      return;
    }
    const proxy = {
      x: this.currentTransform.x,
      y: this.currentTransform.y,
      k: this.currentTransform.k,
    };
    this.cameraTween = gsap.to(proxy, {
      x: target.x,
      y: target.y,
      k: target.k,
      duration: 0.36,
      ease: "power2.out",
      onUpdate: () => {
        this.applyTransformProgrammatically(proxy.x, proxy.y, proxy.k);
      },
      onComplete: () => {
        this.cameraTween = null;
      },
    });
  }

  computeBoundingBox(items) {
    if (!items || items.length === 0) {
      return null;
    }
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const item of items) {
      if (!Number.isFinite(item.x) || !Number.isFinite(item.y)) {
        continue;
      }
      const w = item.w || 186;
      const h = item.h || 54;
      minX = Math.min(minX, item.x);
      minY = Math.min(minY, item.y);
      maxX = Math.max(maxX, item.x + w);
      maxY = Math.max(maxY, item.y + h);
    }
    if (!Number.isFinite(minX)) {
      return null;
    }
    return {
      minX,
      minY,
      maxX,
      maxY,
      width: Math.max(1, maxX - minX),
      height: Math.max(1, maxY - minY),
    };
  }

  getUsableViewport(positioned = null) {
    const rect = this.svgEl.getBoundingClientRect?.();
    const viewW = (rect && rect.width > 0 ? rect.width : this.svgEl.clientWidth) || 720;
    const viewH = (rect && rect.height > 0 ? rect.height : this.svgEl.clientHeight) || 460;
    const svgTop = rect ? rect.top : 0;
    const svgBottom = rect ? rect.bottom : viewH;

    let topInset = 12;
    let bottomInset = 12;
    const leftInset = 12;
    const rightInset = 12;

    const hudEl = document.getElementById("choreography-hud");
    if (hudEl && !hudEl.hidden) {
      const hr = hudEl.getBoundingClientRect();
      if (hr.height > 0) {
        topInset = Math.max(topInset, hr.bottom - svgTop + 14);
      }
    } else if (positioned?.expectHudOverlay) {
      topInset = Math.max(topInset, 58);
    }

    const calloutEl = document.getElementById("unchanged-root-callout");
    if (calloutEl && !calloutEl.hidden) {
      const cr = calloutEl.getBoundingClientRect();
      if (cr.height > 0) {
        bottomInset = Math.max(bottomInset, svgBottom - cr.top + 14);
      }
    } else if (positioned?.expectBottomCallout) {
      bottomInset = Math.max(bottomInset, 72);
    }

    const toastEl = document.getElementById("presentation-msg-toast");
    if (toastEl && !toastEl.hidden) {
      const tr = toastEl.getBoundingClientRect();
      if (tr.height > 0) {
        bottomInset = Math.max(bottomInset, svgBottom - tr.top + 12);
      }
    }

    // Prevent insets from collapsing usable height on very short viewports
    if (topInset + bottomInset > viewH * 0.52) {
      const scaleDown = (viewH * 0.52) / (topInset + bottomInset);
      topInset *= scaleDown;
      bottomInset *= scaleDown;
    }

    const safeLeft = leftInset;
    const safeRight = Math.max(safeLeft + 120, viewW - rightInset);
    const safeTop = topInset;
    const safeBottom = Math.max(safeTop + 120, viewH - bottomInset);

    return {
      viewW,
      viewH,
      left: safeLeft,
      top: safeTop,
      right: safeRight,
      bottom: safeBottom,
      width: safeRight - safeLeft,
      height: safeBottom - safeTop,
    };
  }

  applyCameraForPositioned(positioned, { animate = true, forceReframe = false } = {}) {
    if (this.cameraMode === "free") {
      return;
    }
    const safe = this.getUsableViewport(positioned);
    const allItems = [
      ...(positioned.swimlanes || []).map((lane) => ({
        x: 8,
        y: lane.y - 12,
        w: lane.bandWidth,
        h: lane.h + 24,
      })),
      ...(positioned.laneHeaders || []),
      ...positioned.nodes,
      ...positioned.overlays,
      ...(positioned.stageCards || []),
    ];
    const allBox = this.computeBoundingBox(allItems);
    if (!allBox) {
      return;
    }

    if (this.cameraMode === "fit") {
      const pad = 20;
      const availW = Math.max(80, safe.width - pad * 2);
      const availH = Math.max(80, safe.height - pad * 2);
      const k = Math.min(1.16, Math.max(0.05, Math.min(availW / allBox.width, availH / allBox.height)));
      const tx = safe.left + (safe.width - allBox.width * k) / 2 - allBox.minX * k;
      const ty = safe.top + (safe.height - allBox.height * k) / 2 - allBox.minY * k;
      this.tweenCameraTo({ x: tx, y: ty, k }, animate);
      return;
    }

    // `follow` mode: frame focal items + halo badge clearance strictly inside overlay-safe viewport!
    const focalSet = new Set(positioned.focalIds || []);
    let focalItems = [
      ...positioned.nodes.filter((n) => focalSet.has(n.id)),
      ...positioned.overlays,
      ...(positioned.stageCards || []),
    ];
    if (focalItems.length === 0) {
      focalItems = positioned.nodes.slice(-4);
    }

    const rawFocalBox = this.computeBoundingBox(focalItems) || allBox;
    // Account for halo border (+10px) and top halo pill (-18px above node.y)
    const box = {
      minX: rawFocalBox.minX - 10,
      minY: rawFocalBox.minY - 20,
      maxX: rawFocalBox.maxX + 10,
      maxY: rawFocalBox.maxY + 10,
      width: Math.max(1, rawFocalBox.width + 20),
      height: Math.max(1, rawFocalBox.height + 30),
    };

    const pad = 26;
    const availW = Math.max(100, safe.width - pad * 2);
    const availH = Math.max(100, safe.height - pad * 2);
    const idealKRaw = Math.min(availW / box.width, availH / box.height);
    const minReadableFitK = Math.min(MIN_FOLLOW_SCALE, Math.max(0.5, idealKRaw));
    const k = Math.min(MAX_FOLLOW_SCALE, Math.max(minReadableFitK, idealKRaw));

    if (
      !forceReframe &&
      this.currentTransform.k >= minReadableFitK &&
      this.currentTransform.k <= MAX_FOLLOW_SCALE
    ) {
      const cur = this.currentTransform;
      const visMinX = (safe.left + HYSTERESIS_INNER_MARGIN - cur.x) / cur.k;
      const visMinY = (safe.top + HYSTERESIS_INNER_MARGIN - cur.y) / cur.k;
      const visMaxX = (safe.right - HYSTERESIS_INNER_MARGIN - cur.x) / cur.k;
      const visMaxY = (safe.bottom - HYSTERESIS_INNER_MARGIN - cur.y) / cur.k;
      const fitsInside =
        box.minX >= visMinX &&
        box.minY >= visMinY &&
        box.maxX <= visMaxX &&
        box.maxY <= visMaxY;
      const scaleClose = Math.abs(k - cur.k) / cur.k < 0.25;
      if (fitsInside && scaleClose) {
        return;
      }
    }

    const cx = (box.minX + box.maxX) / 2;
    const cy = (box.minY + box.maxY) / 2;
    const safeCenterX = (safe.left + safe.right) / 2;
    const safeCenterY = (safe.top + safe.bottom) / 2;
    const tx = safeCenterX - cx * k;
    const ty = safeCenterY - cy * k;
    this.tweenCameraTo({ x: tx, y: ty, k }, animate);
  }

  // --- 1. Room WARP State Layout (§7) ---
  layoutRoomState(data, stepChoreo, includeRetired = false) {
    const rawNodes = (data.nodes || []).map((n) => ({ ...n, w: 186, h: 54, retired: false }));
    const retiredNodes = includeRetired
      ? (stepChoreo?.retired_nodes || []).map((n) => ({ ...n, w: 186, h: 54, retired: true }))
      : [];

    const msgNodes = rawNodes.filter((n) => n.kind === "message");
    const nonMsgNodes = [...rawNodes.filter((n) => n.kind !== "message"), ...retiredNodes];

    const pinnedMsgIds = new Set();
    for (const m of msgNodes.slice(-4)) {
      pinnedMsgIds.add(m.id);
    }
    for (const mid of stepChoreo?.arbitration_card?.recency_message_ids || []) {
      pinnedMsgIds.add(`msg:${mid}`);
    }
    for (const n of nonMsgNodes) {
      if (n.kind === "mention_request" && n.origin_message_id) {
        pinnedMsgIds.add(`msg:${n.origin_message_id}`);
      }
    }

    let visibleMsgs = msgNodes;
    let collapsedGroupNode = null;
    const collapsedIds = new Set();

    if (!this.expandOlderMessages && msgNodes.length > 5) {
      let firstKeepIdx = msgNodes.findIndex((m) => pinnedMsgIds.has(m.id));
      if (firstKeepIdx < 0) {
        firstKeepIdx = Math.max(0, msgNodes.length - 4);
      }
      if (firstKeepIdx >= 2) {
        const hiddenSlice = msgNodes.slice(0, firstKeepIdx);
        hiddenSlice.forEach((m) => collapsedIds.add(m.id));
        visibleMsgs = msgNodes.slice(firstKeepIdx);
        const firstM = hiddenSlice[0].message_id || "m1";
        const lastM = hiddenSlice[hiddenSlice.length - 1].message_id || "";
        collapsedGroupNode = {
          id: "transcript:collapsed-group",
          kind: "collapsed_transcript",
          label: `Earlier (${hiddenSlice.length} messages)`,
          subtitle: `${firstM}..${lastM} · click to expand`,
          lane: "transcript",
          w: 186,
          h: 48,
          x: 274,
          y: 184,
          retired: false,
        };
      }
    }

    let reqIdx = 0;
    for (const n of nonMsgNodes) {
      switch (n.kind) {
        case "participant": {
          const seat = Number(n.seat ?? 0);
          n.x = 36;
          n.y = 104 + seat * 84;
          break;
        }
        case "chat_root": {
          n.x = 274;
          n.y = 24;
          break;
        }
        case "transcript": {
          n.x = 274;
          n.y = 104;
          break;
        }
        case "floor": {
          n.x = 536;
          n.y = 104;
          break;
        }
        case "mention_request": {
          n.x = 536 + reqIdx * 206;
          n.y = 24;
          reqIdx++;
          break;
        }
        case "bid_round": {
          n.x = 536;
          n.y = n.retired && rawNodes.some((rn) => rn.kind === "bid_round") ? 260 : 188;
          break;
        }
        case "bid_slot": {
          const seat = Number(n.seat ?? 1);
          n.x = 766;
          n.y = 104 + seat * 84;
          break;
        }
        case "floor_lease": {
          n.x = 536;
          n.y = 272;
          break;
        }
        case "invocation": {
          n.x = 536;
          n.y = 356;
          break;
        }
        default: {
          n.x = 536;
          n.y = 440;
        }
      }
    }

    const msgStartY = collapsedGroupNode ? 252 : 188;
    visibleMsgs.forEach((m, idx) => {
      m.x = 274;
      m.y = msgStartY + idx * 76;
      m.receded = visibleMsgs.length - idx > 2;
    });

    const finalNodes = [
      ...nonMsgNodes,
      ...(collapsedGroupNode ? [collapsedGroupNode] : []),
      ...visibleMsgs,
    ];
    const nodeMap = new Map(finalNodes.map((n) => [n.id, n]));

    const rawEdges = [
      ...(data.edges || []),
      ...(includeRetired ? stepChoreo?.retired_edges || [] : []),
    ];
    const finalEdges = [];
    for (const e of rawEdges) {
      if (collapsedIds.has(e.from) && collapsedIds.has(e.to)) {
        continue;
      }
      let from = e.from;
      let to = e.to;
      if (collapsedGroupNode) {
        if (from === "transcript:index" && e.kind === "head" && collapsedIds.has(to)) {
          to = collapsedGroupNode.id;
        } else if (collapsedIds.has(from) && e.kind === "next" && !collapsedIds.has(to)) {
          from = collapsedGroupNode.id;
        } else if (!collapsedIds.has(from) && e.kind === "prev" && collapsedIds.has(to)) {
          to = collapsedGroupNode.id;
        } else if (collapsedIds.has(from) || collapsedIds.has(to)) {
          continue;
        }
      }
      if (nodeMap.has(from) && nodeMap.has(to)) {
        finalEdges.push({ ...e, from, to });
      }
    }

    const hasSlots = finalNodes.some((n) => n.kind === "bid_slot");
    const baseOverlayX = hasSlots ? 986 : 768;
    const targetCounts = new Map();
    const overlays = (data.submission_overlay || []).map((ov) => {
      const anchor = nodeMap.get(ov.target_node) || nodeMap.get("floor:controller");
      const seenOnTarget = targetCounts.get(ov.target_node) || 0;
      targetCounts.set(ov.target_node, seenOnTarget + 1);
      return {
        ...ov,
        w: 204,
        h: 44,
        x: baseOverlayX,
        y: (anchor ? anchor.y : 104) + seenOnTarget * 52,
        anchorId: anchor ? anchor.id : null,
      };
    });

    const focalIds = [...(stepChoreo?.focal_node_ids || [])].map((id) =>
      collapsedIds.has(id) && collapsedGroupNode ? collapsedGroupNode.id : id
    );

    const stageCards = [];
    if (stepChoreo?.event_class === "bid_resolution" && stepChoreo?.arbitration_card) {
      const rowCount = (stepChoreo.arbitration_card.rows || []).length;
      stageCards.push({ x: 760, y: -34, w: 288, h: 52 + rowCount * 22 });
    } else if (
      stepChoreo?.event_class === "stale_completion_refusal" &&
      stepChoreo?.refusal_card
    ) {
      stageCards.push({ x: 536, y: 184, w: 268, h: 84 });
    }

    return {
      nodes: finalNodes,
      edges: finalEdges,
      overlays,
      stageCards,
      expectHudOverlay: Boolean(stepChoreo && stepChoreo.event_class !== "genesis"),
      expectBottomCallout: stepChoreo?.event_class === "stale_completion_refusal",
      laneHeaders: [],
      swimlanes: [],
      focalIds,
      collapsedCount: collapsedIds.size,
    };
  }

  // --- 2. Ledger-Complete Topological Evidence DAG Layout ---
  layoutCausalDag(data) {
    const allNodes = (data.nodes || []).map((n) => ({ ...n, w: 192, h: 54, retired: false }));
    const allEdges = data.edges || [];
    this.lastEvidenceTotalCount = allNodes.length;

    let nodes = allNodes;
    let edges = allEdges;

    const selectedMatchAll = this.selectedFocusId
      ? allNodes.find(
          (n) => n.focus_id === this.selectedFocusId || n.id.endsWith(`:${this.selectedFocusId}`)
        )
      : null;

    if (this.focusChainOnly && selectedMatchAll) {
      const fwd = new Map();
      const rev = new Map();
      for (const e of allEdges) {
        if (!fwd.has(e.from)) fwd.set(e.from, []);
        if (!rev.has(e.to)) rev.set(e.to, []);
        fwd.get(e.from).push(e.to);
        rev.get(e.to).push(e.from);
      }
      const keep = new Set([selectedMatchAll.id]);
      const qFwd = [selectedMatchAll.id];
      while (qFwd.length > 0) {
        const cur = qFwd.shift();
        for (const nxt of fwd.get(cur) || []) {
          if (!keep.has(nxt)) {
            keep.add(nxt);
            qFwd.push(nxt);
          }
        }
      }
      const qRev = [selectedMatchAll.id];
      while (qRev.length > 0) {
        const cur = qRev.shift();
        for (const prv of rev.get(cur) || []) {
          if (!keep.has(prv)) {
            keep.add(prv);
            qRev.push(prv);
          }
        }
      }
      nodes = allNodes.filter((n) => keep.has(n.id));
      edges = allEdges.filter((e) => keep.has(e.from) && keep.has(e.to));
    }

    this.lastEvidenceVisibleCount = nodes.length;

    const byDepth = new Map();
    for (const n of nodes) {
      const d = Number(n.depth ?? 0);
      if (!byDepth.has(d)) {
        byDepth.set(d, []);
      }
      byDepth.get(d).push(n);
    }
    const sortedDepths = Array.from(byDepth.keys()).sort((a, b) => a - b);
    for (const d of sortedDepths) {
      const col = byDepth.get(d);
      col.forEach((n, idx) => {
        n.x = 36 + d * 232;
        n.y = 32 + idx * 74;
      });
    }
    // Focus active/terminal effects (`depth == 0`) or selected node so Follow Activity frames readable cards!
    const selectedMatch = this.selectedFocusId
      ? nodes.find(
          (n) => n.focus_id === this.selectedFocusId || n.id.endsWith(`:${this.selectedFocusId}`)
        )
      : null;
    const focalIds = selectedMatch
      ? [selectedMatch.id]
      : nodes
          .filter((n) => Number(n.depth ?? 0) <= 1)
          .slice(-5)
          .map((n) => n.id);
    return {
      nodes,
      edges,
      overlays: [],
      laneHeaders: [],
      swimlanes: [],
      focalIds,
      collapsedCount: allNodes.length - nodes.length,
      evidenceTotalCount: allNodes.length,
      evidenceVisibleCount: nodes.length,
    };
  }

  // --- 3. Git-Style Worldline Swimlane Layout with Collapsible Linear Stretches ---
  layoutHistoryTree(data) {
    const rawNodes = (data.nodes || []).map((n) => ({ ...n, w: 194, h: 56, retired: false }));
    const rawEdges = data.edges || [];
    const lanesMeta = data.lanes || [];

    // Group cuts by worldline in cut_index order
    const byWl = new Map();
    for (const n of rawNodes) {
      if (!byWl.has(n.worldline_id)) {
        byWl.set(n.worldline_id, []);
      }
      byWl.get(n.worldline_id).push(n);
    }
    for (const list of byWl.values()) {
      list.sort((a, b) => Number(a.cut_index) - Number(b.cut_index));
    }

    // Identify cursor neighbors so immediate context around the cursor never collapses
    const cursorNode = rawNodes.find((n) => n.is_cursor);
    const keepExpandedIds = new Set();
    if (cursorNode) {
      keepExpandedIds.add(cursorNode.id);
      const siblings = byWl.get(cursorNode.worldline_id) || [];
      const cPos = siblings.findIndex((s) => s.id === cursorNode.id);
      if (cPos > 0) keepExpandedIds.add(siblings[cPos - 1].id);
      if (cPos >= 0 && cPos + 1 < siblings.length) keepExpandedIds.add(siblings[cPos + 1].id);
    }

    const visibleNodes = [];
    const collapsedNodeReplacement = new Map(); // hidden cutId -> compressed pill id

    for (const [wlId, cuts] of byWl.entries()) {
      if (!this.collapseHistoryRuns) {
        visibleNodes.push(...cuts);
        continue;
      }
      let idx = 0;
      while (idx < cuts.length) {
        const cur = cuts[idx];
        const isMustKeep = Boolean(cur.is_landmark) || keepExpandedIds.has(cur.id);
        if (isMustKeep) {
          visibleNodes.push(cur);
          idx++;
          continue;
        }
        let end = idx;
        while (
          end + 1 < cuts.length &&
          !cuts[end + 1].is_landmark &&
          !keepExpandedIds.has(cuts[end + 1].id)
        ) {
          end++;
        }
        const runLen = end - idx + 1;
        const firstCut = cuts[idx];
        const lastCut = cuts[end];
        const runId = `${wlId}:${firstCut.cut_index}-${lastCut.cut_index}`;

        if (runLen >= 2 && !this.expandedHistoryRunIds.has(runId)) {
          const pillId = `hist-run:${runId}`;
          const pillNode = {
            id: pillId,
            run_id: runId,
            worldline_id: wlId,
            lane_row: firstCut.lane_row,
            cut_index: firstCut.cut_index,
            kind: "collapsed_history_run",
            label: `⋯ ${runLen} linear cuts`,
            subtitle: `c${firstCut.cut_index}..c${lastCut.cut_index} · click to expand`,
            w: 174,
            h: 50,
            retired: false,
          };
          visibleNodes.push(pillNode);
          for (let k = idx; k <= end; k++) {
            collapsedNodeReplacement.set(cuts[k].id, pillId);
          }
        } else {
          for (let k = idx; k <= end; k++) {
            visibleNodes.push(cuts[k]);
          }
        }
        idx = end + 1;
      }
    }

    // Rewire edges through compressed pills & deduplicate internal self-edges
    const visibleById = new Map(visibleNodes.map((n) => [n.id, n]));
    const edgeDedup = new Map();
    for (const e of rawEdges) {
      const from = collapsedNodeReplacement.get(e.from) || e.from;
      const to = collapsedNodeReplacement.get(e.to) || e.to;
      if (from === to || !visibleById.has(from) || !visibleById.has(to)) {
        continue;
      }
      const key = `${from}->${to}`;
      if (!edgeDedup.has(key) || e.kind === "forked_to") {
        edgeDedup.set(key, { ...e, from, to });
      }
    }
    const visibleEdges = Array.from(edgeDedup.values());

    // Assign compact topological X columns along the history tree so nested branches align right below their parent fork!
    const inDeg = new Map(visibleNodes.map((n) => [n.id, 0]));
    const adj = new Map(visibleNodes.map((n) => [n.id, []]));
    for (const e of visibleEdges) {
      adj.get(e.from).push(e.to);
      inDeg.set(e.to, (inDeg.get(e.to) || 0) + 1);
    }
    const colMap = new Map(visibleNodes.map((n) => [n.id, 0]));
    const queue = [];
    for (const [id, deg] of inDeg.entries()) {
      if (deg === 0) queue.push(id);
    }
    while (queue.length > 0) {
      const u = queue.shift();
      const cU = colMap.get(u) || 0;
      for (const v of adj.get(u) || []) {
        if (cU + 1 > (colMap.get(v) || 0)) {
          colMap.set(v, cU + 1);
        }
        inDeg.set(v, inDeg.get(v) - 1);
        if (inDeg.get(v) === 0) {
          queue.push(v);
        }
      }
    }

    const LANE_START_X = 248;
    const COL_STEP_X = 216;
    const LANE_STEP_Y = 112;
    const TOP_Y = 34;

    let maxX = LANE_START_X + 220;
    for (const n of visibleNodes) {
      const row = Number(n.lane_row ?? 0);
      const col = colMap.get(n.id) || 0;
      n.x = LANE_START_X + col * COL_STEP_X;
      n.y = TOP_Y + row * LANE_STEP_Y;
      maxX = Math.max(maxX, n.x + n.w + 32);
    }

    const laneHeaders = lanesMeta.map((lane) => {
      const row = Number(lane.lane_row ?? 0);
      return {
        ...lane,
        id: `lane-header:${lane.worldline_id}`,
        x: 16,
        y: TOP_Y + row * LANE_STEP_Y,
        w: 208,
        h: 56,
        bandWidth: maxX,
      };
    });

    // Focal neighborhood around cursor cut so Follow Activity automatically tracks selected child tips!
    const focalIds = [];
    if (cursorNode && visibleById.has(cursorNode.id)) {
      focalIds.push(cursorNode.id);
      for (const e of visibleEdges) {
        if (e.to === cursorNode.id) focalIds.push(e.from);
        if (e.from === cursorNode.id) focalIds.push(e.to);
      }
    }

    return {
      nodes: visibleNodes,
      edges: visibleEdges,
      overlays: [],
      laneHeaders,
      swimlanes: laneHeaders,
      focalIds,
      collapsedCount: collapsedNodeReplacement.size,
    };
  }

  computePositioned(graphPayload, includeRetired = false) {
    const stepChoreo = graphPayload?.step_choreography;
    const sub = graphPayload?.[this.mode] || { nodes: [], edges: [] };
    if (this.mode === "room_state") {
      return this.layoutRoomState(sub, stepChoreo, includeRetired);
    }
    if (this.mode === "causal_evidence") {
      return this.layoutCausalDag(sub);
    }
    return this.layoutHistoryTree(sub);
  }

  // --- Keyed D3 Scene Join ---
  drawPositionedScene(positioned, selectedFocusId, animateLayout = true) {
    this.lastPositioned = positioned;
    const nodeMap = new Map(positioned.nodes.map((n) => [n.id, n]));
    const useAnim = animateLayout && !prefersReducedMotion();

    // 0. Git-Style Horizontal Swimlane Guides & Branch Headers (`worldline_history`)
    this.swimlaneLayer.selectAll("*").remove();
    if (this.mode === "worldline_history" && (positioned.swimlanes?.length || 0) > 0) {
      for (const lane of positioned.swimlanes) {
        const g = this.swimlaneLayer
          .append("g")
          .attr("class", "swimlane-band")
          .attr("data-lane-wl", lane.worldline_id);

        g.append("rect")
          .attr("x", 8)
          .attr("y", lane.y - 12)
          .attr("width", lane.bandWidth)
          .attr("height", lane.h + 24)
          .attr("rx", 10)
          .attr("fill", lane.is_active_worldline ? "var(--secondary)" : "none")
          .attr("stroke", "var(--border)")
          .attr("stroke-width", 1)
          .attr("stroke-dasharray", lane.is_active_worldline ? null : "4,4")
          .style("opacity", lane.is_active_worldline ? 0.55 : 0.45);

        const hdr = g
          .append("g")
          .attr("class", "swimlane-header-card")
          .attr("transform", `translate(${lane.x}, ${lane.y})`)
          .style("cursor", "pointer")
          .on("click", () => {
            this.callbacks?.onSelectHistoryCut?.(lane.worldline_id, Number(lane.tip_cut_index ?? 0));
          });

        hdr
          .append("rect")
          .attr("width", lane.w)
          .attr("height", lane.h)
          .attr("rx", 8)
          .attr("fill", "var(--sidebar)")
          .attr("stroke", lane.is_active_worldline ? "var(--primary)" : "var(--sidebar-border)")
          .attr("stroke-width", lane.is_active_worldline ? 2.2 : 1.3);

        hdr
          .append("text")
          .attr("x", 10)
          .attr("y", 21)
          .attr("fill", "var(--sidebar-foreground)")
          .attr("font-size", "12px")
          .attr("font-weight", "700")
          .text(truncateText(`${lane.worldline_id} · ${lane.label}`, 26));

        const originSub = lane.fork_origin
          ? `from ${lane.fork_origin.parent_worldline_id}@c${lane.fork_origin.parent_cut_index} · tip c${lane.tip_cut_index}`
          : `root branch · tip c${lane.tip_cut_index}`;
        hdr
          .append("text")
          .attr("x", 10)
          .attr("y", 40)
          .attr("fill", "var(--muted-foreground)")
          .attr("font-size", "10.5px")
          .attr("font-family", "ui-monospace, monospace")
          .text(truncateText(originSub, 28));
      }
    }

    // 1. Keyed Edges
    const edgeKey = (e) => `${e.from}->${e.to}:${e.kind}`;
    const validEdges = positioned.edges.filter((e) => nodeMap.has(e.from) && nodeMap.has(e.to));

    const computeEdgePath = (edge) => {
      const src = nodeMap.get(edge.from);
      const dst = nodeMap.get(edge.to);
      if (this.mode === "worldline_history") {
        const x1 = src.x + src.w;
        const y1 = src.y + src.h / 2;
        const x2 = dst.x;
        const y2 = dst.y + dst.h / 2;
        if (edge.kind === "forked_to") {
          const bendX = src.x + src.w + 26;
          return `M ${x1} ${y1} C ${bendX} ${y1}, ${bendX - 10} ${y2}, ${x2} ${y2}`;
        }
        const midX = (x1 + x2) / 2;
        return `M ${x1} ${y1} C ${midX} ${y1}, ${midX} ${y2}, ${x2} ${y2}`;
      }
      const x1 = src.x + src.w / 2;
      const y1 = src.y + src.h / 2;
      const x2 = dst.x + dst.w / 2;
      const y2 = dst.y + dst.h / 2;
      if (edge.cyclic_nav) {
        const cx = Math.max(src.x, dst.x) + src.w + 34;
        const cy = (y1 + y2) / 2;
        return `M ${src.x + src.w} ${y1} Q ${cx} ${cy} ${dst.x + dst.w} ${y2}`;
      }
      const midX = (x1 + x2) / 2;
      return `M ${x1} ${y1} C ${midX} ${y1}, ${midX} ${y2}, ${x2} ${y2}`;
    };

    const edgeJoin = this.edgeLayer
      .selectAll("g.graph-edge-item")
      .data(validEdges, edgeKey)
      .join(
        (enter) => {
          const g = enter.append("g").attr("class", "graph-edge-item");
          g.append("path").attr("class", "edge-path").attr("fill", "none");
          g.append("text")
            .attr("class", "edge-label")
            .attr("font-size", "10px")
            .attr("font-family", "ui-monospace, monospace");
          return g;
        },
        (update) => update,
        (exit) => exit.remove()
      );

    edgeJoin
      .attr("data-edge-from", (e) => e.from)
      .attr("data-edge-to", (e) => e.to)
      .attr("data-edge-kind", (e) => e.kind)
      .attr("data-stage-hidden", null)
      .style("pointer-events", null)
      .style("opacity", (e) => (e.retired ? 0.55 : 1));

    edgeJoin
      .select("path.edge-path")
      .attr("d", computeEdgePath)
      .attr("stroke", (e) =>
        e.retired
          ? "var(--destructive)"
          : e.kind === "forked_to" || e.cyclic_nav
            ? "var(--chart-1)"
            : e.same_root
              ? "var(--destructive)"
              : e.kind === "lease_holder"
                ? "var(--chart-5)"
                : "var(--muted-foreground)"
      )
      .attr("stroke-width", (e) =>
        e.kind === "forked_to" || e.kind === "lease_holder"
          ? 2.3
          : e.cyclic_nav || e.same_root
            ? 1.8
            : 1.35
      )
      .attr("stroke-dasharray", (e) => (e.retired || e.cyclic_nav || e.same_root ? "5,4" : null))
      .attr("marker-end", (e) =>
        e.retired || e.same_root
          ? "url(#arrow-danger)"
          : e.kind === "forked_to"
            ? "url(#arrow-fork)"
            : e.cyclic_nav
              ? "url(#arrow-cyclic)"
              : "url(#arrow-solid)"
      );

    edgeJoin.select("text.edge-label").each(function (e) {
      const txt = d3.select(this);
      if (e.cyclic_nav || e.same_root || e.kind === "forked_to") {
        const src = nodeMap.get(e.from);
        const dst = nodeMap.get(e.to);
        const lx = e.cyclic_nav ? Math.max(src.x, dst.x) + src.w + 14 : (src.x + src.w + dst.x) / 2 - 18;
        const ly = (src.y + dst.y + src.h) / 2 - 5;
        txt
          .attr("x", lx)
          .attr("y", ly)
          .attr("fill", e.same_root ? "var(--destructive)" : e.kind === "forked_to" ? "var(--chart-1)" : "var(--muted-foreground)")
          .text(e.same_root ? "same root" : e.kind === "forked_to" ? "fork" : e.kind);
      } else {
        txt.text("");
      }
    });

    // 2. Keyed Nodes
    const isNodeSelected = (d) =>
      Boolean(d.is_cursor) ||
      Boolean(
        selectedFocusId && (d.focus_id === selectedFocusId || d.id.endsWith(`:${selectedFocusId}`))
      );

    const nodeJoin = this.nodeLayer
      .selectAll("g.graph-node")
      .data(positioned.nodes, (d) => d.id)
      .join(
        (enter) => {
          const g = enter
            .append("g")
            .attr("class", "graph-node")
            .attr("transform", (d) => `translate(${d.x}, ${d.y})`)
            .style("cursor", "pointer");
          g.append("rect").attr("class", "node-rect").attr("rx", 8).attr("ry", 8);
          g.append("text")
            .attr("class", "node-title")
            .attr("x", 10)
            .attr("y", 21)
            .attr("font-size", "12px")
            .attr("font-weight", "700");
          g.append("text")
            .attr("class", "node-subtitle")
            .attr("x", 10)
            .attr("y", 40)
            .attr("font-size", "11px")
            .attr("font-family", "ui-monospace, monospace");
          g.append("text")
            .attr("class", "node-stage-tag")
            .attr("x", 184)
            .attr("y", 14)
            .attr("text-anchor", "end")
            .attr("font-size", "9px")
            .attr("font-weight", "700")
            .attr("font-family", "ui-monospace, monospace");
          return g;
        },
        (update) => {
          if (useAnim && typeof gsap !== "undefined") {
            update.each(function (d) {
              gsap.to(this, {
                attr: { transform: `translate(${d.x}, ${d.y})` },
                duration: 0.24,
                ease: "power2.out",
                overwrite: "auto",
              });
            });
          } else {
            update.attr("transform", (d) => `translate(${d.x}, ${d.y})`);
          }
          return update;
        },
        (exit) => exit.remove()
      );

    nodeJoin
      .attr("data-node-id", (d) => d.id)
      .attr("data-node-kind", (d) => d.kind || null)
      .attr("data-retired", (d) => (d.retired ? "true" : null))
      .attr("data-stage-hidden", null)
      .style("pointer-events", null)
      .style("opacity", (d) => (d.retired ? 0.72 : d.receded ? 0.84 : 1))
      .on("click", (_, d) => {
        if (d.kind === "collapsed_transcript") {
          this.callbacks?.onToggleOlderMessages?.();
          return;
        }
        if (d.kind === "collapsed_history_run" && d.run_id) {
          this.expandedHistoryRunIds.add(d.run_id);
          if (this.lastGraphData) {
            this.renderCanonical(this.lastGraphData, this.selectedFocusId, {
              animateLayout: true,
              updateCamera: this.cameraMode !== "free",
              forceCameraReframe: true,
            });
          }
          return;
        }
        if (
          this.mode === "worldline_history" &&
          d.worldline_id !== undefined &&
          d.cut_index !== undefined
        ) {
          this.callbacks?.onSelectHistoryCut?.(d.worldline_id, Number(d.cut_index));
          return;
        }
        const focus = d.focus_id || (d.id.includes(":") ? d.id.split(":")[1] : d.id);
        this.callbacks?.onSelectEntity?.(focus, d);
      });

    nodeJoin
      .select("rect.node-rect")
      .attr("width", (d) => d.w)
      .attr("height", (d) => d.h)
      .attr("fill", (d) => fillForNode(d, isNodeSelected(d)))
      .attr("stroke", (d) => strokeForNode(d, isNodeSelected(d)))
      .attr("stroke-width", (d) => (isNodeSelected(d) ? 2.7 : 1.55))
      .attr("stroke-dasharray", (d) =>
        d.retired ||
        isTerminalCanceledOrExpired(d.status) ||
        d.kind === "refused_completion" ||
        d.kind === "refusal_cut" ||
        d.kind === "collapsed_transcript" ||
        d.kind === "collapsed_history_run"
          ? "5,3"
          : null
      );

    nodeJoin
      .select("text.node-title")
      .attr("fill", "var(--foreground)")
      .text((d) => truncateText(d.label, 24));

    nodeJoin
      .select("text.node-subtitle")
      .attr("fill", "var(--muted-foreground)")
      .text((d) => truncateText(d.subtitle, 26));

    nodeJoin
      .select("text.node-stage-tag")
      .attr("fill", (d) => (d.is_cursor ? "var(--primary)" : "var(--destructive)"))
      .text((d) => (d.retired ? "RETIRING" : d.is_cursor ? "HERE" : ""));

    // 3. External Submission Overlays
    this.overlayLayer.selectAll("*").remove();
    if (this.mode === "room_state" && positioned.overlays.length > 0) {
      for (const ov of positioned.overlays) {
        const anchor = ov.anchorId ? nodeMap.get(ov.anchorId) : null;
        const accepted = ov.disposition?.outcome === "accepted";

        if (anchor) {
          this.overlayLayer
            .append("line")
            .attr("class", "overlay-connector")
            .attr("data-overlay-link", ov.candidate_id)
            .attr("x1", ov.x)
            .attr("y1", ov.y + 22)
            .attr("x2", anchor.x + anchor.w)
            .attr("y2", anchor.y + anchor.h / 2)
            .attr("stroke", accepted ? "var(--primary)" : "var(--destructive)")
            .attr("stroke-width", 1.4)
            .attr("stroke-dasharray", "3,3");
        }

        const og = this.overlayLayer
          .append("g")
          .attr("class", "submission-overlay-node")
          .attr("data-overlay-id", ov.candidate_id)
          .attr("transform", `translate(${ov.x}, ${ov.y})`)
          .style("cursor", "pointer")
          .on("click", () => {
            this.callbacks?.onSelectEntity?.(ov.candidate_id, ov);
          });

        og.append("rect")
          .attr("width", ov.w)
          .attr("height", ov.h)
          .attr("rx", 6)
          .attr("fill", "var(--popover)")
          .attr("stroke", accepted ? "var(--primary)" : "var(--destructive)")
          .attr("stroke-width", 1.55)
          .attr("stroke-dasharray", accepted ? null : "4,3");

        const statusTag = accepted
          ? "ADMITTED"
          : String(ov.disposition?.code || ov.disposition?.outcome || "REFUSED").toUpperCase();

        og.append("text")
          .attr("class", "overlay-badge-text")
          .attr("x", 8)
          .attr("y", 16)
          .attr("fill", accepted ? "var(--primary)" : "var(--destructive)")
          .attr("font-size", "10px")
          .attr("font-weight", "700")
          .attr("font-family", "ui-monospace, monospace")
          .text(truncateText(`SUBMISSION · ${statusTag}`, 28));

        og.append("text")
          .attr("x", 8)
          .attr("y", 32)
          .attr("fill", "var(--popover-foreground)")
          .attr("font-size", "11px")
          .text(truncateText(ov.label, 28));
      }
    }
  }

  renderDirectorControlled(
    graphPayload,
    directorSnapshot,
    { forceCameraReframe = false, selectedFocusId = null } = {}
  ) {
    this.killStepTimeline();
    this.lastGraphData = graphPayload;
    this.activeDirectorSnapshot = directorSnapshot || null;
    const phase = directorSnapshot?.reveal_phase || "pre_scene_masked";
    const masked = Boolean(directorSnapshot?.mask_winner_spoilers);
    const focus = directorSnapshot?.focus || null;
    this.selectedFocusId = !masked && focus ? selectedFocusId || focus.lease_id : null;

    if (this.mode !== "room_state") {
      const positioned = this.computePositioned(graphPayload, false);
      this.drawPositionedScene(positioned, this.selectedFocusId, false);
      this.applyCameraForPositioned(positioned, { animate: false, forceReframe: forceCameraReframe });
      return positioned;
    }

    const positioned = this.computePositioned(graphPayload, masked);
    this.drawPositionedScene(positioned, this.selectedFocusId, false);

    const choreo = graphPayload?.step_choreography;
    const arb = choreo?.arbitration_card;
    const nodeById = new Map(positioned.nodes.map((n) => [n.id, n]));
    const createdLeaseSet = new Set(choreo?.created_node_ids || []);

    let stageIdx = 7;
    if (phase === "pre_scene_masked") stageIdx = 1;
    else if (phase === "raw_bids_only") stageIdx = 2;
    else if (phase === "penalty_applied_masked") stageIdx = 3;
    else if (phase === "threshold_revealed_masked" || phase === "frozen_awaiting_evidence") stageIdx = 4;

    if (masked) {
      this.setHiddenNodeIds(createdLeaseSet);
      if (arb) {
        this.nodeLayer
          .selectAll("g.graph-node")
          .filter((d) => d.id === "floor:controller")
          .select("text.node-subtitle")
          .text(
            phase === "frozen_awaiting_evidence"
              ? `FROZEN · awaiting observed_floor_award`
              : `arbitrating ${arb.round_id}…`
          );
        this.drawArbitrationScoreboard(arb, stageIdx);
        if (stageIdx >= 3) {
          for (const r of arb.rows || []) {
            const sNode = nodeById.get(r.slot_node_id);
            if (sNode && r.penalty_tenths > 0) {
              this.drawHalo(
                sNode,
                `${r.raw_score_tenths} − ${r.penalty_tenths} = ${r.adjusted_score_tenths}`,
                "var(--destructive)"
              );
            }
          }
        }
        if (stageIdx >= 4) {
          this.drawHalo(
            nodeById.get(`round:${arb.round_id}`),
            phase === "frozen_awaiting_evidence"
              ? `FROZEN @ ${directorSnapshot.playhead_ms}ms · MISSING AWARD`
              : `THRESHOLD = ${arb.threshold_tenths}`,
            phase === "frozen_awaiting_evidence" ? "var(--destructive)" : "var(--primary)"
          );
        }
      }
    } else {
      this.setHiddenNodeIds(new Set());
      if (arb) {
        this.drawArbitrationScoreboard(arb, 7);
      }
      if (focus) {
        positioned.focalIds = [focus.target_graph_node_id, "floor:controller"];
        this.drawHalo(
          nodeById.get(focus.target_graph_node_id),
          `DIRECTOR FOCUS · ${focus.lease_id}`,
          "var(--primary)"
        );
      }
    }

    this.applyCameraForPositioned(positioned, {
      animate: false,
      forceReframe: forceCameraReframe || Boolean(focus),
    });
    return positioned;
  }

  renderCanonical(
    graphPayload,
    selectedFocusId,
    { animateLayout = true, updateCamera = true, forceCameraReframe = false } = {}
  ) {
    this.killStepTimeline();
    this.activeDirectorSnapshot = null;
    this.lastGraphData = graphPayload;
    this.selectedFocusId = selectedFocusId;

    const positioned = this.computePositioned(graphPayload, false);
    this.drawPositionedScene(positioned, selectedFocusId, animateLayout);
    if (updateCamera) {
      this.applyCameraForPositioned(positioned, {
        animate: animateLayout,
        forceReframe: forceCameraReframe,
      });
    }
    return positioned;
  }

  // --- Stage-by-Stage Cinematic Choreography (§3, §4, §5) ---
  drawHalo(node, label, strokeVar) {
    if (!node) {
      return null;
    }
    const g = this.haloLayer
      .append("g")
      .attr("class", "stage-halo")
      .attr("transform", `translate(${node.x - 5}, ${node.y - 5})`);
    g.append("rect")
      .attr("width", node.w + 10)
      .attr("height", node.h + 10)
      .attr("rx", 11)
      .attr("fill", "none")
      .attr("stroke", strokeVar)
      .attr("stroke-width", 2.4);
    if (label) {
      g.append("rect")
        .attr("x", 4)
        .attr("y", -14)
        .attr("width", Math.min(184, label.length * 6.5 + 12))
        .attr("height", 15)
        .attr("rx", 4)
        .attr("fill", "var(--card)")
        .attr("stroke", strokeVar)
        .attr("stroke-width", 1);
      g.append("text")
        .attr("x", 9)
        .attr("y", -3)
        .attr("fill", strokeVar)
        .attr("font-size", "9.5px")
        .attr("font-weight", "700")
        .attr("font-family", "ui-monospace, monospace")
        .text(label);
    }
    return g;
  }

  drawArbitrationScoreboard(arb, stageStep) {
    this.stageCardLayer.selectAll("*").remove();
    if (!arb) {
      return;
    }
    const x = 760;
    const y = -34;
    const rows = arb.rows || [];
    const cardH = 52 + rows.length * 22;
    const g = this.stageCardLayer
      .append("g")
      .attr("data-testid", "graph-arbitration-card")
      .attr("transform", `translate(${x}, ${y})`);

    g.append("rect")
      .attr("width", 288)
      .attr("height", cardH)
      .attr("rx", 8)
      .attr("fill", "var(--popover)")
      .attr("stroke", "var(--primary)")
      .attr("stroke-width", 1.8);

    const thrText = stageStep >= 4 ? `Threshold: ${arb.threshold_tenths}` : "Evaluating Recency…";
    g.append("text")
      .attr("x", 10)
      .attr("y", 18)
      .attr("fill", "var(--foreground)")
      .attr("font-size", "11px")
      .attr("font-weight", "700")
      .text(`Floor Arbitration · ${thrText}`);

    g.append("text")
      .attr("x", 10)
      .attr("y", 34)
      .attr("fill", "var(--muted-foreground)")
      .attr("font-size", "9.5px")
      .attr("font-family", "ui-monospace, monospace")
      .text("Agent   Raw  Recency  Final  Outcome");

    rows.forEach((r, idx) => {
      const ry = 52 + idx * 21;
      const raw = r.raw_score_tenths ?? "PASS";
      const showPenalty = stageStep >= 3 && r.status === "score";
      const recStr = showPenalty ? (r.penalty_tenths > 0 ? `-${r.penalty_tenths}` : "0") : "…";
      const finalVal =
        r.status !== "score"
          ? "—"
          : stageStep >= 3
            ? String(r.adjusted_score_tenths)
            : String(r.raw_score_tenths);
      const outStr =
        stageStep >= 5
          ? r.result_label
          : r.status === "pass"
            ? "Abstained"
            : "Pending";
      const rowColor =
        stageStep >= 5 && r.won
          ? "var(--primary)"
          : stageStep >= 3 && r.penalty_tenths > 0 && !r.qualified
            ? "var(--destructive)"
            : "var(--popover-foreground)";

      const line = `${String(r.agent_id).padEnd(7, " ")} ${String(raw).padEnd(4, " ")} ${String(recStr).padEnd(8, " ")} ${String(finalVal).padEnd(6, " ")} ${outStr}`;
      g.append("text")
        .attr("x", 10)
        .attr("y", ry)
        .attr("fill", rowColor)
        .attr("font-size", "10.5px")
        .attr("font-weight", stageStep >= 5 && r.won ? "700" : "500")
        .attr("font-family", "ui-monospace, monospace")
        .text(truncateText(line, 42));
    });
  }

  drawEpochGateCard(refusal, stageStep) {
    this.stageCardLayer.selectAll("*").remove();
    if (!refusal) {
      return;
    }
    const g = this.stageCardLayer
      .append("g")
      .attr("data-testid", "graph-refusal-gate-card")
      .attr("transform", "translate(536, 184)");

    g.append("rect")
      .attr("width", 268)
      .attr("height", 84)
      .attr("rx", 8)
      .attr("fill", "var(--popover)")
      .attr("stroke", "var(--destructive)")
      .attr("stroke-width", 2)
      .attr("stroke-dasharray", stageStep >= 3 ? "6,3" : null);

    g.append("text")
      .attr("x", 10)
      .attr("y", 20)
      .attr("fill", "var(--destructive)")
      .attr("font-size", "11px")
      .attr("font-weight", "700")
      .text(
        stageStep >= 3
          ? `ADMISSION GATE · REFUSED (${refusal.code})`
          : "ADMISSION GATE · CHECKING EPOCH"
      );

    const expEp = refusal.expected_epoch ?? "stale";
    const actEp = refusal.actual_epoch ?? "?";
    g.append("text")
      .attr("x", 10)
      .attr("y", 42)
      .attr("fill", "var(--popover-foreground)")
      .attr("font-size", "11px")
      .attr("font-family", "ui-monospace, monospace")
      .text(`Expected epoch: ${expEp}  ≠  Room epoch: ${actEp}`);

    g.append("text")
      .attr("x", 10)
      .attr("y", 64)
      .attr("fill", "var(--muted-foreground)")
      .attr("font-size", "10.5px")
      .attr("font-family", "ui-monospace, monospace")
      .text(
        stageStep >= 4
          ? `Echo tick ${refusal.echo_tick} & state_root UNCHANGED`
          : `Actor: ${refusal.actor_id || "agent"} (${refusal.invocation_id || "slot"})`
      );
  }

  setHiddenNodeIds(hiddenSet) {
    this.nodeLayer
      .selectAll("g.graph-node")
      .attr("data-stage-hidden", (d) => (hiddenSet.has(d.id) ? "true" : null))
      .style("opacity", (d) => {
        if (hiddenSet.has(d.id)) return 0;
        if (d.retired) return 0.72;
        if (d.receded) return 0.84;
        return 1;
      })
      .style("pointer-events", (d) => (hiddenSet.has(d.id) ? "none" : null));

    this.edgeLayer
      .selectAll("g.graph-edge-item")
      .attr("data-stage-hidden", (e) =>
        hiddenSet.has(e.from) || hiddenSet.has(e.to) ? "true" : null
      )
      .style("opacity", (e) => (hiddenSet.has(e.from) || hiddenSet.has(e.to) ? 0 : 1))
      .style("pointer-events", (e) =>
        hiddenSet.has(e.from) || hiddenSet.has(e.to) ? "none" : null
      );
  }

  playStepChoreography(graphPayload, footprintsPayload, decisionPayload, durationMs, hudCallbacks) {
    this.killStepTimeline();
    this.lastGraphData = graphPayload;

    const choreo = graphPayload?.step_choreography;
    const evClass = choreo?.event_class || "routine_transition";

    if (
      durationMs <= 0 ||
      prefersReducedMotion() ||
      typeof gsap === "undefined" ||
      this.mode !== "room_state" ||
      !choreo
    ) {
      this.renderCanonical(graphPayload, this.selectedFocusId, {
        animateLayout: false,
        updateCamera: true,
      });
      hudCallbacks?.onSettled?.(choreo);
      return;
    }

    const includeRetiredDuringStages =
      (choreo.retired_nodes?.length || 0) > 0 &&
      (evClass === "bid_resolution" ||
        evClass === "human_interruption" ||
        evClass === "worldline_divergence");

    const stagedPos = this.computePositioned(graphPayload, includeRetiredDuringStages);
    this.drawPositionedScene(stagedPos, this.selectedFocusId, true);
    this.applyCameraForPositioned(stagedPos, { animate: true });
    const nodeById = new Map(stagedPos.nodes.map((n) => [n.id, n]));

    const stages = this.buildStagesForEvent(
      evClass,
      choreo,
      footprintsPayload,
      decisionPayload,
      nodeById
    );
    if (stages.length <= 1) {
      this.renderCanonical(graphPayload, this.selectedFocusId, {
        animateLayout: true,
        updateCamera: true,
      });
      hudCallbacks?.onSettled?.(choreo);
      return;
    }

    const totalSec = Math.max(0.25, durationMs / 1000);
    const segSec = totalSec / stages.length;
    const tl = gsap.timeline({
      onComplete: () => {
        this.stepTimeline = null;
        this.haloLayer.selectAll("*").remove();
        this.stageCardLayer.selectAll("*").remove();
        this.renderCanonical(graphPayload, this.selectedFocusId, {
          animateLayout: true,
          updateCamera: false,
        });
        hudCallbacks?.onSettled?.(choreo);
      },
    });
    this.stepTimeline = tl;

    stages.forEach((st, idx) => {
      tl.call(
        () => {
          this.haloLayer.selectAll("*").remove();
          hudCallbacks?.onStage?.({
            eventClass: evClass,
            stageIndex: idx + 1,
            totalStages: stages.length,
            label: st.label,
          });
          st.apply();
        },
        null,
        idx * segSec
      );
    });
    tl.to({}, { duration: segSec }, (stages.length - 1) * segSec);
  }

  buildStagesForEvent(evClass, choreo, footprintsPayload, decisionPayload, nodeById) {
    if (evClass === "concurrent_bid_commit") {
      const sharedNodes = (choreo.shared_read_node_ids || [])
        .map((id) => nodeById.get(id))
        .filter(Boolean);
      const writeTargets = choreo.candidate_write_targets || [];
      const hasConflicts = (footprintsPayload?.pairwise_independence || []).some(
        (c) => !c.independent
      );
      const acceptedSlotIds = new Set();
      for (const wt of writeTargets) {
        if (wt.outcome === "accepted") {
          for (const nid of wt.write_node_ids || []) acceptedSlotIds.add(nid);
        }
      }
      const setPendingSlotSubtitles = (pending) => {
        this.nodeLayer
          .selectAll("g.graph-node")
          .filter((d) => acceptedSlotIds.has(d.id))
          .select("text.node-subtitle")
          .text((d) =>
            pending
              ? "pending · evaluating…"
              : truncateText(nodeById.get(d.id)?.subtitle ?? d.subtitle, 26)
          );
      };

      return [
        {
          label: "1/7 · Reveal incoming bid submissions",
          apply: () => {
            setPendingSlotSubtitles(true);
            writeTargets.forEach((wt) => {
              if (wt.outcome !== "accepted") {
                for (const nid of wt.write_node_ids || []) {
                  this.drawHalo(nodeById.get(nid), "CONTENDED SLOT", "var(--destructive)");
                }
              }
            });
          },
        },
        {
          label: "2/7 · Illuminate shared read dependencies (R/R)",
          apply: () => {
            setPendingSlotSubtitles(true);
            sharedNodes.forEach((n) => this.drawHalo(n, "SHARED READ (R/R)", "var(--chart-3)"));
          },
        },
        {
          label: "3/7 · Illuminate individual slot write targets",
          apply: () => {
            setPendingSlotSubtitles(true);
            const seen = new Map();
            for (const wt of writeTargets) {
              for (const nid of wt.write_node_ids || []) {
                seen.set(nid, (seen.get(nid) || 0) + 1);
              }
            }
            for (const [nid, count] of seen.entries()) {
              this.drawHalo(
                nodeById.get(nid),
                count > 1 ? `W/W CONFLICT (${count} bids)` : "ISOLATED SLOT WRITE",
                count > 1 ? "var(--destructive)" : "var(--chart-2)"
              );
            }
          },
        },
        {
          label: "4/7 · Reveal pairwise footprint independence matrix",
          apply: () => {
            setPendingSlotSubtitles(true);
            sharedNodes.forEach((n) => this.drawHalo(n, "SHARED READS · 0 CONFLICTS", "var(--chart-3)"));
          },
        },
        {
          label: hasConflicts
            ? "5/7 · Separate independent winners from displaced duplicate"
            : "5/7 · Confirm all 3 candidates pairwise independent",
          apply: () => {
            setPendingSlotSubtitles(true);
            for (const wt of writeTargets) {
              for (const nid of wt.write_node_ids || []) {
                if (wt.outcome === "accepted") {
                  this.drawHalo(nodeById.get(nid), "INDEPENDENT · ADMITTED", "var(--primary)");
                }
              }
            }
          },
        },
        {
          label: "6/7 · Commit independent slot mutations in one transaction",
          apply: () => {
            setPendingSlotSubtitles(false);
            for (const wt of writeTargets) {
              if (wt.outcome === "accepted") {
                for (const nid of wt.write_node_ids || []) {
                  this.drawHalo(nodeById.get(nid), "COMMITTED", "var(--primary)");
                }
              }
            }
          },
        },
        {
          label: `7/7 · Publish TickReceipt & new state_root (${String(
            decisionPayload?.post_root_hex || ""
          ).slice(0, 10)}…)`,
          apply: () => {
            setPendingSlotSubtitles(false);
            this.drawHalo(nodeById.get("floor:controller"), "RECEIPT SEALED", "var(--primary)");
          },
        },
      ];
    }

    if (evClass === "bid_resolution" && choreo.arbitration_card) {
      const arb = choreo.arbitration_card;
      const recMsgNodes = (arb.recency_message_ids || [])
        .map((id) => nodeById.get(`msg:${id}`))
        .filter(Boolean);
      const rows = arb.rows || [];
      const createdLeaseSet = new Set(choreo.created_node_ids || []);
      const setFloorArbitratingSubtitle = (arbitrating) => {
        this.nodeLayer
          .selectAll("g.graph-node")
          .filter((d) => d.id === "floor:controller")
          .select("text.node-subtitle")
          .text((d) =>
            arbitrating
              ? `arbitrating ${arb.round_id}…`
              : truncateText(nodeById.get(d.id)?.subtitle ?? d.subtitle, 26)
          );
      };

      return [
        {
          label: "1/7 · Highlight last 2 transcript messages for recency check",
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 1);
            recMsgNodes.forEach((n) => this.drawHalo(n, "RECENCY WINDOW", "var(--chart-1)"));
          },
        },
        {
          label: "2/7 · Trace authorship edges to identify recent speakers",
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 2);
            recMsgNodes.forEach((n) => this.drawHalo(n, `AUTHOR: ${n.author_id}`, "var(--chart-1)"));
            for (const author of arb.recent_two_authors || []) {
              this.drawHalo(nodeById.get(`participant:${author}`), "SPOKE RECENTLY", "var(--chart-1)");
            }
          },
        },
        {
          label: "3/7 · Apply −20 recency penalty to recent agent speakers",
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 3);
            for (const r of rows) {
              const sNode = nodeById.get(r.slot_node_id);
              if (sNode && r.penalty_tenths > 0) {
                this.drawHalo(
                  sNode,
                  `${r.raw_score_tenths} − ${r.penalty_tenths} = ${r.adjusted_score_tenths}`,
                  "var(--destructive)"
                );
                this.nodeLayer
                  .selectAll("g.graph-node")
                  .filter((d) => d.id === sNode.id)
                  .select("text.node-subtitle")
                  .text(`SCORE ${r.raw_score_tenths} → ${r.adjusted_score_tenths}`);
              }
            }
          },
        },
        {
          label: `4/7 · Reveal qualifying floor threshold (${arb.threshold_tenths})`,
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 4);
            this.drawHalo(
              nodeById.get(`round:${arb.round_id}`),
              `THRESHOLD = ${arb.threshold_tenths}`,
              "var(--primary)"
            );
          },
        },
        {
          label: arb.winner_agent_id
            ? `5/7 · Highlight ${arb.winner_agent_id}'s qualifying winning score`
            : "5/7 · No candidate cleared qualifying threshold",
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 5);
            for (const r of rows) {
              const sNode = nodeById.get(r.slot_node_id);
              if (sNode && r.won) {
                this.drawHalo(
                  sNode,
                  `WINNER (${r.adjusted_score_tenths} ≥ ${arb.threshold_tenths})`,
                  "var(--primary)"
                );
              }
            }
          },
        },
        {
          label: "6/7 · Retire completed BidRound and BidSlots",
          apply: () => {
            this.setHiddenNodeIds(createdLeaseSet);
            setFloorArbitratingSubtitle(true);
            this.drawArbitrationScoreboard(arb, 6);
            this.nodeLayer
              .selectAll("g.graph-node")
              .filter((d) => d.retired)
              .style("opacity", 0.28);
          },
        },
        {
          label: arb.granted_lease_id
            ? `7/7 · Materialize winning FloorLease (${arb.granted_lease_id})`
            : "7/7 · Return Floor to Idle",
          apply: () => {
            this.setHiddenNodeIds(new Set());
            setFloorArbitratingSubtitle(false);
            this.drawArbitrationScoreboard(arb, 7);
            if (arb.granted_lease_id) {
              this.drawHalo(
                nodeById.get(`lease:${arb.granted_lease_id}`),
                "GRANTED LEASE",
                "var(--primary)"
              );
            }
          },
        },
      ];
    }

    if (evClass === "human_interruption" && choreo.interruption_card) {
      const ic = choreo.interruption_card;
      const leaseNode = ic.revoked_lease_id ? nodeById.get(`lease:${ic.revoked_lease_id}`) : null;
      const invNode = ic.revoked_invocation_id
        ? nodeById.get(`inv:${ic.revoked_invocation_id}`)
        : null;
      const msgNodeId = ic.interrupting_message_id ? `msg:${ic.interrupting_message_id}` : null;
      const msgNode = msgNodeId ? nodeById.get(msgNodeId) : null;
      const reqIds = ic.created_request_node_ids || [];
      const setFloorEpochTitle = (ep) => {
        this.nodeLayer
          .selectAll("g.graph-node")
          .filter((d) => d.id === "floor:controller")
          .select("text.node-title")
          .text(`Floor · epoch ${ep}`);
      };

      return [
        {
          label: `1/5 · Focus active authority (${ic.revoked_holder_agent_id || "agent"} lease & invocation)`,
          apply: () => {
            this.setHiddenNodeIds(new Set([msgNodeId, ...reqIds].filter(Boolean)));
            setFloorEpochTitle(ic.epoch_before);
            this.drawHalo(leaseNode, "ACTIVE LEASE", "var(--chart-5)");
            this.drawHalo(invNode, "IN-FLIGHT GENERATION", "var(--chart-5)");
          },
        },
        {
          label: `2/5 · Rank 1 human message arrives (${ic.interrupting_message_id})`,
          apply: () => {
            this.setHiddenNodeIds(new Set(reqIds));
            setFloorEpochTitle(ic.epoch_before);
            this.drawHalo(msgNode, "RANK 1 · HUMAN INTERRUPT", "var(--primary)");
          },
        },
        {
          label: `3/5 · Advance Floor epoch ${ic.epoch_before} → ${ic.epoch_after}`,
          apply: () => {
            this.setHiddenNodeIds(new Set(reqIds));
            setFloorEpochTitle(ic.epoch_after);
            this.drawHalo(
              nodeById.get("floor:controller"),
              `EPOCH ${ic.epoch_before} → ${ic.epoch_after}`,
              "var(--primary)"
            );
          },
        },
        {
          label: "4/5 · Revoke active lease & preserve historical evidence in ledger",
          apply: () => {
            this.setHiddenNodeIds(new Set(reqIds));
            setFloorEpochTitle(ic.epoch_after);
            this.drawHalo(leaseNode, "REVOKED · EVIDENCE SAVED", "var(--destructive)");
            this.drawHalo(invNode, "CANCELED BY HUMAN", "var(--destructive)");
            this.nodeLayer
              .selectAll("g.graph-node")
              .filter((d) => d.retired)
              .style("opacity", 0.32);
          },
        },
        {
          label:
            reqIds.length > 0
              ? "5/5 · Materialize pending @mention request on Floor"
              : "5/5 · Schedule fresh debounce evaluation",
          apply: () => {
            this.setHiddenNodeIds(new Set());
            setFloorEpochTitle(ic.epoch_after);
            for (const rid of reqIds) {
              this.drawHalo(nodeById.get(rid), "QUEUED @MENTION", "var(--chart-1)");
            }
          },
        },
      ];
    }

    if (evClass === "stale_completion_refusal" && choreo.refusal_card) {
      const rc = choreo.refusal_card;
      return [
        {
          label: `1/4 · Late completion arrives from ${rc.actor_id || "agent"}`,
          apply: () => {
            this.drawEpochGateCard(rc, 1);
          },
        },
        {
          label: `2/4 · Compare expected epoch (${rc.expected_epoch ?? "stale"}) vs room epoch (${rc.actual_epoch})`,
          apply: () => {
            this.drawEpochGateCard(rc, 2);
            this.drawHalo(
              nodeById.get("floor:controller"),
              `ROOM EPOCH = ${rc.actual_epoch}`,
              "var(--primary)"
            );
          },
        },
        {
          label: `3/4 · Reject at pre-ingress boundary (${rc.code})`,
          apply: () => {
            this.drawEpochGateCard(rc, 3);
          },
        },
        {
          label: "4/4 · Hold: The history advanced. The room didn't change.",
          apply: () => {
            this.drawEpochGateCard(rc, 4);
            this.drawHalo(
              nodeById.get("floor:controller"),
              "ECHO ROOT UNCHANGED",
              "var(--destructive)"
            );
          },
        },
      ];
    }

    return [
      {
        label: `1/2 · Evaluate ${evClass.replaceAll("_", " ")}`,
        apply: () => {
          for (const cid of choreo.created_node_ids || []) {
            this.drawHalo(nodeById.get(cid), "CREATED", "var(--primary)");
          }
          for (const mid of choreo.modified_node_ids || []) {
            this.drawHalo(nodeById.get(mid), "UPDATED", "var(--chart-3)");
          }
        },
      },
      {
        label: `2/2 · Commit cut ${decisionPayload?.cut_id || ""}`,
        apply: () => {},
      },
    ];
  }
}
