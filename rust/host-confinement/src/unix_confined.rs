//! Unix descriptor-anchored host root capability traversal via `openat` and `fstat`.
#![deny(clippy::arithmetic_side_effects)]

use std::{
    fs::File,
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
};

use rustix::{
    fs::{CWD, FileType, Mode, OFlags, Stat, fstat, openat},
    io::Errno,
};

use crate::{
    ByteLimit, ConfinedFile, ConfinedFileMetadata, ConfinementError, NonRegularFileKind,
    RootOpenError, RootPresence, RootSpec, VirtualPath, bounded_read::read_bounded,
};

#[derive(Debug)]
struct OpenedRoot {
    index: usize,
    fd: OwnedFd,
}

enum RootLookupError {
    NotFound,
    Fatal(ConfinementError),
}

/// A set of open directory descriptors representing authorized host read roots.
///
/// Each authorized root is opened once with
/// `O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NONBLOCK | O_NOCTTY`.
/// Reads traverse relative [`VirtualPath`] components strictly via `openat` with
/// `O_RDONLY | O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK | O_NOCTTY`, never re-resolving host path
/// strings.
///
/// Available only on Unix targets (`#[cfg(unix)]`).
#[derive(Debug)]
pub struct ConfinedRootSet {
    roots: Vec<OpenedRoot>,
}

impl ConfinedRootSet {
    /// Creates an empty root capability set that denies every read fail-closed.
    pub const fn empty() -> Self {
        Self { roots: Vec::new() }
    }

    /// Opens each configured host root directory once as an
    /// `O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NONBLOCK | O_NOCTTY` descriptor.
    ///
    /// Absent [`RootPresence::Optional`] roots (`ENOENT`) are skipped without failing or breaking
    /// other valid roots. If zero roots remain open, every subsequent read fails closed with
    /// [`ConfinementError::NoAuthorizedRoots`].
    ///
    /// # Trust boundary and lifecycle
    ///
    /// `RootSpec` paths must come from trusted host configuration, not untrusted input. Each
    /// configured root is opened via
    /// `openat(AT_FDCWD, path, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NONBLOCK | O_NOCTTY)`
    /// *without* `O_NOFOLLOW`: symlinks along or at the configured root path are followed once at
    /// open time (supporting OS symlinked roots such as macOS `/tmp` → `/private/tmp`), and
    /// relative paths resolve against the process current working directory (`CWD`) at open time.
    /// `O_NOFOLLOW` confinement applies strictly to every component of the untrusted
    /// [`VirtualPath`] traversed *within* an opened root descriptor.
    ///
    /// Under [`RootPresence::Optional`], any path whose open returns `ENOENT` — including an
    /// absent directory, a dangling symlink, or an empty path (`""`) — is skipped without error.
    ///
    /// Opened descriptors pin their root directory inodes for the lifetime of the
    /// `ConfinedRootSet`: creating a previously absent optional root later does not make it
    /// visible, and renaming or replacing a root directory path on disk after `open` does not
    /// redirect or revoke reads through the held descriptor until the `ConfinedRootSet` is dropped
    /// or re-opened. Because roots and intermediate directories are opened with `O_RDONLY`,
    /// configured root directories and traversed subdirectories require read and execute (`r-x`)
    /// permissions.
    ///
    /// # Errors
    ///
    /// Returns [`RootOpenError`] if a [`RootPresence::Required`] root is missing, any configured
    /// root path is not a directory, permission is denied, or another OS error occurs.
    pub fn open<I>(specs: I) -> Result<Self, RootOpenError>
    where
        I: IntoIterator<Item = RootSpec>,
    {
        let mut roots = Vec::new();
        for (root_index, spec) in specs.into_iter().enumerate() {
            if let Some(fd) = open_root_descriptor(root_index, &spec)? {
                roots.push(OpenedRoot {
                    index: root_index,
                    fd,
                });
            }
        }
        Ok(Self { roots })
    }

    /// Returns the number of active open root directory descriptors.
    pub fn active_root_count(&self) -> usize {
        self.roots.len()
    }

    /// Returns `true` when zero authorized roots are open.
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    /// Reads a regular file located at `path` within the authorized root set, capped at `max_bytes`.
    ///
    /// Searches active roots in configuration order. Only `ENOENT` continues to the next root;
    /// any security or I/O rejection (symlink, hard link, FIFO, device node, size limit,
    /// permission error) fails closed immediately.
    ///
    /// # Semantics and limits
    ///
    /// The caller owns `max_bytes` ([`ByteLimit`]); this crate imposes no built-in default or
    /// ceiling. Pre-read `fstat` checks (`RegularFile`, `nlink == 1`, `dev`, `ino`) are
    /// point-in-time rather than snapshot-isolated against concurrent local writers, while the
    /// streaming read loop still enforces `max_bytes` and records the exact `bytes.len()` actually
    /// read in [`ConfinedFileMetadata::len`]. On platforms with a signed `dev_t`, negative
    /// `st_dev` values reported by synthetic filesystems fall back to `0` in
    /// [`ConfinedFileMetadata::dev`].
    ///
    /// # Errors
    ///
    /// Returns [`ConfinementError`] on empty root sets, missing files, symlinks, non-regular
    /// files, hard links (`nlink != 1`), byte ceiling overflow, or OS I/O errors.
    pub fn read_file(
        &self,
        path: &VirtualPath,
        max_bytes: ByteLimit,
    ) -> Result<ConfinedFile, ConfinementError> {
        if self.roots.is_empty() {
            return Err(ConfinementError::NoAuthorizedRoots);
        }

        for root in &self.roots {
            match read_in_root(root.fd.as_fd(), root.index, path, max_bytes) {
                Ok(file) => return Ok(file),
                Err(RootLookupError::NotFound) => {}
                Err(RootLookupError::Fatal(err)) => return Err(err),
            }
        }

        Err(ConfinementError::NotFound {
            path: path.as_str().to_owned(),
        })
    }

    /// Validates `raw_path` and reads the confined file within the authorized root set.
    ///
    /// # Errors
    ///
    /// Returns [`ConfinementError`] if `raw_path` fails validation or confined reading fails.
    pub fn read_path(
        &self,
        raw_path: &str,
        max_bytes: ByteLimit,
    ) -> Result<ConfinedFile, ConfinementError> {
        let path = VirtualPath::parse(raw_path)?;
        self.read_file(&path, max_bytes)
    }
}

/// Validates `path` and reads a confined regular file from `roots`, capped at `max_bytes`.
///
/// # Errors
///
/// Returns [`ConfinementError`] if path validation or descriptor-confined reading fails.
pub fn read_confined_file(
    roots: &ConfinedRootSet,
    path: &str,
    max_bytes: ByteLimit,
) -> Result<ConfinedFile, ConfinementError> {
    roots.read_path(path, max_bytes)
}

fn open_root_descriptor(
    root_index: usize,
    spec: &RootSpec,
) -> Result<Option<OwnedFd>, RootOpenError> {
    let flags =
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    let fd = match retry_eintr(|| openat(CWD, spec.path(), flags, Mode::empty())) {
        Ok(fd) => fd,
        Err(Errno::NOENT) if spec.presence() == RootPresence::Optional => return Ok(None),
        Err(Errno::NOENT) => return Err(RootOpenError::NotFound { root_index }),
        Err(Errno::NOTDIR) => return Err(RootOpenError::NotDirectory { root_index }),
        Err(Errno::ACCESS | Errno::PERM) => {
            return Err(RootOpenError::PermissionDenied { root_index });
        }
        Err(err) => {
            return Err(RootOpenError::Io {
                root_index,
                source: errno_to_io(err),
            });
        }
    };

    let stat = retry_eintr(|| fstat(&fd)).map_err(|err| RootOpenError::Io {
        root_index,
        source: errno_to_io(err),
    })?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
        return Err(RootOpenError::NotDirectory { root_index });
    }
    Ok(Some(fd))
}

fn read_in_root(
    root_fd: BorrowedFd<'_>,
    root_index: usize,
    path: &VirtualPath,
    max_bytes: ByteLimit,
) -> Result<ConfinedFile, RootLookupError> {
    let (parent_opt, leaf) = path.split_parent_and_leaf();
    let mut current: Option<OwnedFd> = None;

    if let Some(parent) = parent_opt {
        for component in parent.split('/') {
            let dir_fd = current.as_ref().map_or(root_fd, AsFd::as_fd);
            let next = open_intermediate_dir(dir_fd, path, component)?;
            current = Some(next);
        }
    }

    let parent_fd = current.as_ref().map_or(root_fd, AsFd::as_fd);
    let file_fd = open_leaf_file(parent_fd, path, leaf)?;
    let stat = retry_eintr(|| fstat(&file_fd)).map_err(|err| {
        RootLookupError::Fatal(ConfinementError::Io {
            path: path.as_str().to_owned(),
            source: errno_to_io(err),
        })
    })?;

    verify_leaf_stat(&stat, path, max_bytes)?;
    let bytes =
        read_bounded(File::from(file_fd), path, max_bytes).map_err(RootLookupError::Fatal)?;
    let metadata = build_metadata(&stat, bytes.len(), path).map_err(RootLookupError::Fatal)?;

    Ok(ConfinedFile {
        root_index,
        path: path.clone(),
        bytes,
        metadata,
    })
}

fn open_intermediate_dir(
    dir_fd: BorrowedFd<'_>,
    path: &VirtualPath,
    component: &str,
) -> Result<OwnedFd, RootLookupError> {
    // Deliberately omit O_DIRECTORY on intermediate openat so macOS XNU and Linux
    // atomically report ELOOP for symlinks instead of ENOTDIR, then verify Directory via fstat.
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    let next = match retry_eintr(|| openat(dir_fd, component, flags, Mode::empty())) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Err(RootLookupError::NotFound),
        Err(err) if is_symlink_errno(err) => {
            return Err(RootLookupError::Fatal(ConfinementError::SymlinkRejected {
                path: path.as_str().to_owned(),
                component: component.to_owned(),
            }));
        }
        Err(Errno::NOTDIR | Errno::NXIO) => {
            return Err(RootLookupError::Fatal(
                ConfinementError::NotDirectoryComponent {
                    path: path.as_str().to_owned(),
                    component: component.to_owned(),
                },
            ));
        }
        Err(Errno::ACCESS | Errno::PERM) => {
            return Err(RootLookupError::Fatal(ConfinementError::PermissionDenied {
                path: path.as_str().to_owned(),
            }));
        }
        Err(err) => {
            return Err(RootLookupError::Fatal(ConfinementError::Io {
                path: path.as_str().to_owned(),
                source: errno_to_io(err),
            }));
        }
    };

    let stat = retry_eintr(|| fstat(&next)).map_err(|err| {
        RootLookupError::Fatal(ConfinementError::Io {
            path: path.as_str().to_owned(),
            source: errno_to_io(err),
        })
    })?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
        return Err(RootLookupError::Fatal(
            ConfinementError::NotDirectoryComponent {
                path: path.as_str().to_owned(),
                component: component.to_owned(),
            },
        ));
    }
    Ok(next)
}

fn open_leaf_file(
    parent_fd: BorrowedFd<'_>,
    path: &VirtualPath,
    leaf: &str,
) -> Result<OwnedFd, RootLookupError> {
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY;
    match retry_eintr(|| openat(parent_fd, leaf, flags, Mode::empty())) {
        Ok(fd) => Ok(fd),
        Err(Errno::NOENT) => Err(RootLookupError::NotFound),
        Err(err) if is_symlink_errno(err) => {
            Err(RootLookupError::Fatal(ConfinementError::SymlinkRejected {
                path: path.as_str().to_owned(),
                component: leaf.to_owned(),
            }))
        }
        Err(Errno::ISDIR) => Err(RootLookupError::Fatal(ConfinementError::NotRegularFile {
            path: path.as_str().to_owned(),
            kind: NonRegularFileKind::Directory,
        })),
        Err(Errno::NXIO) => Err(RootLookupError::Fatal(ConfinementError::NotRegularFile {
            path: path.as_str().to_owned(),
            kind: NonRegularFileKind::Other,
        })),
        Err(Errno::ACCESS | Errno::PERM) => {
            Err(RootLookupError::Fatal(ConfinementError::PermissionDenied {
                path: path.as_str().to_owned(),
            }))
        }
        Err(err) => Err(RootLookupError::Fatal(ConfinementError::Io {
            path: path.as_str().to_owned(),
            source: errno_to_io(err),
        })),
    }
}

fn verify_leaf_stat(
    stat: &Stat,
    path: &VirtualPath,
    max_bytes: ByteLimit,
) -> Result<(), RootLookupError> {
    let file_type = FileType::from_raw_mode(stat.st_mode);
    if file_type != FileType::RegularFile {
        return Err(RootLookupError::Fatal(ConfinementError::NotRegularFile {
            path: path.as_str().to_owned(),
            kind: classify_file_type(file_type),
        }));
    }

    let nlink = widen_u64(stat.st_nlink);
    if nlink != 1 {
        return Err(RootLookupError::Fatal(ConfinementError::HardLinkRejected {
            path: path.as_str().to_owned(),
            nlink,
        }));
    }

    let stat_size = u64::try_from(stat.st_size).map_err(|_| {
        RootLookupError::Fatal(ConfinementError::Io {
            path: path.as_str().to_owned(),
            source: io::Error::other("negative file size reported by fstat"),
        })
    })?;
    let limit_u64 = u64::try_from(max_bytes.as_usize()).unwrap_or(u64::MAX);
    if stat_size > limit_u64 {
        return Err(RootLookupError::Fatal(
            ConfinementError::SizeLimitExceeded {
                path: path.as_str().to_owned(),
                limit: max_bytes,
                observed: stat_size,
            },
        ));
    }

    Ok(())
}

fn build_metadata(
    stat: &Stat,
    actual_len: usize,
    path: &VirtualPath,
) -> Result<ConfinedFileMetadata, ConfinementError> {
    let len = u64::try_from(actual_len).map_err(|_| ConfinementError::Io {
        path: path.as_str().to_owned(),
        source: io::Error::other("read length exceeds u64"),
    })?;
    let dev = u64::try_from(stat.st_dev).unwrap_or(0);
    let ino = widen_u64(stat.st_ino);
    let nlink = widen_u64(stat.st_nlink);
    Ok(ConfinedFileMetadata {
        len,
        dev,
        ino,
        nlink,
    })
}

fn widen_u64<T: Into<u64>>(value: T) -> u64 {
    value.into()
}

fn retry_eintr<T>(mut op: impl FnMut() -> Result<T, Errno>) -> Result<T, Errno> {
    loop {
        match op() {
            Err(Errno::INTR) => {}
            other => return other,
        }
    }
}

fn is_symlink_errno(err: Errno) -> bool {
    #[cfg(any(target_os = "freebsd", target_os = "dragonfly", target_os = "netbsd"))]
    if err == Errno::MLINK {
        return true;
    }
    err == Errno::LOOP
}

fn classify_file_type(file_type: FileType) -> NonRegularFileKind {
    match file_type {
        FileType::Directory => NonRegularFileKind::Directory,
        FileType::Fifo => NonRegularFileKind::Fifo,
        FileType::Symlink => NonRegularFileKind::Symlink,
        FileType::CharacterDevice => NonRegularFileKind::CharacterDevice,
        FileType::BlockDevice => NonRegularFileKind::BlockDevice,
        FileType::Socket => NonRegularFileKind::Socket,
        _ => NonRegularFileKind::Other,
    }
}

fn errno_to_io(err: Errno) -> io::Error {
    io::Error::from_raw_os_error(err.raw_os_error())
}
