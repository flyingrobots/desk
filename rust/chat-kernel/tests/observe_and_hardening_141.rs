#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

//! RED-to-GREEN regression tests for `flyingrobots/desk#141` (Gate A.1 `F-10` / `F-11`).

use desk_chat_kernel::bootstrap::{
    ParticipantSeed, bootstrap_room_engine, default_room_participants,
};
use desk_chat_kernel::cbor_atoms::ParticipantRole;
use desk_chat_kernel::policy::FloorPolicy;
use desk_chat_kernel::portable_bundle::{
    MAX_BUNDLE_WAL_COMMITS, MAX_BUNDLE_WAL_FRAMES, PortableBundleError,
    PresentationEvidenceBundleV1,
};

#[cfg(feature = "demo-kernel")]
mod observe_tests {
    use desk_chat_kernel::ids::worldline_bytes;
    use desk_chat_kernel::kernel::GroupChatKernel;
    use desk_chat_kernel::protocol::{
        APP_OP_SEEK_CUT, CutQueryVars, QUERY_CHAT_DECISION, QUERY_CHAT_FOOTPRINTS,
        QUERY_CHAT_GRAPH, QUERY_CHAT_RAW_LEDGER, QUERY_CHAT_ROOM, SeekCutRequest, pack_eint_bytes,
    };
    use echo_wasm_abi::kernel_port::{
        KernelPort, ObservationAt, ObservationCoordinate, ObservationFrame, ObservationPayload,
        ObservationProjection, ObservationRequest, ReadingWitnessRef, WorldlineId, WorldlineTick,
        error_codes,
    };

    fn query_payload_json(payload: &ObservationPayload) -> serde_json::Value {
        match payload {
            ObservationPayload::QueryBytes { data } => serde_json::from_slice(data).unwrap(),
            other => {
                assert!(
                    matches!(other, ObservationPayload::QueryBytes { .. }),
                    "expected QueryBytes payload, got {other:?}"
                );
                serde_json::Value::Null
            }
        }
    }

    fn seek_kernel(kernel: &mut GroupChatKernel, worldline_id: &str, cut_index: usize) {
        let seek_bytes = pack_eint_bytes(
            APP_OP_SEEK_CUT,
            &SeekCutRequest {
                worldline_id: worldline_id.to_owned(),
                cut_index,
            },
        )
        .unwrap();
        kernel.dispatch_intent(&seek_bytes).unwrap();
    }

    #[test]
    fn observe_rejects_unknown_worldline_with_invalid_worldline() {
        // Oracle: flyingrobots/desk#141 §6 AC 1 (F-11a) — unregistered WorldlineId must fail with
        // INVALID_WORLDLINE instead of falling back to active_u.cursor.0.
        let kernel = GroupChatKernel::with_scenario("wallet").unwrap();

        for unknown_wl in [
            WorldlineId::from_bytes(worldline_bytes("w999")),
            WorldlineId::from_bytes([0xAB; 32]),
        ] {
            let head_req = ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: unknown_wl,
                    at: ObservationAt::Frontier,
                },
                ObservationFrame::CommitBoundary,
                ObservationProjection::Head,
            )
            .unwrap();
            let head_err = kernel
                .observe(head_req)
                .expect_err("Head observe on unregistered worldline must fail closed");
            assert_eq!(
                head_err.code,
                error_codes::INVALID_WORLDLINE,
                "Head observe returned wrong error code: {head_err:?}"
            );

            let query_req = ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: unknown_wl,
                    at: ObservationAt::Frontier,
                },
                ObservationFrame::QueryView,
                ObservationProjection::Query {
                    query_id: QUERY_CHAT_ROOM,
                    vars_bytes: Vec::new(),
                },
            )
            .unwrap();
            let query_err = kernel
                .observe(query_req)
                .expect_err("Query observe on unregistered worldline must fail closed");
            assert_eq!(
                query_err.code,
                error_codes::INVALID_WORLDLINE,
                "Query observe returned wrong error code: {query_err:?}"
            );
        }
    }

    #[test]
    fn observe_tick_zero_with_empty_cut_query_vars_binds_to_genesis_not_cursor() {
        // Oracle: flyingrobots/desk#141 §6 AC 2 & §8 (F-11b) — ObservationAt::Tick(0) with empty
        // CutQueryVars while cursor == ("w0", 20) must return tick 0's genesis payload & witness.
        let mut kernel = GroupChatKernel::with_scenario("wallet").unwrap();
        seek_kernel(&mut kernel, "w0", 20);
        let w0 = WorldlineId::from_bytes(worldline_bytes("w0"));

        for empty_vars in [Vec::new(), b"{}".to_vec()] {
            let req = ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0,
                    at: ObservationAt::Tick {
                        worldline_tick: WorldlineTick(0),
                    },
                },
                ObservationFrame::QueryView,
                ObservationProjection::Query {
                    query_id: QUERY_CHAT_ROOM,
                    vars_bytes: empty_vars,
                },
            )
            .unwrap();
            let artifact = kernel.observe(req).unwrap();
            assert_eq!(artifact.resolved.resolved_worldline_tick, WorldlineTick(0));
            assert!(
                matches!(
                    artifact.reading.witness_refs.as_slice(),
                    [ReadingWitnessRef::EmptyFrontier { .. }]
                ),
                "tick 0 observation must carry EmptyFrontier witness"
            );
            let room = query_payload_json(&artifact.payload);
            assert_eq!(room["worldline_id"], "w0");
            assert_eq!(
                room["cut_index"], 0,
                "QUERY_CHAT_ROOM payload leaked cursor cut instead of binding to Tick(0)"
            );
            assert_eq!(
                room["transcript"]["messages"].as_array().unwrap().len(),
                0,
                "genesis tick 0 must have zero transcript messages"
            );
            assert_eq!(
                room["state_root_hex"].as_str().unwrap(),
                hex::encode(&artifact.resolved.state_root),
                "payload state_root_hex must match resolved observation envelope"
            );
        }

        // Verify sibling cut-scoped queries also bind to Tick(0) when vars_bytes is empty.
        for query_id in [
            QUERY_CHAT_DECISION,
            QUERY_CHAT_GRAPH,
            QUERY_CHAT_FOOTPRINTS,
            QUERY_CHAT_RAW_LEDGER,
        ] {
            let req = ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0,
                    at: ObservationAt::Tick {
                        worldline_tick: WorldlineTick(0),
                    },
                },
                ObservationFrame::QueryView,
                ObservationProjection::Query {
                    query_id,
                    vars_bytes: Vec::new(),
                },
            )
            .unwrap();
            let artifact = kernel.observe(req).unwrap();
            let val = query_payload_json(&artifact.payload);
            match query_id {
                QUERY_CHAT_DECISION => assert_eq!(val["cut_index"], 0),
                QUERY_CHAT_GRAPH => assert_eq!(
                    val["room_state"]["contract"]["state_root_hex"]
                        .as_str()
                        .unwrap(),
                    hex::encode(&artifact.resolved.state_root)
                ),
                QUERY_CHAT_FOOTPRINTS => assert_eq!(val["cut_id"], "w0@c0"),
                QUERY_CHAT_RAW_LEDGER => assert_eq!(val["cut_index"], 0),
                other => assert_eq!(other, QUERY_CHAT_DECISION, "unexpected query_id"),
            }
        }
    }

    #[test]
    fn observe_rejects_conflicting_cut_query_vars_and_accepts_matching_frontier_vars() {
        // Oracle: flyingrobots/desk#141 §6 AC 2 & §8 (F-11b) — conflicting CutQueryVars fail closed;
        // explicit matching CutQueryVars on frontier observations (transport.js) continue to succeed.
        let mut kernel = GroupChatKernel::with_scenario("wallet").unwrap();
        seek_kernel(&mut kernel, "w0", 20);
        let w0 = WorldlineId::from_bytes(worldline_bytes("w0"));

        let conflicting_cases: &[(ObservationAt, CutQueryVars, &str)] = &[
            (
                ObservationAt::Frontier,
                CutQueryVars {
                    worldline_id: Some("w1".to_owned()),
                    cut_index: Some(3),
                    focus_id: None,
                },
                "conflicting worldline_id + cut_index against w0 frontier",
            ),
            (
                ObservationAt::Frontier,
                CutQueryVars {
                    worldline_id: Some("w1".to_owned()),
                    cut_index: None,
                    focus_id: None,
                },
                "conflicting worldline_id only against w0 frontier",
            ),
            (
                ObservationAt::Frontier,
                CutQueryVars {
                    worldline_id: Some("w0".to_owned()),
                    cut_index: Some(3),
                    focus_id: None,
                },
                "conflicting cut_index against w0 frontier cut 20",
            ),
            (
                ObservationAt::Tick {
                    worldline_tick: WorldlineTick(0),
                },
                CutQueryVars {
                    worldline_id: None,
                    cut_index: Some(5),
                    focus_id: None,
                },
                "conflicting cut_index against Tick(0)",
            ),
        ];

        for (at, vars, label) in conflicting_cases {
            let vars_bytes = serde_json::to_vec(vars).unwrap();
            let req = ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0,
                    at: at.clone(),
                },
                ObservationFrame::QueryView,
                ObservationProjection::Query {
                    query_id: QUERY_CHAT_ROOM,
                    vars_bytes,
                },
            )
            .unwrap();
            let err = kernel
                .observe(req)
                .expect_err(&format!("{label} must fail closed"));
            assert_eq!(
                err.code,
                error_codes::INVALID_PAYLOAD,
                "{label} returned unexpected error code: {err:?}"
            );
        }

        // Positive control: explicit matching frontier CutQueryVars (exact transport.js pattern).
        let matching_vars = serde_json::to_vec(&CutQueryVars {
            worldline_id: Some("w0".to_owned()),
            cut_index: Some(20),
            focus_id: None,
        })
        .unwrap();
        let ok_req = ObservationRequest::builtin_one_shot(
            ObservationCoordinate {
                worldline_id: w0,
                at: ObservationAt::Frontier,
            },
            ObservationFrame::QueryView,
            ObservationProjection::Query {
                query_id: QUERY_CHAT_ROOM,
                vars_bytes: matching_vars,
            },
        )
        .unwrap();
        let artifact = kernel.observe(ok_req).unwrap();
        let room = query_payload_json(&artifact.payload);
        assert_eq!(room["worldline_id"], "w0");
        assert_eq!(room["cut_index"], 20);
    }
}

#[test]
fn bootstrap_rejects_duplicate_participant_seed_ids() {
    // Oracle: flyingrobots/desk#141 §6 AC 3 & §8 (F-10) — duplicate ParticipantSeed IDs fail closed.
    let mut participants = default_room_participants();
    participants.push(ParticipantSeed {
        participant_id: "agy".to_owned(),
        display_name: "Agy Shadow".to_owned(),
        role: ParticipantRole::Agent,
        seat: 9,
        config_rev: "agy@dup".to_owned(),
    });

    let err = bootstrap_room_engine(
        "dup-room",
        "Duplicate Participant Room",
        &participants,
        &FloorPolicy::default(),
    )
    .err()
    .expect("bootstrap_room_engine must reject duplicate participant_id");
    assert!(
        err.to_string().contains("agy"),
        "error should name duplicate participant_id 'agy', got: {err}"
    );
}

#[test]
fn cbor_bundle_rejects_oversized_headers_and_collection_caps_before_preallocation() {
    // Oracle: flyingrobots/desk#141 §2 & §8 (F-10) — oversized CBOR array/map/string length headers
    // inside the 4 MiB outer bundle limit reject cleanly without excessive pre-allocation.
    let adversarial_headers: &[(&str, Vec<u8>)] = &[
        (
            "u64::MAX array header (9 bytes)",
            vec![0x9b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
        ),
        (
            "4 GiB-element array header (9 bytes)",
            vec![0x9b, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            "10M-element array header (5 bytes)",
            vec![0x9a, 0x00, 0x98, 0x96, 0x80],
        ),
        (
            "10M-entry map header (5 bytes)",
            vec![0xba, 0x00, 0x98, 0x96, 0x80],
        ),
        (
            "10M-byte byte-string header (5 bytes)",
            vec![0x5a, 0x00, 0x98, 0x96, 0x80],
        ),
        (
            "10M-byte text-string header (5 bytes)",
            vec![0x7a, 0x00, 0x98, 0x96, 0x80],
        ),
        (
            "64-level nested single-element arrays (65 bytes)",
            [vec![0x81; 64], vec![0x00]].concat(),
        ),
    ];

    for (label, bytes) in adversarial_headers {
        let err = PresentationEvidenceBundleV1::from_canonical_cbor(bytes)
            .expect_err(&format!("{label} must reject cleanly"));
        assert!(
            matches!(
                err,
                PortableBundleError::CanonicalCodec(_)
                    | PortableBundleError::CollectionExceedsCap { .. }
            ),
            "{label} returned unexpected error: {err:?}"
        );
    }

    // Valid CBOR map inside the 4 MiB cap whose `wal_frames` array exceeds MAX_BUNDLE_WAL_FRAMES:
    // must fail with CollectionExceedsCap before serde/CanonicalValue allocation!
    let over_frames = MAX_BUNDLE_WAL_FRAMES + 1;
    let mut wal_frames_map = Vec::with_capacity(over_frames + 32);
    wal_frames_map.push(0xa1); // map(1)
    wal_frames_map.push(0x6a); // text(10)
    wal_frames_map.extend_from_slice(b"wal_frames");
    wal_frames_map.push(0x99); // array(u16)
    wal_frames_map.extend_from_slice(&u16::try_from(over_frames).unwrap().to_be_bytes());
    wal_frames_map.resize(wal_frames_map.len() + over_frames, 0x00);

    let frames_err = PresentationEvidenceBundleV1::from_canonical_cbor(&wal_frames_map)
        .expect_err("oversized wal_frames array must fail with CollectionExceedsCap");
    assert_eq!(
        frames_err,
        PortableBundleError::CollectionExceedsCap {
            field: "wal_frames",
            actual: over_frames,
            limit: MAX_BUNDLE_WAL_FRAMES,
        }
    );

    // Same check for `wal_commits` exceeding MAX_BUNDLE_WAL_COMMITS:
    let over_commits = MAX_BUNDLE_WAL_COMMITS + 1;
    let mut wal_commits_map = Vec::with_capacity(over_commits + 32);
    wal_commits_map.push(0xa1); // map(1)
    wal_commits_map.push(0x6b); // text(11)
    wal_commits_map.extend_from_slice(b"wal_commits");
    wal_commits_map.push(0x99); // array(u16)
    wal_commits_map.extend_from_slice(&u16::try_from(over_commits).unwrap().to_be_bytes());
    wal_commits_map.resize(wal_commits_map.len() + over_commits, 0x00);

    let commits_err = PresentationEvidenceBundleV1::from_canonical_cbor(&wal_commits_map)
        .expect_err("oversized wal_commits array must fail with CollectionExceedsCap");
    assert_eq!(
        commits_err,
        PortableBundleError::CollectionExceedsCap {
            field: "wal_commits",
            actual: over_commits,
            limit: MAX_BUNDLE_WAL_COMMITS,
        }
    );
}
