//! Canonical Desk name/path validation (`std-files` & `pure-tool-protocol`), media type
//! validation, canonical CBOR `-0` and malformed input rejection, and unambiguous read-only
//! projection metadata (`F-15`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test suite fails loudly"
)]

use desk_project_warp::atoms::{AttachmentMetadata, AttachmentOrigin};
use desk_project_warp::validation::{decode_strict_canonical_cbor, parse_non_negative_u64_strict};
use desk_project_warp::{ActorId, MediaType, ProjectName, ValidationError, VirtualPath};
use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};

#[test]
fn project_name_matches_pure_tool_protocol_tool_name_regex() {
    // Oracle: src/pure-tool-protocol.ts `TOOL_NAME = /^[a-z][a-z0-9-]{0,31}$/u`.
    for valid in [
        "a",
        "desk",
        "planning-2026",
        "a0123456789012345678901234567890",
    ] {
        assert_eq!(ProjectName::parse(valid).expect("valid").as_str(), valid);
    }
    for invalid in [
        "",
        "0_invalid.desk_name",
        "Desk",
        "-leading-hyphen",
        "has_underscore",
        "has.dot",
        "a01234567890123456789012345678901", // 33 bytes
        "space inside",
    ] {
        assert!(
            ProjectName::parse(invalid).is_err(),
            "expected invalid project name: {invalid:?}"
        );
    }
}

#[test]
fn virtual_path_matches_std_files_validator_including_c1_controls_and_dot_prefix_names() {
    // Oracle: rust/bin/std-files.rs `path()` validator + Baker Street F-12 / F-15.
    let exact_240 = "a".repeat(240);
    for valid in [
        "README.md",
        "notes/plan.ambyte",
        "..notes.txt",
        "dir/..hidden",
        exact_240.as_str(),
    ] {
        assert_eq!(VirtualPath::parse(valid).expect("valid").as_str(), valid);
    }

    let over_240 = "a".repeat(241);
    for invalid in [
        "",
        "/leading-slash.txt",
        "trailing-slash/",
        "double//slash.txt",
        ".",
        "..",
        "a/./b",
        "a/../b",
        "foo:bar.txt",
        "win\\path.txt",
        "nul\0byte.txt",
        "c0\x1fctrl.txt",
        "c1\u{0085}nel.txt",
        "c1\u{009f}apc.txt",
        over_240.as_str(),
    ] {
        assert!(
            VirtualPath::parse(invalid).is_err(),
            "expected invalid virtual path: {invalid:?}"
        );
    }
}

#[test]
fn media_type_validates_strict_rfc6838_and_preserves_accurate_types() {
    for valid in [
        "text/plain",
        "text/markdown",
        "application/json",
        "application/cbor",
        "application/vnd.desk.ambyte+text",
        "application/octet-stream",
    ] {
        assert_eq!(MediaType::parse(valid).expect("valid").as_str(), valid);
    }
    for invalid in [
        "",
        "text",
        "text/",
        "/plain",
        "TEXT/plain",
        "text/plain; charset=utf-8",
        "text/plain/extra",
        "text/bad space",
        "text/\x07bell",
    ] {
        assert!(
            MediaType::parse(invalid).is_err(),
            "expected invalid media type: {invalid:?}"
        );
    }
}

#[test]
fn canonical_cbor_and_integer_boundaries_reject_negative_zero_and_malformed_cbor() {
    // Oracle: edict.canonical-cbor/v1 + Baker Street F-15 (`-0` rejection).
    assert_eq!(parse_non_negative_u64_strict("0"), Ok(0));
    assert_eq!(parse_non_negative_u64_strict("4096"), Ok(4096));
    assert_eq!(
        parse_non_negative_u64_strict("-0"),
        Err(ValidationError::NegativeZeroRejected)
    );
    assert_eq!(
        parse_non_negative_u64_strict("-0.0"),
        Err(ValidationError::NegativeZeroRejected)
    );

    // CBOR float encodings of -0.0 (half, single, double precision) must all be rejected.
    let cbor_f16_neg_zero = [0xf9u8, 0x80, 0x00];
    let cbor_f32_neg_zero = [0xfau8, 0x80, 0x00, 0x00, 0x00];
    let cbor_f64_neg_zero = [0xfbu8, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    // Non-minimal integer encoding of 0 (`0x18 0x00` instead of `0x00`), trailing bytes, indefinite map.
    let non_minimal_zero = [0x18u8, 0x00];
    let trailing_bytes = [0x00u8, 0x00];
    let indefinite_map = [0xbfu8, 0xff];

    for bad in [
        cbor_f16_neg_zero.as_slice(),
        cbor_f32_neg_zero.as_slice(),
        cbor_f64_neg_zero.as_slice(),
        non_minimal_zero.as_slice(),
        trailing_bytes.as_slice(),
        indefinite_map.as_slice(),
        &[],
    ] {
        assert!(
            decode_strict_canonical_cbor(bad).is_err(),
            "expected canonical CBOR rejection for {bad:02x?}"
        );
    }

    // Valid canonical CBOR round-trips identically.
    let valid_val = CanonicalValueV1::Integer(42);
    let encoded = encode_canonical_cbor_v1(&valid_val).expect("encode");
    assert_eq!(decode_strict_canonical_cbor(&encoded), Ok(valid_val));
}

#[test]
fn attachment_metadata_canonical_cbor_never_emits_ambiguous_read_only_boolean() {
    // Oracle: Baker Street F-15 — no ambiguous `readOnly: false` inside read-only views.
    let meta = AttachmentMetadata {
        path: VirtualPath::parse("notes/spec.md").expect("path"),
        revision: 1,
        media_type: MediaType::parse("text/markdown").expect("media type"),
        origin: AttachmentOrigin::AgentProduced {
            author: ActorId::parse("codex").expect("actor"),
        },
        byte_length: 128,
        payload_digest: [0x11; 32],
        parent_node_id: None,
    };
    let bytes = meta.to_cbor_bytes().expect("encode metadata");
    let raw = decode_canonical_cbor_v1(&bytes).expect("decode raw cbor");
    let CanonicalValueV1::Map(entries) = raw else {
        panic!("expected canonical CBOR map");
    };
    assert!(
        !entries
            .iter()
            .any(|(k, _)| matches!(k, CanonicalValueV1::Text(name) if name == "readOnly" || name == "read_only")),
        "metadata must use explicit origin enum and never carry an ambiguous readOnly flag"
    );
    let round_trip = AttachmentMetadata::from_cbor_bytes(&bytes).expect("decode metadata");
    assert_eq!(round_trip, meta);
}
