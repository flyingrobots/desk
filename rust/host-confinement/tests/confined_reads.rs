//! Hermetic integration tests for `ConfinedRootSet` and `read_confined_file`.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration tests fail loudly on assertion errors"
)]

use std::{
    ffi::CString,
    fs,
    os::unix::{ffi::OsStrExt, fs::symlink},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use desk_host_confinement::{
    ByteLimit, ConfinedRootSet, ConfinementError, MAX_VIRTUAL_PATH_BYTES, NonRegularFileKind,
    RootOpenError, RootSpec, VirtualPathError, read_confined_file,
};

struct TempWorkspace {
    dir: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("desk-hc-{label}-{}-{id}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean stale temp dir");
        }
        fs::create_dir_all(&dir).expect("create temp workspace");
        Self { dir }
    }

    fn path(&self) -> &Path {
        &self.dir
    }

    fn mkdir(&self, rel: &str) -> PathBuf {
        let p = self.dir.join(rel);
        fs::create_dir_all(&p).expect("create subdir");
        p
    }

    fn write(&self, rel: &str, contents: &[u8]) -> PathBuf {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(&p, contents).expect("write fixture file");
        p
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[expect(
    unsafe_code,
    reason = "POSIX mkfifo syscall used only to create FIFO test fixtures"
)]
fn create_fifo(path: &Path) {
    let c_path = CString::new(path.as_os_str().as_bytes()).expect("fifo path has no NUL");
    // SAFETY: c_path is a valid NUL-terminated path pointer for the duration of the call.
    let rc = unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) };
    assert_eq!(rc, 0, "mkfifo failed: {}", std::io::Error::last_os_error());
}

#[test]
fn reads_single_segment_and_nested_regular_files_with_exact_bytes_and_metadata() {
    let ws = TempWorkspace::new("golden");
    let root = ws.mkdir("root");
    ws.write("root/hello.txt", b"hello confined world");
    ws.write("root/a/b/c/deep.bin", &[0x00, 0x01, 0xfe, 0xff]);

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");
    assert_eq!(roots.active_root_count(), 1);
    assert!(!roots.is_empty());

    let single =
        read_confined_file(&roots, "hello.txt", ByteLimit::new(64)).expect("read single file");
    assert_eq!(single.root_index, 0);
    assert_eq!(single.path.as_str(), "hello.txt");
    assert_eq!(single.bytes, b"hello confined world");
    assert_eq!(single.metadata.len, 20);
    assert_eq!(single.metadata.nlink, 1);
    assert_ne!(single.metadata.ino, 0);

    let nested =
        read_confined_file(&roots, "a/b/c/deep.bin", ByteLimit::new(64)).expect("read nested");
    assert_eq!(nested.root_index, 0);
    assert_eq!(nested.path.as_str(), "a/b/c/deep.bin");
    assert_eq!(nested.bytes, vec![0x00, 0x01, 0xfe, 0xff]);
    assert_eq!(nested.metadata.len, 4);
    assert_eq!(nested.metadata.nlink, 1);
}

#[test]
fn reads_dotdot_notes_when_optional_secondary_root_is_absent() {
    // Oracle: F-12 — legitimate ..notes.txt succeeds even when another optional root is absent.
    let ws = TempWorkspace::new("f12-dotdot-notes");
    let valid_root = ws.mkdir("valid-root");
    let missing_root = ws.path().join("absent-secondary-root");
    ws.write("valid-root/..notes.txt", b"project notes");
    ws.write("valid-root/sub/..notes.txt", b"nested project notes");

    // Case 1: absent optional root is second.
    let roots_after = ConfinedRootSet::open([
        RootSpec::required(&valid_root),
        RootSpec::optional(&missing_root),
    ])
    .expect("absent optional secondary root must not fail open");
    assert_eq!(roots_after.active_root_count(), 1);

    let top = read_confined_file(&roots_after, "..notes.txt", ByteLimit::new(1024))
        .expect("..notes.txt must succeed");
    assert_eq!(top.root_index, 0);
    assert_eq!(top.bytes, b"project notes");

    let nested = read_confined_file(&roots_after, "sub/..notes.txt", ByteLimit::new(1024))
        .expect("sub/..notes.txt must succeed");
    assert_eq!(nested.root_index, 0);
    assert_eq!(nested.bytes, b"nested project notes");

    // Case 2: absent optional root is first; original spec index (1) is preserved.
    let roots_before = ConfinedRootSet::open([
        RootSpec::optional(&missing_root),
        RootSpec::required(&valid_root),
    ])
    .expect("absent leading optional root must not break following valid root");
    assert_eq!(roots_before.active_root_count(), 1);

    let top_second = read_confined_file(&roots_before, "..notes.txt", ByteLimit::new(1024))
        .expect("..notes.txt must succeed when leading optional root is absent");
    assert_eq!(top_second.root_index, 1);
    assert_eq!(top_second.bytes, b"project notes");
}

#[test]
fn falls_through_on_not_found_to_second_authorized_root() {
    let ws = TempWorkspace::new("multi-root");
    let first_root = ws.mkdir("first");
    let second_root = ws.mkdir("second");
    ws.write("second/only-in-second.txt", b"from root 1");

    let roots = ConfinedRootSet::open([
        RootSpec::required(&first_root),
        RootSpec::required(&second_root),
    ])
    .expect("open two roots");
    assert_eq!(roots.active_root_count(), 2);

    let file = read_confined_file(&roots, "only-in-second.txt", ByteLimit::new(128))
        .expect("read from second root");
    assert_eq!(file.root_index, 1);
    assert_eq!(file.bytes, b"from root 1");

    let missing = read_confined_file(&roots, "absent/file.txt", ByteLimit::new(128));
    assert!(matches!(
        missing,
        Err(ConfinementError::NotFound { ref path }) if path == "absent/file.txt"
    ));
}

#[test]
fn empty_root_list_denies_all_reads_fail_closed() {
    // Oracle: F-3 — omitted or empty root list must deny every read fail-closed.
    let empty_direct = ConfinedRootSet::empty();
    assert!(empty_direct.is_empty());
    assert_eq!(empty_direct.active_root_count(), 0);
    assert!(matches!(
        read_confined_file(&empty_direct, "any.txt", ByteLimit::new(1024)),
        Err(ConfinementError::NoAuthorizedRoots)
    ));

    let empty_opened =
        ConfinedRootSet::open(std::iter::empty()).expect("opening empty root list succeeds");
    assert!(empty_opened.is_empty());
    assert!(matches!(
        read_confined_file(&empty_opened, "any.txt", ByteLimit::new(1024)),
        Err(ConfinementError::NoAuthorizedRoots)
    ));
}

#[test]
fn all_absent_optional_roots_deny_all_reads_fail_closed() {
    let ws = TempWorkspace::new("all-optional-absent");
    let missing = ws.path().join("does-not-exist");

    let roots = ConfinedRootSet::open([RootSpec::optional(&missing)])
        .expect("optional missing root yields empty set");
    assert!(roots.is_empty());
    assert!(matches!(
        read_confined_file(&roots, "any.txt", ByteLimit::new(1024)),
        Err(ConfinementError::NoAuthorizedRoots)
    ));
}

#[test]
fn missing_required_root_and_non_directory_roots_fail_closed_at_open() {
    let ws = TempWorkspace::new("bad-roots");
    let missing = ws.path().join("missing-required");
    let regular = ws.write("regular-file", b"not a directory");

    assert!(matches!(
        ConfinedRootSet::open([RootSpec::required(&missing)]),
        Err(RootOpenError::NotFound { root_index: 0 })
    ));

    assert!(matches!(
        ConfinedRootSet::open([RootSpec::required(&regular)]),
        Err(RootOpenError::NotDirectory { root_index: 0 })
    ));

    assert!(matches!(
        ConfinedRootSet::open([RootSpec::optional(&regular)]),
        Err(RootOpenError::NotDirectory { root_index: 0 })
    ));
}

#[test]
fn exact_max_bytes_succeeds_and_max_bytes_plus_one_is_rejected() {
    // Oracle: F-8 — exact ceiling succeeds, ceiling + 1 rejected without unbounded allocation.
    let ws = TempWorkspace::new("byte-ceiling");
    let root = ws.mkdir("root");
    ws.write("root/empty.bin", &[]);
    ws.write("root/exact.bin", &vec![b'x'; 1024]);
    ws.write("root/over-by-one.bin", &vec![b'y'; 1025]);
    ws.write("root/large.bin", &vec![b'z'; 2 * 1024 * 1024]);

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");

    let zero = read_confined_file(&roots, "empty.bin", ByteLimit::new(0))
        .expect("0-byte file with 0 limit must succeed");
    assert_eq!(zero.bytes, b"");
    assert_eq!(zero.metadata.len, 0);

    let exact = read_confined_file(&roots, "exact.bin", ByteLimit::new(1024))
        .expect("exact max_bytes file must succeed");
    assert_eq!(exact.bytes.len(), 1024);
    assert_eq!(exact.metadata.len, 1024);

    let over = read_confined_file(&roots, "over-by-one.bin", ByteLimit::new(1024));
    assert!(
        matches!(
            over,
            Err(ConfinementError::SizeLimitExceeded {
                limit,
                observed,
                ..
            }) if limit == ByteLimit::new(1024) && observed == 1025
        ),
        "expected SizeLimitExceeded(1024, 1025), got {over:?}"
    );

    let large = read_confined_file(&roots, "large.bin", ByteLimit::new(16));
    assert!(
        matches!(
            large,
            Err(ConfinementError::SizeLimitExceeded {
                limit,
                observed,
                ..
            }) if limit == ByteLimit::new(16) && observed >= 17
        ),
        "expected SizeLimitExceeded for 2 MiB file under 16-byte cap, got {large:?}"
    );
}

#[test]
fn rejects_final_component_and_intermediate_directory_symlinks() {
    // Oracle: F-4 / F-14 — symlinks anywhere along the path are rejected.
    let ws = TempWorkspace::new("symlinks");
    let root = ws.mkdir("root");
    let outside = ws.mkdir("outside");
    ws.write("outside/secret.txt", b"outside secret");
    ws.write("root/real.txt", b"inside");
    ws.mkdir("root/real_dir");
    ws.write("root/real_dir/child.txt", b"inside child");

    symlink(outside.join("secret.txt"), root.join("leaf_outside.txt")).expect("leaf outside link");
    symlink(root.join("real.txt"), root.join("leaf_inside.txt")).expect("leaf inside link");
    symlink(&outside, root.join("dir_outside")).expect("dir outside link");
    symlink(root.join("real_dir"), root.join("dir_inside")).expect("dir inside link");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");

    for (path, expected_component) in [
        ("leaf_outside.txt", "leaf_outside.txt"),
        ("leaf_inside.txt", "leaf_inside.txt"),
        ("dir_outside/secret.txt", "dir_outside"),
        ("dir_inside/child.txt", "dir_inside"),
    ] {
        let result = read_confined_file(&roots, path, ByteLimit::new(1024));
        assert!(
            matches!(
                &result,
                Err(ConfinementError::SymlinkRejected { component, .. })
                    if component == expected_component
            ),
            "expected SymlinkRejected at component {expected_component:?} for {path:?}, got {result:?}"
        );
    }
}

#[test]
fn security_rejection_in_first_root_does_not_fall_through_to_second_root() {
    let ws = TempWorkspace::new("no-masking-fallthrough");
    let first_root = ws.mkdir("first");
    let second_root = ws.mkdir("second");
    let outside = ws.mkdir("outside");
    ws.write("outside/secret.txt", b"secret");
    symlink(outside.join("secret.txt"), first_root.join("item.txt")).expect("symlink in first");
    ws.write("second/item.txt", b"benign fallback");

    let roots = ConfinedRootSet::open([
        RootSpec::required(&first_root),
        RootSpec::required(&second_root),
    ])
    .expect("open roots");

    let result = read_confined_file(&roots, "item.txt", ByteLimit::new(1024));
    assert!(
        matches!(result, Err(ConfinementError::SymlinkRejected { .. })),
        "security error in root0 must fail closed instead of falling through to root1, got {result:?}"
    );
}

#[test]
fn rejects_hard_link_with_nlink_greater_than_one() {
    // Oracle: F-14 — hard links (nlink > 1) are rejected via fstat.
    let ws = TempWorkspace::new("hard-links");
    let root = ws.mkdir("root");
    let outside_file = ws.write("outside/secret.txt", b"outside hardlink secret");
    fs::hard_link(&outside_file, root.join("linked_outside.txt")).expect("create outside hardlink");

    let inside_file = ws.write("root/inside_a.txt", b"inside dup");
    fs::hard_link(&inside_file, root.join("inside_b.txt")).expect("create inside hardlink");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");

    for path in ["linked_outside.txt", "inside_a.txt", "inside_b.txt"] {
        let result = read_confined_file(&roots, path, ByteLimit::new(1024));
        assert!(
            matches!(
                result,
                Err(ConfinementError::HardLinkRejected { nlink, .. }) if nlink == 2
            ),
            "expected HardLinkRejected(nlink=2) for {path:?}, got {result:?}"
        );
    }
}

#[test]
fn rejects_fifo_named_pipe_without_blocking() {
    // Oracle: F-13 — FIFO opened with O_NONBLOCK must be rejected immediately as non-regular file.
    let ws = TempWorkspace::new("fifo");
    let root = ws.mkdir("root");
    let fifo_path = root.join("hang.fifo");
    create_fifo(&fifo_path);

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");
    let started = Instant::now();
    let result = read_confined_file(&roots, "hang.fifo", ByteLimit::new(1024));
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_secs(1),
        "FIFO rejection took too long ({elapsed:?}), indicating blocking open"
    );
    assert!(
        matches!(
            result,
            Err(ConfinementError::NotRegularFile {
                kind: NonRegularFileKind::Fifo,
                ..
            })
        ),
        "expected NotRegularFile(Fifo), got {result:?}"
    );
}

#[test]
fn rejects_character_device_nodes_without_blocking() {
    // Oracle: F-13 / AC-3 — character device nodes (/dev/null, /dev/zero) must be rejected
    // immediately as non-regular files without blocking or reading unbounded bytes.
    let roots = ConfinedRootSet::open([RootSpec::required("/dev")]).expect("open /dev root");

    let started = Instant::now();
    let null_leaf = read_confined_file(&roots, "null", ByteLimit::new(64));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "/dev/null rejection took too long ({elapsed:?}), indicating blocking open"
    );
    assert!(
        matches!(
            null_leaf,
            Err(ConfinementError::NotRegularFile {
                kind: NonRegularFileKind::CharacterDevice,
                ..
            })
        ),
        "expected NotRegularFile(CharacterDevice) for /dev/null, got {null_leaf:?}"
    );

    let null_intermediate = read_confined_file(&roots, "null/child", ByteLimit::new(64));
    assert!(
        matches!(
            &null_intermediate,
            Err(ConfinementError::NotDirectoryComponent { component, .. })
                if component == "null"
        ),
        "expected NotDirectoryComponent(null) for /dev/null/child, got {null_intermediate:?}"
    );

    if Path::new("/dev/zero").exists() {
        let started_zero = Instant::now();
        let zero_leaf = read_confined_file(&roots, "zero", ByteLimit::new(64));
        let elapsed_zero = started_zero.elapsed();
        assert!(
            elapsed_zero < Duration::from_secs(1),
            "/dev/zero rejection took too long ({elapsed_zero:?}), indicating blocking or unbounded read"
        );
        assert!(
            matches!(
                zero_leaf,
                Err(ConfinementError::NotRegularFile {
                    kind: NonRegularFileKind::CharacterDevice,
                    ..
                })
            ),
            "expected NotRegularFile(CharacterDevice) for /dev/zero, got {zero_leaf:?}"
        );
    }
}

#[test]
fn rejects_directory_leaf_and_non_directory_intermediate_component() {
    let ws = TempWorkspace::new("dir-vs-file");
    let root = ws.mkdir("root");
    ws.mkdir("root/subdir");
    ws.write("root/plain.txt", b"plain");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");

    let dir_leaf = read_confined_file(&roots, "subdir", ByteLimit::new(1024));
    assert!(
        matches!(
            dir_leaf,
            Err(ConfinementError::NotRegularFile {
                kind: NonRegularFileKind::Directory,
                ..
            })
        ),
        "expected NotRegularFile(Directory), got {dir_leaf:?}"
    );

    let file_as_dir = read_confined_file(&roots, "plain.txt/child.txt", ByteLimit::new(1024));
    assert!(
        matches!(
            &file_as_dir,
            Err(ConfinementError::NotDirectoryComponent { component, .. })
                if component == "plain.txt"
        ),
        "expected NotDirectoryComponent(plain.txt), got {file_as_dir:?}"
    );
}

#[test]
fn rejects_invalid_virtual_paths_with_typed_errors() {
    let ws = TempWorkspace::new("invalid-vpaths");
    let root = ws.mkdir("root");
    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");

    assert!(matches!(
        read_confined_file(&roots, "../escape.txt", ByteLimit::new(1024)),
        Err(ConfinementError::InvalidVirtualPath(
            VirtualPathError::RelativeTraversalSegment
        ))
    ));
    assert!(matches!(
        read_confined_file(&roots, "./dot.txt", ByteLimit::new(1024)),
        Err(ConfinementError::InvalidVirtualPath(
            VirtualPathError::RelativeTraversalSegment
        ))
    ));
    assert!(matches!(
        read_confined_file(&roots, "a:b.txt", ByteLimit::new(1024)),
        Err(ConfinementError::InvalidVirtualPath(
            VirtualPathError::ForbiddenCharacter { ch: ':' }
        ))
    ));
    assert!(matches!(
        read_confined_file(&roots, "bad\u{0085}c1.txt", ByteLimit::new(1024)),
        Err(ConfinementError::InvalidVirtualPath(
            VirtualPathError::ControlCharacter { code_point: 0x0085 }
        ))
    ));

    let too_long = "x".repeat(MAX_VIRTUAL_PATH_BYTES + 1);
    assert!(matches!(
        read_confined_file(&roots, &too_long, ByteLimit::new(1024)),
        Err(ConfinementError::InvalidVirtualPath(
            VirtualPathError::TooLong { .. }
        ))
    ));
}
