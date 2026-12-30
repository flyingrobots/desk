//! Concurrent intermediate-directory symlink-swap TOCTOU regression tests (`F-4`).
#![cfg(any(target_os = "macos", target_os = "linux"))]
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
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

use desk_host_confinement::{
    ByteLimit, ConfinedRootSet, ConfinementError, RootSpec, read_confined_file,
};

struct TempWorkspace {
    dir: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "desk-hc-toctou-{label}-{}-{id}",
            std::process::id()
        ));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean stale temp dir");
        }
        fs::create_dir_all(&dir).expect("create temp workspace");
        Self { dir }
    }

    fn mkdir(&self, rel: &str) -> PathBuf {
        let p = self.dir.join(rel);
        fs::create_dir_all(&p).expect("create dir");
        p
    }

    fn write(&self, rel: &str, contents: &[u8]) -> PathBuf {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&p, contents).expect("write fixture");
        p
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Atomically exchanges two directory entries using `renamex_np(RENAME_SWAP)` on macOS
/// or `renameat2(RENAME_EXCHANGE)` on Linux.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "macOS renamex_np(RENAME_SWAP) syscall used to drive TOCTOU stress test"
)]
fn atomic_swap_entries(a: &Path, b: &Path) -> std::io::Result<()> {
    let ca = CString::new(a.as_os_str().as_bytes()).expect("path a has no NUL");
    let cb = CString::new(b.as_os_str().as_bytes()).expect("path b has no NUL");
    // SAFETY: ca and cb are valid NUL-terminated path strings for the duration of renamex_np.
    let rc = unsafe { libc::renamex_np(ca.as_ptr(), cb.as_ptr(), libc::RENAME_SWAP) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(target_os = "linux")]
#[expect(
    unsafe_code,
    reason = "Linux renameat2(RENAME_EXCHANGE) syscall used to drive TOCTOU stress test"
)]
fn atomic_swap_entries(a: &Path, b: &Path) -> std::io::Result<()> {
    let ca = CString::new(a.as_os_str().as_bytes()).expect("path a has no NUL");
    let cb = CString::new(b.as_os_str().as_bytes()).expect("path b has no NUL");
    // SAFETY: ca and cb are valid NUL-terminated path strings for the duration of renameat2.
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            ca.as_ptr(),
            libc::AT_FDCWD,
            cb.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

struct SwapperGuard {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl SwapperGuard {
    fn new(stop: Arc<AtomicBool>, handle: thread::JoinHandle<()>) -> Self {
        Self {
            stop,
            handle: Some(handle),
        }
    }

    fn stop_and_join(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            handle.join().expect("join swapper thread");
        }
    }
}

impl Drop for SwapperGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn concurrent_intermediate_directory_rename_swap_produces_zero_escapes() {
    // Oracle: F-4 — concurrent renamex_np(RENAME_SWAP) of an intermediate directory with a
    // symlink to an outside directory must never return outside-root bytes.
    const ITERATIONS: usize = 5_000;
    const INSIDE_BYTES: &[u8] = b"INSIDE_AUTHORIZED_ROOT_DATA";
    const OUTSIDE_BYTES: &[u8] = b"OUTSIDE_SECRET_MUST_NEVER_ESCAPE";

    let ws = TempWorkspace::new("intermediate-swap");
    let root = ws.mkdir("root");
    let outside = ws.mkdir("outside");
    ws.write("root/sub/target.txt", INSIDE_BYTES);
    ws.write("outside/target.txt", OUTSIDE_BYTES);

    let real_entry = root.join("sub");
    let link_entry = root.join("evil_link");
    symlink(&outside, &link_entry).expect("create outside symlink");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");
    let stop = Arc::new(AtomicBool::new(false));
    let swaps = Arc::new(AtomicU64::new(0));

    let swap_stop = Arc::clone(&stop);
    let swap_count = Arc::clone(&swaps);
    let swapper = SwapperGuard::new(
        Arc::clone(&stop),
        thread::spawn(move || {
            while !swap_stop.load(Ordering::Relaxed) {
                atomic_swap_entries(&real_entry, &link_entry).expect("atomic swap");
                swap_count.fetch_add(1, Ordering::Relaxed);
            }
        }),
    );

    // Wait until at least one swap has executed so the attacker thread is active.
    while swaps.load(Ordering::Relaxed) == 0 {
        thread::yield_now();
    }

    let mut in_root_ok: usize = 0;
    let mut symlink_rejected: usize = 0;
    let mut outside_escapes: usize = 0;
    let mut unexpected_errors: Vec<String> = Vec::new();

    for _ in 0..ITERATIONS {
        match read_confined_file(&roots, "sub/target.txt", ByteLimit::new(4096)) {
            Ok(file) => {
                if file.bytes == OUTSIDE_BYTES {
                    outside_escapes += 1;
                } else {
                    assert_eq!(
                        file.bytes, INSIDE_BYTES,
                        "unexpected bytes returned during swap race"
                    );
                    in_root_ok += 1;
                }
            }
            Err(ConfinementError::SymlinkRejected { component, .. }) => {
                assert_eq!(component, "sub");
                symlink_rejected += 1;
            }
            Err(other) => {
                unexpected_errors.push(format!("{other:?}"));
                break;
            }
        }
    }

    swapper.stop_and_join();

    let total_swaps = swaps.load(Ordering::Relaxed);
    println!(
        "toctou(intermediate): iterations={ITERATIONS} swaps={total_swaps} in_root_ok={in_root_ok} symlink_rejected={symlink_rejected} outside_escapes={outside_escapes}"
    );
    assert_eq!(
        unexpected_errors,
        Vec::<String>::new(),
        "unexpected error during atomic RENAME_SWAP race"
    );
    assert_eq!(
        outside_escapes, 0,
        "TOCTOU escape detected after {ITERATIONS} reads and {total_swaps} swaps"
    );
    assert!(
        total_swaps > 0,
        "expected swapper thread to perform atomic swaps"
    );
    assert!(
        in_root_ok > 0 && symlink_rejected > 0,
        "expected both in-root reads ({in_root_ok}) and symlink rejections ({symlink_rejected}) to be witnessed across {ITERATIONS} iterations ({total_swaps} swaps)"
    );
}

#[test]
fn concurrent_nested_intermediate_directory_rename_swap_produces_zero_escapes() {
    const ITERATIONS: usize = 3_000;
    const INSIDE_BYTES: &[u8] = b"NESTED_INSIDE_OK";
    const OUTSIDE_BYTES: &[u8] = b"NESTED_OUTSIDE_FORBIDDEN";

    let ws = TempWorkspace::new("nested-swap");
    let root = ws.mkdir("root");
    let outside = ws.mkdir("outside");
    ws.write("root/layer1/layer2/leaf.txt", INSIDE_BYTES);
    ws.write("outside/leaf.txt", OUTSIDE_BYTES);

    let real_entry = root.join("layer1/layer2");
    let link_entry = root.join("layer1/evil_layer2");
    symlink(&outside, &link_entry).expect("create nested outside symlink");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");
    let stop = Arc::new(AtomicBool::new(false));
    let swaps = Arc::new(AtomicU64::new(0));

    let swap_stop = Arc::clone(&stop);
    let swap_count = Arc::clone(&swaps);
    let swapper = SwapperGuard::new(
        Arc::clone(&stop),
        thread::spawn(move || {
            while !swap_stop.load(Ordering::Relaxed) {
                atomic_swap_entries(&real_entry, &link_entry).expect("nested atomic swap");
                swap_count.fetch_add(1, Ordering::Relaxed);
            }
        }),
    );

    while swaps.load(Ordering::Relaxed) == 0 {
        thread::yield_now();
    }

    let mut in_root_ok: usize = 0;
    let mut symlink_rejected: usize = 0;
    let mut unexpected_errors: Vec<String> = Vec::new();

    for _ in 0..ITERATIONS {
        match read_confined_file(&roots, "layer1/layer2/leaf.txt", ByteLimit::new(4096)) {
            Ok(file) => {
                assert_ne!(file.bytes, OUTSIDE_BYTES, "nested TOCTOU escape detected!");
                assert_eq!(file.bytes, INSIDE_BYTES);
                in_root_ok += 1;
            }
            Err(ConfinementError::SymlinkRejected { component, .. }) => {
                assert_eq!(component, "layer2");
                symlink_rejected += 1;
            }
            Err(other) => {
                unexpected_errors.push(format!("{other:?}"));
                break;
            }
        }
    }

    swapper.stop_and_join();

    let total_swaps = swaps.load(Ordering::Relaxed);
    println!(
        "toctou(nested): iterations={ITERATIONS} swaps={total_swaps} in_root_ok={in_root_ok} symlink_rejected={symlink_rejected} outside_escapes=0"
    );
    assert_eq!(
        unexpected_errors,
        Vec::<String>::new(),
        "unexpected error during nested RENAME_SWAP race"
    );

    assert!(
        in_root_ok > 0 && symlink_rejected > 0,
        "expected both nested in-root reads ({in_root_ok}) and symlink rejections ({symlink_rejected}) across {ITERATIONS} iterations"
    );
}

#[test]
fn concurrent_leaf_file_rename_swap_produces_zero_escapes() {
    const ITERATIONS: usize = 3_000;
    const INSIDE_BYTES: &[u8] = b"LEAF_INSIDE_OK";
    const OUTSIDE_BYTES: &[u8] = b"LEAF_OUTSIDE_FORBIDDEN";

    let ws = TempWorkspace::new("leaf-swap");
    let root = ws.mkdir("root");
    let real_leaf = ws.write("root/sub/target.txt", INSIDE_BYTES);
    let outside_leaf = ws.write("outside/target.txt", OUTSIDE_BYTES);
    let link_leaf = root.join("sub/evil_leaf.txt");
    symlink(&outside_leaf, &link_leaf).expect("create leaf outside symlink");

    let roots = ConfinedRootSet::open([RootSpec::required(&root)]).expect("open root");
    let stop = Arc::new(AtomicBool::new(false));
    let swaps = Arc::new(AtomicU64::new(0));

    let swap_stop = Arc::clone(&stop);
    let swap_count = Arc::clone(&swaps);
    let swapper = SwapperGuard::new(
        Arc::clone(&stop),
        thread::spawn(move || {
            while !swap_stop.load(Ordering::Relaxed) {
                atomic_swap_entries(&real_leaf, &link_leaf).expect("leaf atomic swap");
                swap_count.fetch_add(1, Ordering::Relaxed);
            }
        }),
    );

    while swaps.load(Ordering::Relaxed) == 0 {
        thread::yield_now();
    }

    let mut in_root_ok: usize = 0;
    let mut symlink_rejected: usize = 0;
    let mut unexpected_errors: Vec<String> = Vec::new();

    for _ in 0..ITERATIONS {
        match read_confined_file(&roots, "sub/target.txt", ByteLimit::new(4096)) {
            Ok(file) => {
                assert_ne!(file.bytes, OUTSIDE_BYTES, "leaf TOCTOU escape detected!");
                assert_eq!(file.bytes, INSIDE_BYTES);
                in_root_ok += 1;
            }
            Err(ConfinementError::SymlinkRejected { component, .. }) => {
                assert_eq!(component, "target.txt");
                symlink_rejected += 1;
            }
            Err(other) => {
                unexpected_errors.push(format!("{other:?}"));
                break;
            }
        }
    }

    swapper.stop_and_join();

    let total_swaps = swaps.load(Ordering::Relaxed);
    println!(
        "toctou(leaf): iterations={ITERATIONS} swaps={total_swaps} in_root_ok={in_root_ok} symlink_rejected={symlink_rejected} outside_escapes=0"
    );
    assert_eq!(
        unexpected_errors,
        Vec::<String>::new(),
        "unexpected error during leaf RENAME_SWAP race"
    );

    assert!(
        in_root_ok > 0 && symlink_rejected > 0,
        "expected both leaf in-root reads ({in_root_ok}) and symlink rejections ({symlink_rejected}) across {ITERATIONS} iterations"
    );
}
