//! Contract tests for `VirtualPath` validation aligned with `rust/bin/std-files.rs`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests fail loudly on assertion errors"
)]

use desk_host_confinement::{MAX_VIRTUAL_PATH_BYTES, VirtualPath, VirtualPathError};

#[test]
fn accepts_single_segment_and_nested_relative_paths() {
    // Oracle: rust/bin/std-files.rs path() accepts relative '/'-separated segments.
    let single = VirtualPath::parse("notes.txt").expect("single segment should parse");
    assert_eq!(single.as_str(), "notes.txt");
    assert_eq!(single.segments().collect::<Vec<_>>(), vec!["notes.txt"]);

    let nested = VirtualPath::parse("src/host/confinement.rs").expect("nested path should parse");
    assert_eq!(nested.as_str(), "src/host/confinement.rs");
    assert_eq!(
        nested.segments().collect::<Vec<_>>(),
        vec!["src", "host", "confinement.rs"]
    );
}

#[test]
fn accepts_double_dot_prefixed_filenames_like_dotdot_notes() {
    // Oracle: F-12 / rust/bin/std-files.rs rejects only exact "." and ".." segments.
    for valid in [
        "..notes.txt",
        "dir/..notes.txt",
        "a..b/c..d.txt",
        ".gitignore",
        "...",
    ] {
        let result = VirtualPath::parse(valid);
        assert!(result.is_ok(), "expected {valid:?} to parse: {result:?}");
        assert_eq!(result.expect("validated above").as_str(), valid);
    }
}

#[test]
fn accepts_exact_240_byte_path() {
    // Oracle: MAX_VIRTUAL_PATH_BYTES == 240 from rust/bin/std-files.rs.
    let exact = "a".repeat(MAX_VIRTUAL_PATH_BYTES);
    let parsed = VirtualPath::parse(&exact).expect("240-byte path should be accepted");
    assert_eq!(parsed.as_str().len(), MAX_VIRTUAL_PATH_BYTES);
}

#[test]
fn rejects_empty_path() {
    assert_eq!(VirtualPath::parse(""), Err(VirtualPathError::Empty));
}

#[test]
fn rejects_paths_exceeding_240_bytes() {
    let over_ascii = "a".repeat(MAX_VIRTUAL_PATH_BYTES + 1);
    assert_eq!(
        VirtualPath::parse(&over_ascii),
        Err(VirtualPathError::TooLong {
            len: MAX_VIRTUAL_PATH_BYTES + 1,
            max: MAX_VIRTUAL_PATH_BYTES,
        })
    );

    // Multi-byte UTF-8: 121 copies of 'é' (2 bytes each) = 242 UTF-8 bytes > 240.
    let over_utf8 = "é".repeat(121);
    assert_eq!(
        VirtualPath::parse(&over_utf8),
        Err(VirtualPathError::TooLong {
            len: 242,
            max: MAX_VIRTUAL_PATH_BYTES,
        })
    );
}

#[test]
fn rejects_dot_and_dotdot_traversal_segments() {
    for invalid in [".", "..", "./a", "a/.", "a/./b", "../a", "a/..", "a/../b"] {
        assert_eq!(
            VirtualPath::parse(invalid),
            Err(VirtualPathError::RelativeTraversalSegment),
            "expected traversal segment rejection for {invalid:?}"
        );
    }
}

#[test]
fn rejects_empty_segments_leading_trailing_and_double_slash() {
    for invalid in ["/", "/a", "a/", "a//b", "a/b/"] {
        assert_eq!(
            VirtualPath::parse(invalid),
            Err(VirtualPathError::EmptySegment),
            "expected empty segment rejection for {invalid:?}"
        );
    }
}

#[test]
fn rejects_backslash_and_colon_characters() {
    for (invalid, expected) in [
        ("a\\b", '\\'),
        ("C:secret.txt", ':'),
        ("dir/file:stream", ':'),
        ("\\leading", '\\'),
    ] {
        assert_eq!(
            VirtualPath::parse(invalid),
            Err(VirtualPathError::ForbiddenCharacter { ch: expected }),
            "expected forbidden character rejection for {invalid:?}"
        );
    }
}

#[test]
fn rejects_c0_del_and_c1_control_characters() {
    // Oracle: char::is_control rejects C0 (0x00..=0x1F), DEL (0x7F), and C1 (U+0080..=U+009F).
    for ch in [
        '\0', '\x01', '\t', '\n', '\r', '\x1f', '\x7f', '\u{0080}', '\u{0085}', '\u{009f}',
    ] {
        let candidate = format!("dir/file{ch}name.txt");
        assert_eq!(
            VirtualPath::parse(&candidate),
            Err(VirtualPathError::ControlCharacter {
                code_point: u32::from(ch),
            }),
            "expected control character rejection for U+{:04X}",
            u32::from(ch)
        );
    }
}
