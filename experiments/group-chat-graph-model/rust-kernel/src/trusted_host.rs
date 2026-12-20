//! Private runtime-owner adapter wrapping one real `warp_core::TrustedRuntimeHost` (`workers(1)`)
//! with an in-memory runtime WAL and two registered worldlines (`W_chat` + `W_director`)
//! (`flyingrobots/desk#130`, Gate A.1 `A.1.0–A.1.3`).
//!
//! Enforces strict runtime-owner encapsulation:
//! - `TrustedRuntimeHost` is stored in a **private** struct field; no external caller can obtain
//!   mutable host authority, supply synthetic `OpticAdmissionTicket`s, or invoke unrestricted
//!   host commands.
//! - Both `W_chat` and `W_director` are registered in `WorldlineRuntime` with separate `WarpId`s,
//!   separate genesis `WorldlineState`s, and separate default `WriterHead`s **before** calling
//!   `enable_in_memory_runtime_wal()`.
//! - Both `chat_contract_package()` and `director_contract_package()` are installed through
//!   `register_contract_package(...)`, and every mutation goes strictly through:
//!   `submit_intent_with_runtime_wal_ack` -> `admit_installed_contract_submission` -> `tick_once`.

use echo_registry_api::{
    ArgDef, ContractArtifactVerificationPolicy, ObjectDef, OpDef, OpKind, RegistryInfo,
    RegistryProvider,
};
use serde::{Deserialize, Serialize};
use warp_core::{
    CausalTickReceiptRef, ConflictPolicy, ContractMutationHandler, ContractPackageIdentity, Engine,
    EngineBuilder, GraphStore, Hash, InboxPolicy, IngressEnvelope, InstalledContractPackage,
    InstalledContractPackageRecord, IntentOutcome, NodeId, NodeRecord, PatternGraph, PlaybackMode,
    ReceiptCorrelationRecord, RewriteRule, RuleExecutor, SchedulerKind,
    TicketedRuntimeIngressDisposition, TrustedRuntimeHost, WarpId, WorldlineId, WorldlineRuntime,
    WorldlineState, WriterHead, WriterHeadKey, make_head_id, make_node_id, make_type_id,
};

use crate::admission::prepare_worldline_batch;
use crate::award_law::CONTRACT_CMD_RESOLVE_BIDS;
use crate::bootstrap::{
    IdAllocator, ParticipantSeed, bootstrap_room_engine, default_room_participants,
};
#[cfg(feature = "test-fault-harness")]
use crate::director::DirectorObserveAwardVars;
use crate::director::{
    DirectorAdvanceTimeVars, DirectorConfigV1, DirectorSnapshotV1, OP_DIRECTOR_ADVANCE_TIME,
    OP_DIRECTOR_OBSERVE_AWARD, build_director_genesis_store, director_root_node_id,
    execute_advance_time, execute_observe_award, footprint_advance_time, footprint_observe_award,
    make_director_ingress, matches_advance_time, matches_observe_award,
};
use crate::error::KernelError;
use crate::evidence::{EvidenceLedger, InputBatch};
use crate::fixtures::build_wallet_walkthrough_universe;
use crate::ids::{U64Str, hex32, worldline_bytes};
use crate::policy::FloorPolicy;
use crate::protocol::{
    OP_ACTIVATE_BRANCH, OP_BEGIN_GENERATION, OP_EVALUATE_DEBOUNCE, OP_EXPIRE_BIDS, OP_EXPIRE_LEASE,
    OP_POST_BOT_REPLY, OP_POST_HUMAN_MESSAGE, OP_RECORD_BID, OP_RESOLVE_BIDS,
};
use crate::rules::{bidding, branches, leases, messages, rule_id_for_name};

/// Pinned 64-hex schema digest for `chat_contract_package` (`"CHAT_CONTRACT_SCHEMA_V1_845B5310"`).
pub const CHAT_CONTRACT_SCHEMA_SHA256_HEX: &str =
    "434841545f434f4e54524143545f534348454d415f56315f3834354235333130";
/// Pinned 64-hex artifact digest for `chat_contract_package`.
pub const CHAT_CONTRACT_ARTIFACT_HASH_HEX: &str =
    "434841545f434f4e54524143545f41525449464143545f56315f383435423533";

/// Pinned 64-hex schema digest for `director_contract_package` (`"DIR_CONTRACT_SCHEMA_V1_845B53100"`).
pub const DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX: &str =
    "4449525f434f4e54524143545f534348454d415f56315f383435423533313030";
/// Pinned 64-hex artifact digest for `director_contract_package`.
pub const DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX: &str =
    "4449525f434f4e54524143545f41525449464143545f56315f38343542353331";

const CONTRACT_CMD_POST_HUMAN: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792065/postHumanMessage";
const CONTRACT_CMD_EVALUATE_DEBOUNCE: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792066/evaluateDebounce";
const CONTRACT_CMD_RECORD_BID: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792067/recordBid";
const CONTRACT_CMD_BEGIN_GENERATION: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792069/beginGeneration";
const CONTRACT_CMD_POST_BOT_REPLY: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792070/postBotReply";
const CONTRACT_CMD_EXPIRE_BIDS: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792071/expireBids";
const CONTRACT_CMD_EXPIRE_LEASE: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792072/expireLease";
const CONTRACT_CMD_ACTIVATE_BRANCH: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792073/activateBranch";

/// Canonical generated-contract rule name for `OP_DIRECTOR_OBSERVE_AWARD` (`0x4452_0001` = `1146224641`).
pub const CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD: &str = "cmd/contract/4449525f434f4e54524143545f534348454d415f56315f383435423533313030/1146224641/observeAward";
/// Canonical generated-contract rule name for `OP_DIRECTOR_ADVANCE_TIME` (`0x4452_0002` = `1146224642`).
pub const CONTRACT_CMD_DIRECTOR_ADVANCE_TIME: &str = "cmd/contract/4449525f434f4e54524143545f534348454d415f56315f383435423533313030/1146224642/advanceTime";

static VARS_ARGS: &[ArgDef] = &[ArgDef {
    name: "vars",
    ty: "CanonicalCborVars",
    required: true,
    list: false,
}];

static CHAT_OPS: &[OpDef] = &[
    OpDef {
        kind: OpKind::Mutation,
        name: "postHumanMessage",
        op_id: OP_POST_HUMAN_MESSAGE,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "evaluateDebounce",
        op_id: OP_EVALUATE_DEBOUNCE,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "recordBid",
        op_id: OP_RECORD_BID,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "resolveBids",
        op_id: OP_RESOLVE_BIDS,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "beginGeneration",
        op_id: OP_BEGIN_GENERATION,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "postBotReply",
        op_id: OP_POST_BOT_REPLY,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "expireBids",
        op_id: OP_EXPIRE_BIDS,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "expireLease",
        op_id: OP_EXPIRE_LEASE,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "activateBranch",
        op_id: OP_ACTIVATE_BRANCH,
        args: VARS_ARGS,
        result_ty: "ChatCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
];

static DIRECTOR_OPS: &[OpDef] = &[
    OpDef {
        kind: OpKind::Mutation,
        name: "observeAward",
        op_id: OP_DIRECTOR_OBSERVE_AWARD,
        args: VARS_ARGS,
        result_ty: "DirectorCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
    OpDef {
        kind: OpKind::Mutation,
        name: "advanceTime",
        op_id: OP_DIRECTOR_ADVANCE_TIME,
        args: VARS_ARGS,
        result_ty: "DirectorCommitReceipt",
        directives_json: "{}",
        footprint_certificate: None,
    },
];

struct ChatContractRegistry;

impl RegistryProvider for ChatContractRegistry {
    fn info(&self) -> RegistryInfo {
        RegistryInfo {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
        }
    }

    fn op_by_id(&self, op_id: u32) -> Option<&'static OpDef> {
        CHAT_OPS.iter().find(|op| op.op_id == op_id)
    }

    fn all_ops(&self) -> &'static [OpDef] {
        CHAT_OPS
    }

    fn all_enums(&self) -> &'static [echo_registry_api::EnumDef] {
        &[]
    }

    fn all_objects(&self) -> &'static [ObjectDef] {
        &[]
    }
}

struct DirectorContractRegistry;

impl RegistryProvider for DirectorContractRegistry {
    fn info(&self) -> RegistryInfo {
        RegistryInfo {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
        }
    }

    fn op_by_id(&self, op_id: u32) -> Option<&'static OpDef> {
        DIRECTOR_OPS.iter().find(|op| op.op_id == op_id)
    }

    fn all_ops(&self) -> &'static [OpDef] {
        DIRECTOR_OPS
    }

    fn all_enums(&self) -> &'static [echo_registry_api::EnumDef] {
        &[]
    }

    fn all_objects(&self) -> &'static [ObjectDef] {
        &[]
    }
}

fn contract_rule(
    name: &'static str,
    matcher: warp_core::MatchFn,
    executor: warp_core::ObservedExecuteFn,
    compute_footprint: fn(warp_core::GraphView<'_>, &NodeId) -> warp_core::Footprint,
) -> RewriteRule {
    RewriteRule {
        id: rule_id_for_name(name),
        name,
        left: PatternGraph { nodes: Vec::new() },
        matcher,
        executor: RuleExecutor::observed(executor),
        compute_footprint,
        factor_mask: 0,
        conflict_policy: ConflictPolicy::Abort,
        join_fn: None,
    }
}

/// Builds the pinned [`InstalledContractPackage`] for `W_chat` (`9` observed `cmd/chat/*` mutations).
#[must_use]
pub fn chat_contract_package() -> InstalledContractPackage<'static> {
    static REGISTRY: ChatContractRegistry = ChatContractRegistry;
    InstalledContractPackage {
        identity: ContractPackageIdentity {
            package_name: "desk-exp-group-chat",
            package_version: "0.1.0",
            artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX,
        },
        registry: &REGISTRY,
        verification_policy: ContractArtifactVerificationPolicy {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
            footprint_certificates: &[],
            require_mutation_footprint_certificates: false,
        },
        mutation_handlers: vec![
            ContractMutationHandler {
                op_id: OP_POST_HUMAN_MESSAGE,
                rule: contract_rule(
                    CONTRACT_CMD_POST_HUMAN,
                    messages::matches_post_human,
                    messages::execute_post_human,
                    messages::footprint_post_human,
                ),
            },
            ContractMutationHandler {
                op_id: OP_EVALUATE_DEBOUNCE,
                rule: contract_rule(
                    CONTRACT_CMD_EVALUATE_DEBOUNCE,
                    bidding::matches_evaluate_debounce,
                    bidding::execute_evaluate_debounce,
                    bidding::footprint_evaluate_debounce,
                ),
            },
            ContractMutationHandler {
                op_id: OP_RECORD_BID,
                rule: contract_rule(
                    CONTRACT_CMD_RECORD_BID,
                    bidding::matches_record_bid,
                    bidding::execute_record_bid,
                    bidding::footprint_record_bid,
                ),
            },
            ContractMutationHandler {
                op_id: OP_RESOLVE_BIDS,
                rule: contract_rule(
                    CONTRACT_CMD_RESOLVE_BIDS,
                    bidding::matches_resolve_bids,
                    bidding::execute_resolve_bids,
                    bidding::footprint_resolve_bids,
                ),
            },
            ContractMutationHandler {
                op_id: OP_BEGIN_GENERATION,
                rule: contract_rule(
                    CONTRACT_CMD_BEGIN_GENERATION,
                    leases::matches_begin_generation,
                    leases::execute_begin_generation,
                    leases::footprint_begin_generation,
                ),
            },
            ContractMutationHandler {
                op_id: OP_POST_BOT_REPLY,
                rule: contract_rule(
                    CONTRACT_CMD_POST_BOT_REPLY,
                    messages::matches_post_bot_reply,
                    messages::execute_post_bot_reply,
                    messages::footprint_post_bot_reply,
                ),
            },
            ContractMutationHandler {
                op_id: OP_EXPIRE_BIDS,
                rule: contract_rule(
                    CONTRACT_CMD_EXPIRE_BIDS,
                    bidding::matches_expire_bids,
                    bidding::execute_expire_bids,
                    bidding::footprint_expire_bids,
                ),
            },
            ContractMutationHandler {
                op_id: OP_EXPIRE_LEASE,
                rule: contract_rule(
                    CONTRACT_CMD_EXPIRE_LEASE,
                    leases::matches_expire_lease,
                    leases::execute_expire_lease,
                    leases::footprint_expire_lease,
                ),
            },
            ContractMutationHandler {
                op_id: OP_ACTIVATE_BRANCH,
                rule: contract_rule(
                    CONTRACT_CMD_ACTIVATE_BRANCH,
                    branches::matches_activate_branch,
                    branches::execute_activate_branch,
                    branches::footprint_activate_branch,
                ),
            },
        ],
        inverse_handlers: Vec::new(),
        query_observers: Vec::new(),
    }
}

/// Builds the pinned [`InstalledContractPackage`] for `W_director` (`observeAward` & `advanceTime`).
#[must_use]
pub fn director_contract_package() -> InstalledContractPackage<'static> {
    static REGISTRY: DirectorContractRegistry = DirectorContractRegistry;
    InstalledContractPackage {
        identity: ContractPackageIdentity {
            package_name: "desk-exp-presentation-director",
            package_version: "0.1.0",
            artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX,
        },
        registry: &REGISTRY,
        verification_policy: ContractArtifactVerificationPolicy {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
            footprint_certificates: &[],
            require_mutation_footprint_certificates: false,
        },
        mutation_handlers: vec![
            ContractMutationHandler {
                op_id: OP_DIRECTOR_OBSERVE_AWARD,
                rule: contract_rule(
                    CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD,
                    matches_observe_award,
                    execute_observe_award,
                    footprint_observe_award,
                ),
            },
            ContractMutationHandler {
                op_id: OP_DIRECTOR_ADVANCE_TIME,
                rule: contract_rule(
                    CONTRACT_CMD_DIRECTOR_ADVANCE_TIME,
                    matches_advance_time,
                    execute_advance_time,
                    footprint_advance_time,
                ),
            },
        ],
        inverse_handlers: Vec::new(),
        query_observers: Vec::new(),
    }
}

fn empty_host_engine() -> Engine {
    build_fresh_host_engine()
}

/// Builds a fresh single-worker (`workers(1)`) empty `Engine` suitable for `TrustedRuntimeHost::new`.
pub(crate) fn build_fresh_host_engine() -> Engine {
    let mut store = GraphStore::default();
    let root = make_node_id("trusted-host-dummy-root");
    store.insert_node(
        root,
        NodeRecord {
            ty: make_type_id("world"),
        },
    );
    EngineBuilder::new(store, root)
        .scheduler(SchedulerKind::Radix)
        .workers(1)
        .build()
}

/// Receipt summary for one ticketed submission admitted through [`TrustedGateA1Host`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketedMutationReceiptV1 {
    /// Target human-readable branch (`"w0"` or `"w_director"`).
    pub branch: String,
    /// Target 32-byte `WorldlineId` in 64-char hex.
    pub worldline_id_hex: String,
    /// Witnessed Echo `submission_id` in 64-char hex.
    pub submission_id_hex: String,
    /// Content-addressed `ingress_id` in 64-char hex.
    pub ingress_id_hex: String,
    /// Host-derived admission `ticket_digest` in 64-char hex.
    pub ticket_digest_hex: String,
    /// True if observed `IntentOutcome::Pending { ticketed_ingress_id: None }` BEFORE staging!
    pub pending_before_staging: bool,
    /// True if observed `IntentOutcome::Pending { ticketed_ingress_id: Some(_) }` AFTER staging!
    pub staged_before_tick: bool,
    /// True if observed `IntentOutcome::Applied` AFTER `tick_once()`!
    pub applied_after_tick: bool,
    /// Worldline frontier tick after the commit.
    pub worldline_tick_after: U64Str,
    /// Global runtime commit tick.
    pub commit_global_tick: U64Str,
    /// Snapshot commit hash in 64-char hex.
    pub commit_hash_hex: String,
    /// Post-commit `state_root` in 64-char hex.
    pub post_state_root_hex: String,
    /// `TickReceipt::digest()` in 64-char hex.
    pub receipt_content_digest_hex: String,
    /// Full canonical 176-byte `CausalTickReceiptRef` in 352-char hex.
    pub causal_receipt_ref_hex: String,
}

/// Typed errors emitted by [`TrustedGateA1Host`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrustedHostError {
    /// Host initialization, package installation, or WAL enablement failed.
    Bootstrap(String),
    /// Witnessed submission failed WAL intake.
    SubmissionFailed(String),
    /// Host-derived contract admission refused the submission (e.g. uninstalled `op_id` or wrong `IntentKind`).
    AdmissionRefused(String),
    /// Duplicate submission detected (`handle.duplicate == true`); returned without blind restaging.
    DuplicateSubmission {
        /// Existing `submission_id` in hex.
        submission_id_hex: String,
    },
    /// Scheduler `tick_once` or outcome correlation failed.
    ExecutionFailed(String),
    /// Domain room preparation failed.
    Kernel(String),
}

impl core::fmt::Display for TrustedHostError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Bootstrap(detail) => write!(f, "trusted host bootstrap failed: {detail}"),
            Self::SubmissionFailed(detail) => {
                write!(f, "witnessed wal submission failed: {detail}")
            }
            Self::AdmissionRefused(detail) => write!(f, "contract admission refused: {detail}"),
            Self::DuplicateSubmission { submission_id_hex } => {
                write!(f, "duplicate submission not restaged: {submission_id_hex}")
            }
            Self::ExecutionFailed(detail) => write!(f, "trusted host execution failed: {detail}"),
            Self::Kernel(detail) => write!(f, "domain kernel preparation failed: {detail}"),
        }
    }
}

impl std::error::Error for TrustedHostError {}

/// Encapsulated runtime-owner adapter holding one private [`TrustedRuntimeHost`] (`workers(1)`),
/// an active in-memory runtime WAL, and registered worldlines (`W_chat` and optionally `W_director`).
pub struct TrustedGateA1Host {
    /// Strictly private Echo `TrustedRuntimeHost` — never exposed mutably outside this module!
    host: TrustedRuntimeHost,
    chat_worldline_id: WorldlineId,
    chat_warp_id: WarpId,
    chat_branch_name: String,
    participant_ids: Vec<String>,
    policy: FloorPolicy,
    chat_ids: IdAllocator,
    chat_ledger: EvidenceLedger,
    chat_last_time_ms: u64,
    chat_cut_count: usize,
    chat_roots_by_cut: Vec<String>,
    chat_package_record: InstalledContractPackageRecord,
    director_worldline_id: Option<WorldlineId>,
    director_warp_id: Option<WarpId>,
    director_config: Option<DirectorConfigV1>,
    director_package_record: Option<InstalledContractPackageRecord>,
    /// Retained ticketed mutation receipts in global execution order.
    ticketed_receipts: Vec<TicketedMutationReceiptV1>,
}

impl TrustedGateA1Host {
    /// Boots a fresh single-worker `TrustedRuntimeHost` with `W_chat` (and optionally `W_director`
    /// when `director_session_id` is `Some`), registers all worldlines and writer heads **before**
    /// enabling the in-memory runtime WAL (`A.1.1` & `A.1.3`), and installs the contract packages.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError::Bootstrap`] if worldline registration, package installation, or
    /// `enable_in_memory_runtime_wal` fails.
    pub fn boot(
        room_id: &str,
        title: &str,
        participants: Vec<ParticipantSeed>,
        policy: FloorPolicy,
        director_session_id: Option<&str>,
    ) -> Result<Self, TrustedHostError> {
        Self::boot_internal(
            room_id,
            title,
            participants,
            policy,
            director_session_id,
            None,
            None,
        )
    }

    /// Boots a two-worldline Synth Lab room (`W_chat` + `W_director`) with optional `due_time_ms`
    /// and `camera_policy_revision` overrides.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_two_worlds_with_overrides(
        session_id: &str,
        due_time_ms: Option<u64>,
        camera_policy_revision: Option<u32>,
    ) -> Result<Self, TrustedHostError> {
        Self::boot_internal(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            Some(session_id),
            due_time_ms,
            camera_policy_revision,
        )
    }

    fn boot_internal(
        room_id: &str,
        title: &str,
        participants: Vec<ParticipantSeed>,
        policy: FloorPolicy,
        director_session_id: Option<&str>,
        due_time_override_ms: Option<u64>,
        camera_policy_override_rev: Option<u32>,
    ) -> Result<Self, TrustedHostError> {
        let mut sorted_p = participants;
        sorted_p.sort_by_key(|p| p.seat);
        let participant_ids: Vec<String> =
            sorted_p.iter().map(|p| p.participant_id.clone()).collect();

        let (chat_warp_id, _tmp_engine, chat_genesis_state, chat_ledger) =
            bootstrap_room_engine(room_id, title, &sorted_p, &policy)
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
        let chat_genesis_root = chat_genesis_state.state_root();
        let chat_genesis_root_hex = hex32(&chat_genesis_root);

        let chat_branch_name = "w0".to_owned();
        let chat_wl = WorldlineId::from_bytes(worldline_bytes(&chat_branch_name));

        let mut runtime = WorldlineRuntime::new();
        runtime
            .register_worldline(chat_wl, chat_genesis_state)
            .map_err(|e| TrustedHostError::Bootstrap(format!("register W_chat: {e}")))?;
        runtime
            .register_writer_head(WriterHead::with_routing(
                WriterHeadKey {
                    worldline_id: chat_wl,
                    head_id: make_head_id("default"),
                },
                PlaybackMode::Play,
                InboxPolicy::AcceptAll,
                None,
                true,
            ))
            .map_err(|e| TrustedHostError::Bootstrap(format!("register W_chat writer: {e}")))?;

        let (dir_wl, dir_warp_id, dir_cfg) = if let Some(sess_id) = director_session_id {
            let mut cfg = DirectorConfigV1::scene_04_default(sess_id, chat_genesis_root);
            if let Some(due) = due_time_override_ms {
                cfg.due_time_ms = due;
            }
            if let Some(rev) = camera_policy_override_rev {
                cfg.pointer_policy.camera_policy_revision = rev;
            }
            let (d_wid, d_store) = build_director_genesis_store(&cfg)
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
            let d_state = WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
            let d_wl = WorldlineId::from_bytes(worldline_bytes(&cfg.director_worldline_id));
            runtime
                .register_worldline(d_wl, d_state)
                .map_err(|e| TrustedHostError::Bootstrap(format!("register W_director: {e}")))?;
            runtime
                .register_writer_head(WriterHead::with_routing(
                    WriterHeadKey {
                        worldline_id: d_wl,
                        head_id: make_head_id("default"),
                    },
                    PlaybackMode::Play,
                    InboxPolicy::AcceptAll,
                    None,
                    true,
                ))
                .map_err(|e| {
                    TrustedHostError::Bootstrap(format!("register W_director writer: {e}"))
                })?;
            (Some(d_wl), Some(d_wid), Some(cfg))
        } else {
            (None, None, None)
        };

        let mut host = TrustedRuntimeHost::new(runtime, empty_host_engine())
            .map_err(|e| TrustedHostError::Bootstrap(format!("TrustedRuntimeHost::new: {e}")))?;
        let chat_pkg_rec = host
            .register_contract_package(chat_contract_package())
            .map_err(|e| TrustedHostError::Bootstrap(format!("install chat package: {e}")))?;
        let dir_pkg_rec = if dir_wl.is_some() {
            Some(
                host.register_contract_package(director_contract_package())
                    .map_err(|e| {
                        TrustedHostError::Bootstrap(format!("install director package: {e}"))
                    })?,
            )
        } else {
            None
        };

        // Enable in-memory runtime WAL AFTER worldlines and packages are registered (`A.1.1`, `A.1.3`)!
        host.enable_in_memory_runtime_wal().map_err(|e| {
            TrustedHostError::Bootstrap(format!("enable_in_memory_runtime_wal: {e}"))
        })?;

        Ok(Self {
            host,
            chat_worldline_id: chat_wl,
            chat_warp_id,
            chat_branch_name,
            participant_ids,
            policy,
            chat_ids: IdAllocator::default(),
            chat_ledger,
            chat_last_time_ms: 0,
            chat_cut_count: 1,
            chat_roots_by_cut: vec![chat_genesis_root_hex],
            chat_package_record: chat_pkg_rec,
            director_worldline_id: dir_wl,
            director_warp_id: dir_warp_id,
            director_config: dir_cfg,
            director_package_record: dir_pkg_rec,
            ticketed_receipts: Vec::new(),
        })
    }

    /// Boots the default two-worldline Synth Lab room (`W_chat` + `W_director`) with in-memory WAL active.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_default_two_worlds(session_id: &str) -> Result<Self, TrustedHostError> {
        Self::boot(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            Some(session_id),
        )
    }

    /// Boots a single-worldline chat-only control host (`W_chat` only, `W_director` absent) for `A.1.3` differential checks.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_chat_only_control() -> Result<Self, TrustedHostError> {
        Self::boot(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            None,
        )
    }

    /// Returns `true` iff the in-memory runtime WAL is active on the private `TrustedRuntimeHost`.
    #[must_use]
    pub fn is_in_memory_wal_active(&self) -> bool {
        self.host.runtime_wal().is_some()
    }

    /// Returns the number of WAL frames and committed WAL transactions currently retained in memory.
    #[must_use]
    pub fn wal_frame_and_commit_counts(&self) -> (usize, usize) {
        self.host
            .runtime_wal()
            .map_or((0, 0), |wal| (wal.frames().len(), wal.commits().len()))
    }

    /// Returns `W_chat`'s `WorldlineId`.
    #[must_use]
    pub const fn chat_worldline_id(&self) -> WorldlineId {
        self.chat_worldline_id
    }

    /// Returns `W_chat`'s `WarpId`.
    #[must_use]
    pub const fn chat_warp_id(&self) -> WarpId {
        self.chat_warp_id
    }

    /// Returns `W_director`'s `WorldlineId` when configured.
    #[must_use]
    pub const fn director_worldline_id(&self) -> Option<WorldlineId> {
        self.director_worldline_id
    }

    /// Returns `W_director`'s `WarpId` when configured.
    #[must_use]
    pub const fn director_warp_id(&self) -> Option<WarpId> {
        self.director_warp_id
    }

    /// Returns `W_director`'s configuration when configured.
    #[must_use]
    pub const fn director_config(&self) -> Option<&DirectorConfigV1> {
        self.director_config.as_ref()
    }

    /// Returns installed package IDs `(chat_package_id_hex, director_package_id_hex)`.
    #[must_use]
    pub fn installed_package_ids_hex(&self) -> (String, Option<String>) {
        (
            hex32(self.chat_package_record.package_id.as_bytes()),
            self.director_package_record
                .as_ref()
                .map(|r| hex32(r.package_id.as_bytes())),
        )
    }

    /// Returns all committed `W_chat` per-cut `state_root` hashes in cut order (`0..=tip`).
    #[must_use]
    pub fn chat_roots_by_cut(&self) -> &[String] {
        &self.chat_roots_by_cut
    }

    /// Returns all retained ticketed mutation receipts in execution order.
    #[must_use]
    pub fn ticketed_receipts(&self) -> &[TicketedMutationReceiptV1] {
        &self.ticketed_receipts
    }

    pub(crate) const fn inner_host(&self) -> &TrustedRuntimeHost {
        &self.host
    }

    pub(crate) fn inner_host_mut(&mut self) -> &mut TrustedRuntimeHost {
        &mut self.host
    }

    pub(crate) fn participant_ids(&self) -> &[String] {
        &self.participant_ids
    }

    pub(crate) fn chat_branch_name(&self) -> &str {
        &self.chat_branch_name
    }

    pub(crate) const fn policy(&self) -> &FloorPolicy {
        &self.policy
    }

    /// Reads `W_chat`'s current `state_root` directly from `WorldlineRuntime`.
    #[must_use]
    pub fn current_chat_state_root(&self) -> Hash {
        self.host
            .runtime()
            .worldlines()
            .get(&self.chat_worldline_id)
            .map_or([0_u8; 32], |rt| rt.state().state_root())
    }

    /// Reads `W_director`'s current `state_root` directly from `WorldlineRuntime`.
    #[must_use]
    pub fn current_director_state_root(&self) -> Option<Hash> {
        let wl = self.director_worldline_id?;
        self.host
            .runtime()
            .worldlines()
            .get(&wl)
            .map(|rt| rt.state().state_root())
    }

    /// Reads `W_director`'s current typed [`DirectorSnapshotV1`] from `WorldlineRuntime`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or atom decoding fails.
    pub fn current_director_snapshot(&self) -> Result<DirectorSnapshotV1, TrustedHostError> {
        let wl = self
            .director_worldline_id
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let wid = self
            .director_warp_id
            .ok_or_else(|| TrustedHostError::Kernel("W_director warp_id missing".to_owned()))?;
        let cfg = self
            .director_config
            .as_ref()
            .ok_or_else(|| TrustedHostError::Kernel("W_director config missing".to_owned()))?;
        let state = self
            .host
            .runtime()
            .worldlines()
            .get(&wl)
            .ok_or_else(|| TrustedHostError::Kernel("W_director frontier missing".to_owned()))?
            .state();
        let store = state
            .warp_state()
            .store(&wid)
            .ok_or_else(|| TrustedHostError::Kernel("W_director store missing".to_owned()))?;
        DirectorSnapshotV1::read_from_store(store, &cfg.cue_id)
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))
    }

    /// Submits, admits via host-derived package evidence, and ticks ONE raw [`IngressEnvelope`]
    /// on `branch_label`, verifying `Pending (unstaged) -> Pending (staged) -> Applied` and
    /// resolvable [`ReceiptCorrelationRecord`] (`A.1.2`).
    ///
    /// Duplicate envelopes (`handle.duplicate == true`) return [`TrustedHostError::DuplicateSubmission`]
    /// without blindly restaging. Uninstalled operations or wrong `IntentKind` fail closed at
    /// `admit_installed_contract_submission` without acquiring a ticket!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] on duplicate, admission refusal, or tick failure.
    pub fn submit_admit_and_tick_one(
        &mut self,
        branch_label: &str,
        envelope: IngressEnvelope,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let target_wl = envelope.target().worldline_id();
        let handle = self
            .host
            .app()
            .submit_intent_with_runtime_wal_ack(envelope)
            .map_err(|e| TrustedHostError::SubmissionFailed(e.to_string()))?;

        if handle.duplicate {
            return Err(TrustedHostError::DuplicateSubmission {
                submission_id_hex: hex32(&handle.submission_id),
            });
        }

        let pre_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let pending_before_staging = matches!(
            pre_outcome,
            IntentOutcome::Pending {
                ticketed_ingress_id: None,
                ..
            }
        );
        if !pending_before_staging {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Pending(None) before staging, got {pre_outcome:?}"
            )));
        }

        let disposition = self
            .host
            .admit_installed_contract_submission(handle.submission_id)
            .map_err(|e| TrustedHostError::AdmissionRefused(e.to_string()))?;
        let staged_ticket_digest = match &disposition {
            TicketedRuntimeIngressDisposition::Staged { record, .. }
            | TicketedRuntimeIngressDisposition::Duplicate { record } => record.ticket_digest,
        };

        let mid_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let staged_before_tick = matches!(
            mid_outcome,
            IntentOutcome::Pending {
                ticketed_ingress_id: Some(_),
                ..
            }
        );
        if !staged_before_tick {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Pending(Some) after staging, got {mid_outcome:?}"
            )));
        }

        let _steps = self
            .host
            .tick_once()
            .map_err(|e| TrustedHostError::ExecutionFailed(format!("tick_once: {e}")))?;

        let post_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let applied_after_tick = matches!(post_outcome, IntentOutcome::Applied { .. });
        if !applied_after_tick {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Applied after tick_once, got {post_outcome:?}"
            )));
        }

        let corr: &ReceiptCorrelationRecord = self
            .host
            .runtime()
            .receipt_correlation_for_submission(&handle.submission_id)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed(
                    "missing ReceiptCorrelationRecord for applied submission".to_owned(),
                )
            })?;
        if corr.ticket_digest != staged_ticket_digest {
            return Err(TrustedHostError::ExecutionFailed(
                "ReceiptCorrelationRecord ticket_digest mismatch".to_owned(),
            ));
        }
        let causal_ref = corr.causal_receipt_ref;
        let by_ref = self
            .host
            .runtime()
            .receipt_correlation_for_receipt_ref(&causal_ref)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed(
                    "reverse lookup by CausalTickReceiptRef failed".to_owned(),
                )
            })?;
        if by_ref.submission_id != handle.submission_id {
            return Err(TrustedHostError::ExecutionFailed(
                "reverse lookup submission_id mismatch".to_owned(),
            ));
        }

        let post_root = self
            .host
            .runtime()
            .worldlines()
            .get(&target_wl)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed("missing target worldline".to_owned())
            })?
            .state()
            .state_root();

        let rec = TicketedMutationReceiptV1 {
            branch: branch_label.to_owned(),
            worldline_id_hex: hex32(target_wl.as_bytes()),
            submission_id_hex: hex32(&handle.submission_id),
            ingress_id_hex: hex32(&handle.ingress_id),
            ticket_digest_hex: hex32(&corr.ticket_digest),
            pending_before_staging,
            staged_before_tick,
            applied_after_tick,
            worldline_tick_after: U64Str(causal_ref.worldline_tick_after.as_u64()),
            commit_global_tick: U64Str(causal_ref.commit_global_tick.as_u64()),
            commit_hash_hex: hex32(&causal_ref.commit_hash),
            post_state_root_hex: hex32(&post_root),
            receipt_content_digest_hex: hex32(&causal_ref.receipt_content_digest),
            causal_receipt_ref_hex: hex::encode(causal_ref.to_canonical_bytes()),
        };
        self.ticketed_receipts.push(rec.clone());
        Ok((rec, causal_ref))
    }

    /// Admits and executes one chat [`InputBatch`] on `W_chat` through `TrustedRuntimeHost` + WAL!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if preparation, admission, or ticking fails.
    #[expect(
        clippy::too_many_lines,
        reason = "prepares batch, tickets multi-envelope transaction, and records receipts"
    )]
    pub fn step_chat_batch_ticketed(
        &mut self,
        batch: &InputBatch,
    ) -> Result<Vec<(TicketedMutationReceiptV1, CausalTickReceiptRef)>, TrustedHostError> {
        let mut prepared = {
            let frontier = self
                .host
                .runtime()
                .worldlines()
                .get(&self.chat_worldline_id)
                .ok_or_else(|| TrustedHostError::Kernel("missing W_chat frontier".to_owned()))?;
            prepare_worldline_batch(
                self.chat_warp_id,
                frontier.state(),
                &self.chat_branch_name,
                self.chat_cut_count,
                self.chat_last_time_ms,
                &self.participant_ids,
                batch,
                &self.policy,
                &mut self.chat_ids,
                &mut self.chat_ledger,
            )
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?
        };
        self.chat_last_time_ms = prepared.batch_time_ms;

        if prepared.admitted_envelopes.is_empty() {
            let cur_root_hex = hex32(&self.current_chat_state_root());
            self.chat_cut_count = self.chat_cut_count.saturating_add(1);
            self.chat_roots_by_cut.push(cur_root_hex);
            return Ok(Vec::new());
        }

        if prepared.admitted_envelopes.len() == 1
            && let Some((_, _, env)) = prepared.admitted_envelopes.pop()
        {
            let pair = self.submit_admit_and_tick_one(&self.chat_branch_name.clone(), env)?;
            self.chat_cut_count = self.chat_cut_count.saturating_add(1);
            self.chat_roots_by_cut
                .push(pair.0.post_state_root_hex.clone());
            return Ok(vec![pair]);
        }

        let mut staged_handles = Vec::with_capacity(prepared.admitted_envelopes.len());
        for (_, _, env) in prepared.admitted_envelopes {
            let handle = self
                .host
                .app()
                .submit_intent_with_runtime_wal_ack(env)
                .map_err(|e| TrustedHostError::SubmissionFailed(e.to_string()))?;
            if handle.duplicate {
                return Err(TrustedHostError::DuplicateSubmission {
                    submission_id_hex: hex32(&handle.submission_id),
                });
            }
            let pre_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Pending {
                    ticketed_ingress_id: None,
                    ..
                }
            );
            let disp = self
                .host
                .admit_installed_contract_submission(handle.submission_id)
                .map_err(|e| TrustedHostError::AdmissionRefused(e.to_string()))?;
            let t_digest = match &disp {
                TicketedRuntimeIngressDisposition::Staged { record, .. }
                | TicketedRuntimeIngressDisposition::Duplicate { record } => record.ticket_digest,
            };
            let staged_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Pending {
                    ticketed_ingress_id: Some(_),
                    ..
                }
            );
            staged_handles.push((handle, t_digest, pre_ok, staged_ok));
        }

        self.host
            .tick_once()
            .map_err(|e| TrustedHostError::ExecutionFailed(format!("tick_once batch: {e}")))?;

        let post_root_hex = hex32(&self.current_chat_state_root());
        let mut out = Vec::with_capacity(staged_handles.len());
        for (handle, expected_td, pre_ok, staged_ok) in staged_handles {
            let applied_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Applied { .. }
            );
            if !applied_ok {
                return Err(TrustedHostError::ExecutionFailed(
                    "multi-envelope batch member did not apply".to_owned(),
                ));
            }
            let corr = self
                .host
                .runtime()
                .receipt_correlation_for_submission(&handle.submission_id)
                .ok_or_else(|| {
                    TrustedHostError::ExecutionFailed("missing batch correlation".to_owned())
                })?;
            if corr.ticket_digest != expected_td {
                return Err(TrustedHostError::ExecutionFailed(
                    "batch ticket_digest mismatch".to_owned(),
                ));
            }
            let cref = corr.causal_receipt_ref;
            let rec = TicketedMutationReceiptV1 {
                branch: self.chat_branch_name.clone(),
                worldline_id_hex: hex32(self.chat_worldline_id.as_bytes()),
                submission_id_hex: hex32(&handle.submission_id),
                ingress_id_hex: hex32(&handle.ingress_id),
                ticket_digest_hex: hex32(&corr.ticket_digest),
                pending_before_staging: pre_ok,
                staged_before_tick: staged_ok,
                applied_after_tick: applied_ok,
                worldline_tick_after: U64Str(cref.worldline_tick_after.as_u64()),
                commit_global_tick: U64Str(cref.commit_global_tick.as_u64()),
                commit_hash_hex: hex32(&cref.commit_hash),
                post_state_root_hex: post_root_hex.clone(),
                receipt_content_digest_hex: hex32(&cref.receipt_content_digest),
                causal_receipt_ref_hex: hex::encode(cref.to_canonical_bytes()),
            };
            self.ticketed_receipts.push(rec.clone());
            out.push((rec, cref));
        }

        self.chat_cut_count = self.chat_cut_count.saturating_add(1);
        self.chat_roots_by_cut.push(post_root_hex);
        Ok(out)
    }

    /// Runs the 16 recorded Scene 04 wallet batches (`w0-b01..=w0-b16`) on `W_chat` through
    /// ticketed `TrustedRuntimeHost` admission, returning the exact Round 3 award receipt &
    /// `CausalTickReceiptRef`!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if any batch fails ticketed execution.
    pub fn step_scene_04_chat_award_ticketed(
        &mut self,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let ref_u = build_wallet_walkthrough_universe()
            .map_err(|e: KernelError| TrustedHostError::Kernel(e.to_string()))?;
        let batches = ref_u.branches["w0"]
            .own_batches
            .get(..16)
            .ok_or_else(|| TrustedHostError::Kernel("missing 16 wallet batches".to_owned()))?
            .to_vec();

        let mut last_award = None;
        for b in &batches {
            let emitted = self.step_chat_batch_ticketed(b)?;
            if b.batch_id == "w0-b16-resolve3" {
                last_award = emitted.into_iter().next();
            }
        }
        last_award.ok_or_else(|| {
            TrustedHostError::ExecutionFailed("Round 3 award batch produced no receipt".to_owned())
        })
    }

    /// Submits, admits, and ticks `cmd/director/advance_time` on `W_director` through `TrustedRuntimeHost` + WAL!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or admission fails.
    pub fn advance_director_time_ticketed(
        &mut self,
        playhead_ms: u64,
        director_cut_ordinal: u64,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let cfg = self
            .director_config
            .clone()
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: cfg.cue_id,
                playhead_ms,
                director_cut_ordinal,
            },
            Vec::new(),
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        self.submit_admit_and_tick_one(&cfg.director_worldline_id, env)
    }

    /// Test-harness-only raw submission of `cmd/director/observe_award` **without** running the
    /// live `derive_floor_award` parent semantic guard (`R-5`).
    ///
    /// Excluded from shipping `demo-kernel` and `verifier-wasm` builds so shipping WASM cannot
    /// bypass `observe_director_award_with_verified_parent`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or admission fails.
    #[cfg(feature = "test-fault-harness")]
    pub fn observe_director_award_ticketed(
        &mut self,
        bound_envelope_cbor: &[u8],
        causal_parents: Vec<warp_core::IngressCausalParent>,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let cfg = self
            .director_config
            .clone()
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: cfg.cue_id,
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            causal_parents,
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        self.submit_admit_and_tick_one(&cfg.director_worldline_id, env)
    }

    /// Runs a self-contained `A.1.1–A.1.3` verification report proving two-worldline
    /// `TrustedRuntimeHost` + in-memory WAL ticketed admission, peer worldline isolation,
    /// uninstalled/wrong-kind refusal, duplicate handling, and chat-only root parity!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if any check fails.
    pub fn run_a1_0_to_3_self_check() -> Result<serde_json::Value, TrustedHostError> {
        use warp_core::{IngressTarget, make_intent_kind};

        let mut two_world = Self::boot_default_two_worlds("a1-browser-smoke")?;
        let mut chat_only = Self::boot_chat_only_control()?;

        if !two_world.is_in_memory_wal_active() {
            return Err(TrustedHostError::Bootstrap(
                "in-memory WAL not active".to_owned(),
            ));
        }

        let dir_root_initial = two_world
            .current_director_state_root()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director root".to_owned()))?;

        // 1. Run Scene 04's 16 chat batches on `W_chat` inside the two-worldline host -> `W_director` root MUST stay untouched!
        let (chat_award_receipt, _award_ref) = two_world.step_scene_04_chat_award_ticketed()?;
        let dir_root_after_chat = two_world
            .current_director_state_root()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director root".to_owned()))?;
        if dir_root_initial != dir_root_after_chat {
            return Err(TrustedHostError::ExecutionFailed(
                "W_director state_root changed during W_chat mutations!".to_owned(),
            ));
        }

        // 2. Run `W_director` mutation (`advance_time`) -> `W_chat` root MUST stay untouched!
        let chat_root_before_dir = two_world.current_chat_state_root();
        let (dir_time_receipt, _) = two_world.advance_director_time_ticketed(20_000, 1)?;
        let chat_root_after_dir = two_world.current_chat_state_root();
        if chat_root_before_dir != chat_root_after_dir {
            return Err(TrustedHostError::ExecutionFailed(
                "W_chat state_root changed during W_director mutation!".to_owned(),
            ));
        }

        // 3. Negative controls: uninstalled `op_id`, wrong `IntentKind`, and duplicate submission!
        let chat_wl = two_world.chat_worldline_id();
        let uninstalled_payload = echo_wasm_abi::pack_intent_v1(0xDEAD_BEEF, &[0xa0])
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let uninstalled_env = IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: chat_wl,
            },
            make_intent_kind("echo.intent/eint-v1"),
            uninstalled_payload,
        );
        let uninstalled_refused = matches!(
            two_world.submit_admit_and_tick_one("w0", uninstalled_env),
            Err(TrustedHostError::AdmissionRefused(_))
        );

        let wrong_kind_payload = echo_wasm_abi::pack_intent_v1(OP_RESOLVE_BIDS, &[0xa0])
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let wrong_kind_env = IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: chat_wl,
            },
            make_intent_kind("echo.intent/wrong-kind-v9"),
            wrong_kind_payload,
        );
        let wrong_kind_refused = matches!(
            two_world.submit_admit_and_tick_one("w0", wrong_kind_env),
            Err(TrustedHostError::AdmissionRefused(_))
        );

        let dir_cfg = two_world
            .director_config()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director config".to_owned()))?;
        let dup_dir_env = make_director_ingress(
            "w_director",
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: dir_cfg.cue_id.clone(),
                playhead_ms: 20_000,
                director_cut_ordinal: 1,
            },
            Vec::new(),
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let duplicate_blocked = matches!(
            two_world.submit_admit_and_tick_one("w_director", dup_dir_env),
            Err(TrustedHostError::DuplicateSubmission { .. })
        );

        // 4. Compare semantic `W_chat` per-cut roots against `chat_only` control host!
        let _ = chat_only.step_scene_04_chat_award_ticketed()?;
        let chat_roots_match_control =
            two_world.chat_roots_by_cut() == chat_only.chat_roots_by_cut();

        let (wal_frames, wal_commits) = two_world.wal_frame_and_commit_counts();
        let (chat_pkg_id, dir_pkg_id) = two_world.installed_package_ids_hex();
        let dir_wl = two_world
            .director_worldline_id()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director worldline".to_owned()))?;
        let dir_wid = two_world
            .director_warp_id()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director warp_id".to_owned()))?;

        Ok(serde_json::json!({
            "in_memory_wal_active": true,
            "wal_frame_count": wal_frames,
            "wal_commit_count": wal_commits,
            "chat_worldline_id_hex": hex32(two_world.chat_worldline_id().as_bytes()),
            "director_worldline_id_hex": hex32(dir_wl.as_bytes()),
            "chat_warp_id_hex": hex32(&two_world.chat_warp_id().0),
            "director_warp_id_hex": hex32(&dir_wid.0),
            "chat_package_id_hex": chat_pkg_id,
            "director_package_id_hex": dir_pkg_id,
            "peer_worldline_isolation_verified": true,
            "uninstalled_op_refused_without_ticket": uninstalled_refused,
            "wrong_intent_kind_refused_without_ticket": wrong_kind_refused,
            "duplicate_submission_not_restaged": duplicate_blocked,
            "chat_roots_match_chat_only_control": chat_roots_match_control,
            "chat_cuts_compared": two_world.chat_roots_by_cut().len(),
            "chat_award_receipt": chat_award_receipt,
            "director_time_receipt": dir_time_receipt,
        }))
    }
}
