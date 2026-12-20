//! Pinned contract schemas, registries, and `InstalledContractPackage` definitions.

use echo_registry_api::{
    ArgDef, ContractArtifactVerificationPolicy, ObjectDef, OpDef, OpKind, RegistryInfo,
    RegistryProvider,
};
use warp_core::{
    ConflictPolicy, ContractMutationHandler, ContractPackageIdentity, Engine, EngineBuilder,
    GraphStore, InstalledContractPackage, NodeId, NodeRecord, PatternGraph, RewriteRule,
    RuleExecutor, SchedulerKind, make_node_id, make_type_id,
};

use crate::award_law::CONTRACT_CMD_RESOLVE_BIDS;
use crate::director::{
    OP_DIRECTOR_ADVANCE_TIME, OP_DIRECTOR_OBSERVE_AWARD, execute_advance_time,
    execute_observe_award, footprint_advance_time, footprint_observe_award, matches_advance_time,
    matches_observe_award,
};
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

pub(super) fn empty_host_engine() -> Engine {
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
