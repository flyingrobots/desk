//! Versioned floor-bidding and timeout policy defaults for the experiment.

use serde::{Deserialize, Serialize};

use crate::error::KernelError;
use crate::ids::U64Str;

/// Configurable, versioned floor-coordination policy (§5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorPolicy {
    /// Policy version identifier recorded in every step and observation.
    pub policy_version: String,
    /// Context assembly policy identifier (`last-15@v1`).
    pub assembly_policy_version: String,
    /// Debounce duration after an ordinary human post with no pending mention requests (`1,500` ms).
    pub human_debounce_ms: U64Str,
    /// Debounce duration while pending mention requests exist (`300` ms).
    pub request_debounce_ms: U64Str,
    /// Debounce duration after an accepted bot reply or expired/canceled request (`400` ms).
    pub bot_debounce_ms: U64Str,
    /// Bid collection deadline relative to round open (`2,000` ms).
    pub bid_timeout_ms: U64Str,
    /// Generation completion deadline relative to invocation issue (`10,000` ms).
    pub generation_timeout_ms: U64Str,
    /// Minimum allowed typing lease jitter (`800` ms).
    pub min_jitter_ms: U64Str,
    /// Maximum allowed typing lease jitter (`2,500` ms).
    pub max_jitter_ms: U64Str,
    /// Default typing jitter when a batch omits an explicit override (`1,100` ms).
    pub default_jitter_ms: U64Str,
    /// Maximum consecutive automatic/direct bot replies before requiring a human post (`3`).
    pub max_consecutive_bots: u32,
    /// Base bid threshold in integer tenths (`70` = `7.0`).
    pub base_threshold_tenths: u32,
    /// Threshold escalation per consecutive bot reply in integer tenths (`15` = `1.5`).
    pub escalation_per_bot_tenths: u32,
    /// Penalty subtracted once if bidder authored either of the last two messages (`20` = `2.0`).
    pub recency_penalty_tenths: u32,
    /// Transcript suffix length checked for recency penalty (`2`).
    pub recency_turn_window: usize,
    /// Visible transcript message limit supplied to context assembly (`15`).
    pub context_message_limit: usize,
}

impl Default for FloorPolicy {
    fn default() -> Self {
        Self {
            policy_version: "desk-floor-exp@1".to_owned(),
            assembly_policy_version: "last-15@v1".to_owned(),
            human_debounce_ms: U64Str(1_500),
            request_debounce_ms: U64Str(300),
            bot_debounce_ms: U64Str(400),
            bid_timeout_ms: U64Str(2_000),
            generation_timeout_ms: U64Str(10_000),
            min_jitter_ms: U64Str(800),
            max_jitter_ms: U64Str(2_500),
            default_jitter_ms: U64Str(1_100),
            max_consecutive_bots: 3,
            base_threshold_tenths: 70,
            escalation_per_bot_tenths: 15,
            recency_penalty_tenths: 20,
            recency_turn_window: 2,
            context_message_limit: 15,
        }
    }
}

impl FloorPolicy {
    /// Computes the active bid threshold in integer tenths (`70 + 15 * consecutive_bots`).
    #[must_use]
    pub fn threshold_tenths(&self, consecutive_bots: u32) -> u32 {
        self.base_threshold_tenths.saturating_add(
            self.escalation_per_bot_tenths
                .saturating_mul(consecutive_bots),
        )
    }

    /// Validates a lease-award jitter value in milliseconds (`800..=2500` ms).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::InvalidJitterBounds`] if `jitter_ms` falls outside `[min_jitter_ms, max_jitter_ms]`.
    pub fn validate_jitter(&self, jitter_ms: u64) -> Result<u64, KernelError> {
        let min_ms = self.min_jitter_ms.0;
        let max_ms = self.max_jitter_ms.0;
        if jitter_ms < min_ms || jitter_ms > max_ms {
            return Err(KernelError::InvalidJitterBounds {
                jitter_ms,
                min_ms,
                max_ms,
            });
        }
        Ok(jitter_ms)
    }
}
