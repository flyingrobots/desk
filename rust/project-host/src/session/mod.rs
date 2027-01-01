//! Authoritative Echo worldline host session enforcing `Unopened | Ready | Refused` fail-closed
//! lifecycle semantics, WAL corruption invalidation (`F-5`), pre-open denial (`F-9`), and
//! exclusive writer-head ownership (`F-6`).

mod commit;
mod guard;

use std::fs;
use std::path::PathBuf;

use desk_project_warp::schema::{TY_PROJECT_ROOT, project_root_node_id, project_warp_id, ty_id};
use desk_project_warp::{
    AtomBytes, AtomQuery, AttachAgentRevisionRequest, Closure, ClosureCandidate, ClosureDecision,
    ClosureQuery, EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery, Edges, ProjectName,
    ProjectRootHeader, ReadScope,
};
use warp_core::causal_wal::{RecoveryTailPosture, WalRecoveryError, WalStoreError};
use warp_core::{
    GraphStore, Hash, InboxPolicy, IngressEnvelope, IngressTarget, NodeId, NodeRecord,
    PlaybackMode, TrustedRuntimeHost, TrustedRuntimeHostError, TrustedRuntimeWalConfig,
    TrustedRuntimeWalError, WarpId, WorldlineId, WorldlineRuntime, WorldlineState, WriterHead,
    WriterHeadKey, make_head_id, make_intent_kind,
};

use crate::contract::{
    EINT_INTENT_KIND_LABEL, OP_ATTACH_AGENT_REVISION, build_fresh_host_engine,
    project_contract_package,
};
use crate::error::{HostError, HostRefusal};
use crate::projection::{
    CommittedEchoAttachment, ProjectLifecycleState, ProjectProjection, VerifiedHead,
    materialize_projection, refusal,
};

use self::commit::{CommitFailure, execute_echo_commit, prepare_agent_revision_vars};

/// Subdirectory inside a Desk project root holding Echo's authoritative filesystem WAL.
pub const ECHO_WAL_DIR_NAME: &str = ".echo-warp-wal";

struct ReadySession {
    epoch: blake3::Hash,
    host: TrustedRuntimeHost,
    genesis_state_root: Hash,
    head: VerifiedHead,
    cached_projection: ProjectProjection,
}

enum ActiveState {
    Unopened,
    Ready(Box<ReadySession>),
    Refused(HostRefusal),
}

/// Echo-backed Desk Project host session owning a single project's authoritative Echo worldline
/// and filesystem WAL writer-head lease.
pub struct ProjectHostSession {
    root: PathBuf,
    project: ProjectName,
    warp_id: WarpId,
    worldline_id: WorldlineId,
    root_node_id: NodeId,
    writer_head_key: WriterHeadKey,
    state: ActiveState,
    verified_tick: u64,
}

impl ProjectHostSession {
    /// Constructs a new unopened session for `root` and `project`.
    ///
    /// Does not touch the filesystem or acquire Echo's WAL writer lease until [`Self::open`] is
    /// called. Any read or write before [`Self::open`] completes fails closed with
    /// [`HostError::NotReady`].
    #[must_use]
    pub fn new(root: PathBuf, project: ProjectName) -> Self {
        let warp_id = project_warp_id(&project);
        let worldline_id = WorldlineId::from_bytes(warp_id.0);
        let root_node_id = project_root_node_id(&project);
        let writer_head_key = WriterHeadKey {
            worldline_id,
            head_id: make_head_id("default"),
        };
        Self {
            root,
            project,
            warp_id,
            worldline_id,
            root_node_id,
            writer_head_key,
            state: ActiveState::Unopened,
            verified_tick: 0,
        }
    }

    /// Returns the current explicit lifecycle state (`Unopened | Ready | Refused`).
    #[must_use]
    pub fn lifecycle_state(&self) -> ProjectLifecycleState {
        match &self.state {
            ActiveState::Unopened => ProjectLifecycleState::Unopened,
            ActiveState::Ready(ready) => ProjectLifecycleState::Ready(ready.head.clone()),
            ActiveState::Refused(err) => ProjectLifecycleState::Refused(err.clone()),
        }
    }

    /// Opens and verifies the project's authoritative Echo filesystem WAL.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::WriterHeadBusy`] if another writer holds the Echo WAL lease,
    /// [`HostError::Refused`] if Echo WAL/provenance verification fails, or [`HostError::Io`] on
    /// directory creation errors.
    pub fn open(&mut self) -> Result<VerifiedHead, HostError> {
        match &self.state {
            ActiveState::Ready(_) => self.verify(),
            ActiveState::Refused(err) => Err(HostError::Refused(err.clone())),
            ActiveState::Unopened => self.open_fresh_from_wal(),
        }
    }

    /// Re-verifies Echo's on-disk WAL and provenance history against the live `WorldlineState`.
    ///
    /// Detecting corruption transitions immediately to `Refused`, drops the live host and all
    /// cached projection state, and rejects subsequent reads and writes (`F-5`).
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`] if `Unopened`, or [`HostError::Refused`] if already
    /// refused or verification detects corruption.
    pub fn verify(&mut self) -> Result<VerifiedHead, HostError> {
        let (host_ref, genesis_root, epoch) = match &self.state {
            ActiveState::Unopened => return Err(HostError::NotReady),
            ActiveState::Refused(err) => return Err(HostError::Refused(err.clone())),
            ActiveState::Ready(ready) => (&ready.host, ready.genesis_state_root, ready.epoch),
        };

        let wal_dir = self.root.join(ECHO_WAL_DIR_NAME);
        if guard::epoch(&wal_dir) != Ok(epoch) {
            return Err(self.transition_to_refused(refusal(
                "WalEpochChanged",
                "writer epoch ledger changed during session",
            )));
        }
        if let Err(err) = verify_wal_against_live_host(host_ref, self.worldline_id) {
            return Err(self.transition_to_refused(err));
        }
        let projection = match materialize_projection(
            host_ref,
            &self.project,
            self.warp_id,
            self.worldline_id,
            self.root_node_id,
            genesis_root,
        ) {
            Ok(proj) => proj,
            Err(err) => return Err(self.transition_to_refused(err)),
        };

        if let Err(err) = guard::check_and_advance(&wal_dir, &projection, self.verified_tick) {
            return Err(self.transition_to_refused(err));
        }
        let head = projection.head.clone();
        self.verified_tick = head.worldline_tick;
        if let ActiveState::Ready(ready) = &mut self.state {
            ready.head = head.clone();
            ready.cached_projection = projection;
        }
        Ok(head)
    }

    /// Explicitly attempts verified recovery from `Refused` (or `Unopened`) by reopening and
    /// cryptographically verifying Echo's on-disk WAL from scratch.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::Refused`] if Echo's WAL remains corrupted, or
    /// [`HostError::WriterHeadBusy`] if another writer holds the lease.
    pub fn recover(&mut self) -> Result<VerifiedHead, HostError> {
        if matches!(self.state, ActiveState::Ready(_)) {
            return self.verify();
        }
        self.open_fresh_from_wal()
    }

    /// Closes the session, drops cached state, and releases Echo's filesystem WAL writer lease.
    pub fn close(&mut self) {
        if matches!(self.state, ActiveState::Ready(_)) {
            self.state = ActiveState::Unopened;
        }
    }

    /// Commits a new agent-produced WARP attachment directly through Echo's `TrustedRuntimeHost`
    /// and filesystem WAL.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`] before open, [`HostError::Refused`] on refused/corrupted
    /// state, or [`HostError::InvalidInput`] for caller validation errors (leaving a healthy
    /// session `Ready`).
    pub fn attach_agent_revision(
        &mut self,
        request: AttachAgentRevisionRequest,
    ) -> Result<CommittedEchoAttachment, HostError> {
        let head_before = self.verify()?;
        let vars = {
            let store = self.live_graph_store()?;
            prepare_agent_revision_vars(store, self.warp_id, self.root_node_id, request)?
        };
        let vars_cbor = vars.encode_cbor()?;
        let eint_bytes = echo_wasm_abi::pack_intent_v1(OP_ATTACH_AGENT_REVISION, &vars_cbor)
            .map_err(|err| HostError::InvalidInput {
                detail: format!("pack_intent_v1 failed: {err}"),
            })?;
        let envelope = IngressEnvelope::local_intent(
            IngressTarget::ExactHead {
                key: self.writer_head_key,
            },
            make_intent_kind(EINT_INTENT_KIND_LABEL),
            eint_bytes,
        );

        let committed = {
            let ActiveState::Ready(ready) = &mut self.state else {
                return Err(self.transition_to_refused(refusal(
                    "InvalidLifecycle",
                    "host not ready during commit",
                )));
            };
            match execute_echo_commit(
                &mut ready.host,
                self.worldline_id,
                envelope,
                &vars,
                head_before.state_root,
            ) {
                Ok(result) => result,
                Err(CommitFailure::InvalidInput(detail)) => {
                    return Err(HostError::InvalidInput { detail });
                }
                Err(CommitFailure::Refusal(err)) => return Err(self.transition_to_refused(err)),
            }
        };

        let _ = self.verify()?;
        Ok(committed)
    }

    /// Reads the authoritative Echo projection (head, attachments, ticks) after verifying WAL
    /// integrity. Never returns an empty tick-0 view when `Unopened` or `Refused` (`F-9`, `F-5`).
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`] if `Unopened`, or [`HostError::Refused`] if refused or
    /// corruption is detected.
    pub fn projection(&mut self) -> Result<ProjectProjection, HostError> {
        let _ = self.verify()?;
        match &self.state {
            ActiveState::Ready(ready) => Ok(ready.cached_projection.clone()),
            ActiveState::Unopened => Err(HostError::NotReady),
            ActiveState::Refused(err) => Err(HostError::Refused(err.clone())),
        }
    }

    /// Executes an `echo.warp.atom@1.readAtom` read against Echo's verified `GraphStore`.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`], [`HostError::Refused`], or [`HostError::AtomLawpack`].
    pub fn read_atom(
        &mut self,
        scope: ReadScope,
        query: &AtomQuery,
    ) -> Result<AtomBytes, HostError> {
        let _ = self.verify()?;
        let store = self.live_graph_store()?;
        let mut view = EchoWarpAtomLawpackView::new(store, scope);
        Ok(view.read_atom(query)?)
    }

    /// Executes an `echo.warp@1.outgoingEdges` read against Echo's verified `GraphStore`.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`], [`HostError::Refused`], or [`HostError::Lawpack`].
    pub fn outgoing_edges(
        &mut self,
        scope: ReadScope,
        query: &EdgeQuery,
    ) -> Result<Edges, HostError> {
        let _ = self.verify()?;
        let store = self.live_graph_store()?;
        let mut view = EchoWarpLawpackView::new(store, scope);
        Ok(view.outgoing_edges(query)?)
    }

    /// Executes an `echo.warp@1.closure` read against Echo's verified `GraphStore`.
    ///
    /// # Errors
    ///
    /// Returns [`HostError::NotReady`], [`HostError::Refused`], or [`HostError::Lawpack`].
    pub fn closure<F>(
        &mut self,
        scope: ReadScope,
        query: &ClosureQuery,
        selector: F,
    ) -> Result<Closure, HostError>
    where
        F: FnMut(&ClosureCandidate) -> ClosureDecision,
    {
        let _ = self.verify()?;
        let store = self.live_graph_store()?;
        let mut view = EchoWarpLawpackView::new(store, scope);
        Ok(view.closure(query, selector)?)
    }

    fn open_fresh_from_wal(&mut self) -> Result<VerifiedHead, HostError> {
        let wal_dir = self.root.join(ECHO_WAL_DIR_NAME);
        fs::create_dir_all(&wal_dir).map_err(|err| HostError::Io {
            stage: "create_wal_dir",
            detail: err.to_string(),
        })?;

        guard::preflight(&wal_dir, self.verified_tick)
            .map_err(|err| self.transition_to_refused(err))?;
        let (mut host, genesis_state_root) = self.build_genesis_host()?;

        if let Err(err) = host.enable_runtime_wal(TrustedRuntimeWalConfig::filesystem(&wal_dir)) {
            if is_writer_lease_busy(&err) {
                return Err(HostError::WriterHeadBusy {
                    detail: err.to_string(),
                });
            }
            return Err(self.transition_to_refused(refusal("WalOpenRefused", err.to_string())));
        }

        if let Err(err) = verify_wal_against_live_host(&host, self.worldline_id) {
            return Err(self.transition_to_refused(err));
        }

        let projection = match materialize_projection(
            &host,
            &self.project,
            self.warp_id,
            self.worldline_id,
            self.root_node_id,
            genesis_state_root,
        ) {
            Ok(proj) => proj,
            Err(err) => return Err(self.transition_to_refused(err)),
        };

        let epoch = guard::epoch(&wal_dir).map_err(|err| self.transition_to_refused(err))?;
        guard::check_and_advance(&wal_dir, &projection, self.verified_tick)
            .map_err(|err| self.transition_to_refused(err))?;
        let head = projection.head.clone();
        self.verified_tick = head.worldline_tick;
        self.state = ActiveState::Ready(Box::new(ReadySession {
            epoch,
            host,
            genesis_state_root,
            head: head.clone(),
            cached_projection: projection,
        }));
        Ok(head)
    }

    fn build_genesis_host(&self) -> Result<(TrustedRuntimeHost, Hash), HostError> {
        let mut store = GraphStore::new(self.warp_id);
        store.insert_node(
            self.root_node_id,
            NodeRecord {
                ty: ty_id(TY_PROJECT_ROOT),
            },
        );
        let root_header = ProjectRootHeader {
            project: self.project.clone(),
        };
        store.set_node_attachment(self.root_node_id, Some(root_header.to_attachment()?));

        let genesis_state =
            WorldlineState::from_root_store(store, self.root_node_id).map_err(|err| {
                HostError::Io {
                    stage: "WorldlineState::from_root_store",
                    detail: err.to_string(),
                }
            })?;
        let genesis_state_root = genesis_state.state_root();

        let mut runtime = WorldlineRuntime::new();
        runtime
            .register_worldline(self.worldline_id, genesis_state)
            .map_err(|err| HostError::Io {
                stage: "register_worldline",
                detail: err.to_string(),
            })?;
        runtime
            .register_writer_head(WriterHead::with_routing(
                self.writer_head_key,
                PlaybackMode::Play,
                InboxPolicy::AcceptAll,
                None,
                true,
            ))
            .map_err(|err| HostError::Io {
                stage: "register_writer_head",
                detail: err.to_string(),
            })?;

        let mut host =
            TrustedRuntimeHost::new(runtime, build_fresh_host_engine()).map_err(|err| {
                HostError::Io {
                    stage: "TrustedRuntimeHost::new",
                    detail: err.to_string(),
                }
            })?;
        host.register_contract_package(project_contract_package())
            .map_err(|err| HostError::Io {
                stage: "register_contract_package",
                detail: err.to_string(),
            })?;

        Ok((host, genesis_state_root))
    }

    fn live_graph_store(&self) -> Result<&GraphStore, HostError> {
        match &self.state {
            ActiveState::Unopened => Err(HostError::NotReady),
            ActiveState::Refused(err) => Err(HostError::Refused(err.clone())),
            ActiveState::Ready(ready) => ready
                .host
                .runtime()
                .worldlines()
                .get(&self.worldline_id)
                .and_then(|frontier| frontier.state().store(&self.warp_id))
                .ok_or_else(|| {
                    HostError::Refused(refusal(
                        "MissingWarpStore",
                        "project warp store missing from active runtime",
                    ))
                }),
        }
    }

    fn transition_to_refused(&mut self, err: HostRefusal) -> HostError {
        self.state = ActiveState::Refused(err.clone());
        HostError::Refused(err)
    }
}

fn is_writer_lease_busy(err: &TrustedRuntimeHostError) -> bool {
    matches!(
        err,
        TrustedRuntimeHostError::Wal(
            TrustedRuntimeWalError::Store(WalStoreError::WriterEpochLeaseUnavailable)
                | TrustedRuntimeWalError::Recovery(WalRecoveryError::Store(
                    WalStoreError::WriterEpochLeaseUnavailable
                ))
        )
    )
}

fn verify_wal_against_live_host(
    host: &TrustedRuntimeHost,
    worldline_id: WorldlineId,
) -> Result<(), HostRefusal> {
    let wal = host
        .runtime_wal()
        .ok_or_else(|| refusal("RuntimeWalUnavailable", "runtime WAL adapter is missing"))?;
    let recovery = wal
        .recover_read_only()
        .map_err(|err| refusal("WalCorruptionDetected", err.to_string()))?;

    if recovery.certificate.tail_posture != RecoveryTailPosture::Clean {
        return Err(refusal(
            "WalTailNotClean",
            format!(
                "unexpected WAL tail posture {:?}",
                recovery.certificate.tail_posture
            ),
        ));
    }
    if !recovery.missing_submission_envelopes.is_empty() {
        return Err(refusal(
            "MissingSubmissionEnvelopes",
            format!(
                "missing {} submission envelope(s)",
                recovery.missing_submission_envelopes.len()
            ),
        ));
    }
    if !recovery.missing_runtime_state_deltas.is_empty() {
        return Err(refusal(
            "MissingRuntimeStateDeltas",
            format!(
                "missing {} runtime state delta(s)",
                recovery.missing_runtime_state_deltas.len()
            ),
        ));
    }

    let frontier = host
        .runtime()
        .worldlines()
        .get(&worldline_id)
        .ok_or_else(|| refusal("MissingWorldline", "project worldline missing from runtime"))?;
    let matching_entries: Vec<_> = recovery
        .provenance_entries
        .iter()
        .filter(|entry| entry.worldline_id == worldline_id)
        .collect();
    let recovered_count = u64::try_from(matching_entries.len())
        .map_err(|_| refusal("TickOverflow", "provenance entry count exceeds u64"))?;
    if recovered_count != frontier.frontier_tick().as_u64() {
        return Err(refusal(
            "WalHistoryDiverged",
            format!(
                "WAL provenance count {recovered_count} != live frontier tick {}",
                frontier.frontier_tick().as_u64()
            ),
        ));
    }
    if let Some(last) = matching_entries.last()
        && last.expected.state_root != frontier.state().state_root()
    {
        return Err(refusal(
            "WalStateRootDiverged",
            "WAL tip state_root diverges from live worldline state_root",
        ));
    }
    Ok(())
}
