// Pure functional, rewindable stage pointer witness (`flyingrobots/desk#129`, Gate A.1 §5).
//
// Evaluates synthetic cursor position, depressed button state, and click ripple strictly as a
// pure function of `(playheadMs, committedFocusLease, stageRect, targetRect, reducedMotion)` —
// zero wall-clock accumulation, zero Echo ticks per display frame, zero DOM `.click()` calls,
// and zero synthetic `dispatch_intent` side effects across arbitrary forward/backward scrubs.

function clamp01(value) {
  if (value <= 0) return 0;
  if (value >= 1) return 1;
  return value;
}

function cubicOut(u) {
  const inv = 1 - clamp01(u);
  return 1 - inv * inv * inv;
}

/**
 * Computes the deterministic pointer witness frame at `playheadMs`.
 *
 * @param {number} playheadMs - Integer or display-interpolated presentation time in ms.
 * @param {object | null} focusLease - Committed `FocusLeaseV1` from `W_director` (`null` if uncommitted).
 * @param {{ left: number, top: number, width: number, height: number } | null} stageRect
 * @param {{ left: number, top: number, width: number, height: number } | null} targetRect
 * @param {boolean} reducedMotion - Whether `prefers-reduced-motion: reduce` is active.
 */
export function evaluatePointerWitness(
  playheadMs,
  focusLease,
  stageRect,
  targetRect,
  reducedMotion = false
) {
  if (
    !focusLease ||
    !stageRect ||
    !targetRect ||
    stageRect.width <= 0 ||
    stageRect.height <= 0 ||
    targetRect.width <= 0
  ) {
    return {
      visible: false,
      phase: "hidden",
      x: 0,
      y: 0,
      pressed: false,
      scale: 1,
      rippleActive: false,
      rippleProgress: 0,
      rippleRadius: 0,
      rippleOpacity: 0,
      targetNodeId: focusLease?.target_graph_node_id || null,
      reducedMotion,
    };
  }

  const t = Number(playheadMs ?? 0);
  const startMs = Number(focusLease.pointer_motion_start_ms ?? 23800);
  const durMs = Math.max(1, Number(focusLease.pointer_duration_ms ?? 900));
  const pressMs = Number(focusLease.pointer_press_ms ?? startMs + durMs);
  const releaseMs = Number(focusLease.pointer_release_ms ?? pressMs + 280);
  const rippleDurMs = Math.max(1, Number(focusLease.pointer_ripple_duration_ms ?? 720));

  // Target center in stage-local coordinates (CSS px inside `.graph-stage-wrap`).
  const targetX = targetRect.left - stageRect.left + targetRect.width * 0.52;
  const targetY = targetRect.top - stageRect.top + targetRect.height * 0.54;

  // Deterministic stage-relative resting origin (lower-left stage margin).
  const originX = Math.max(28, stageRect.width * 0.16);
  const originY = Math.min(stageRect.height - 28, Math.max(90, stageRect.height * 0.82));

  if (t < focusLease.committed_at_playhead_ms) {
    return {
      visible: false,
      phase: "pre_commit",
      x: originX,
      y: originY,
      pressed: false,
      scale: 1,
      rippleActive: false,
      rippleProgress: 0,
      rippleRadius: 0,
      rippleOpacity: 0,
      targetNodeId: focusLease.target_graph_node_id,
      reducedMotion,
    };
  }

  const rawTravel = clamp01((t - startMs) / durMs);
  const eased = reducedMotion ? (t >= pressMs ? 1 : 0) : cubicOut(rawTravel);

  // Subtle deterministic quadratic arc (`cubic-out-arc/v1`) when motion is allowed.
  const arcLift = reducedMotion ? 0 : Math.sin(Math.PI * eased) * -26;
  const x = reducedMotion ? targetX : originX + (targetX - originX) * eased;
  const y = reducedMotion ? targetY : originY + (targetY - originY) * eased + arcLift;

  const pressed = t >= pressMs && t <= releaseMs;
  const rippleElapsed = t - pressMs;
  const rippleActive = rippleElapsed >= 0 && rippleElapsed <= rippleDurMs;
  const rippleProgress = rippleActive ? clamp01(rippleElapsed / rippleDurMs) : 0;
  const rippleRadius = rippleActive ? 8 + rippleProgress * 34 : 0;
  const rippleOpacity = rippleActive ? Number((1 - rippleProgress * 0.88).toFixed(4)) : 0;

  let phase = "ready";
  if (t < startMs) {
    phase = "poised";
  } else if (t < pressMs) {
    phase = reducedMotion ? "reduced_motion_static_focus" : "approaching";
  } else if (pressed) {
    phase = "pressing";
  } else if (rippleActive) {
    phase = "releasing_ripple";
  } else {
    phase = "settled_clicked";
  }

  return {
    visible: true,
    phase,
    x: Number(x.toFixed(2)),
    y: Number(y.toFixed(2)),
    targetX: Number(targetX.toFixed(2)),
    targetY: Number(targetY.toFixed(2)),
    pressed,
    scale: pressed ? 0.86 : 1,
    rippleActive,
    rippleProgress: Number(rippleProgress.toFixed(4)),
    rippleRadius: Number(rippleRadius.toFixed(2)),
    rippleOpacity,
    targetNodeId: focusLease.target_graph_node_id,
    reducedMotion,
  };
}
