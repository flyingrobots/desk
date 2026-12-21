//! `GroupChatKernel` implementing `echo_wasm_abi::kernel_port::KernelPort` over `ChatUniverse`.

mod dispatch;
mod observe;
mod rehearsal;

use echo_wasm_abi::kernel_port::{
    ABI_VERSION, AbiError, DispatchResponse, GlobalTick, KernelPort, ObservationArtifact,
    ObservationRequest, RegistryInfo, RunCompletion, RunId, SchedulerState, SchedulerStatus,
    WorkState, WorldlineId, error_codes,
};

use crate::error::KernelError;
use crate::fixtures::{
    build_duplicate_bid_control_universe, build_empty_universe, build_wallet_walkthrough_universe,
};
use crate::history::ChatUniverse;
use crate::ids::{domain_hash, worldline_bytes};

pub use self::rehearsal::GateARehearsalSession;

/// Application kernel installed into `warp-wasm` via `warp_wasm::install_kernel` (§1, §7).
pub struct GroupChatKernel {
    pub(super) interactive_universe: ChatUniverse,
    pub(super) rehearsal: Option<GateARehearsalSession>,
    pub(super) dispatch_generation: u64,
    pub(super) registry: RegistryInfo,
}

impl GroupChatKernel {
    /// Constructs a `GroupChatKernel` initialized with `"wallet"` or `"empty"` scenario.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if universe bootstrap or scenario execution fails.
    pub fn with_scenario(scenario: &str) -> Result<Self, KernelError> {
        let universe = match scenario {
            "empty" => build_empty_universe()?,
            "duplicate_bid_control" => build_duplicate_bid_control_universe()?,
            _ => build_wallet_walkthrough_universe()?,
        };
        Ok(Self {
            interactive_universe: universe,
            rehearsal: None,
            dispatch_generation: 0,
            registry: RegistryInfo {
                codec_id: Some("cbor-canonical-v1".to_owned()),
                registry_version: Some("1".to_owned()),
                schema_sha256_hex: Some(hex::encode(domain_hash(
                    "desk:exp:group-chat-schema:v1",
                    &[b"cmd/chat/*", b"cmd/director/*"],
                ))),
                abi_version: ABI_VERSION,
            },
        })
    }

    /// Borrows the active [`ChatUniverse`] (rehearsal subject when Gate A rehearsal is active, else interactive).
    #[must_use]
    pub fn universe(&self) -> &ChatUniverse {
        self.rehearsal
            .as_ref()
            .map_or(&self.interactive_universe, |r| &r.subject_chat)
    }

    pub(super) fn active_universe_mut(&mut self) -> &mut ChatUniverse {
        if let Some(r) = &mut self.rehearsal {
            &mut r.subject_chat
        } else {
            &mut self.interactive_universe
        }
    }

    pub(super) fn resolve_worldline_name(&self, abi_wl: &WorldlineId) -> Option<String> {
        for name in self.universe().branches.keys() {
            if &worldline_bytes(name) == abi_wl.as_bytes() {
                return Some(name.clone());
            }
        }
        None
    }

    pub(super) fn map_err(err: &KernelError) -> AbiError {
        let code = match err {
            KernelError::UnknownWorldline { .. } => error_codes::INVALID_WORLDLINE,
            KernelError::UnknownCut { .. } => error_codes::INVALID_TICK,
            KernelError::BackwardTimestamp { .. }
            | KernelError::InvalidJitterBounds { .. }
            | KernelError::WireDecode { .. } => error_codes::INVALID_PAYLOAD,
            KernelError::CanonicalAtom { .. }
            | KernelError::EngineFailure { .. }
            | KernelError::FootprintSoundness { .. }
            | KernelError::ArithmeticOverflow { .. } => error_codes::ENGINE_ERROR,
        };
        AbiError {
            code,
            message: err.to_string(),
        }
    }

    pub(super) fn current_status(&self) -> SchedulerStatus {
        let generation = self.dispatch_generation;
        SchedulerStatus {
            state: SchedulerState::Inactive,
            active_mode: None,
            work_state: WorkState::Quiescent,
            run_id: (generation > 0).then_some(RunId(generation)),
            latest_cycle_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            latest_commit_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            last_quiescent_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            last_run_completion: (generation > 0).then_some(RunCompletion::Quiesced),
        }
    }
}

impl KernelPort for GroupChatKernel {
    fn dispatch_intent(&mut self, intent_bytes: &[u8]) -> Result<DispatchResponse, AbiError> {
        self.handle_dispatch_intent(intent_bytes)
    }

    fn observe(&self, request: ObservationRequest) -> Result<ObservationArtifact, AbiError> {
        self.handle_observe(request)
    }

    fn registry_info(&self) -> RegistryInfo {
        self.registry.clone()
    }

    fn scheduler_status(&self) -> Result<SchedulerStatus, AbiError> {
        Ok(self.current_status())
    }
}
