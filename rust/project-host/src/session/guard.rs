//! Read-only WAL checks before Echo can perform writable recovery.
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use warp_core::causal_wal::{
    RecoveryAccessMode, RecoveryTailPosture, WalRecordKind, recover_filesystem_store,
};

use crate::error::HostRefusal;
use crate::projection::{ProjectProjection, refusal};

fn error(err: &io::Error) -> HostRefusal {
    refusal("WalGuardError", err.to_string())
}

pub(super) fn epoch(root: &Path) -> Result<blake3::Hash, HostRefusal> {
    let bytes = fs::read(root.join("writer-epochs.ecwal")).map_err(|err| error(&err))?;
    Ok(blake3::hash(&bytes))
}

pub(super) fn preflight(root: &Path, minimum: u64) -> Result<(), HostRefusal> {
    let report = recover_filesystem_store(root, RecoveryAccessMode::ReadOnly)
        .map_err(|err| refusal("WalCorruptionDetected", err.to_string()))?;
    if report.tail_posture != RecoveryTailPosture::Clean {
        return Err(refusal(
            "WalTailNotClean",
            format!("WAL would require repair: {:?}", report.tail_posture),
        ));
    }
    let floor = read_floor(root)?;
    if !report.transactions.is_empty() || floor.is_some() {
        epoch(root)?;
    }
    // Writable recovery rotates writer epochs. Reject a clean but shorter
    // prefix before even that rotation, so restoring the original bytes works.
    let count = report
        .transactions
        .iter()
        .flat_map(|tx| &tx.frames)
        .filter(|frame| frame.header.record_kind == WalRecordKind::TickReceiptRecorded)
        .count();
    let required = minimum.max(floor.map_or(0, |(number, _)| number));
    if u64::try_from(count).unwrap_or(u64::MAX) < required {
        return Err(refusal(
            "WalHistoryDiverged",
            "WAL has fewer tick receipts than verified history",
        ));
    }
    Ok(())
}

// Echo genesis has exactly the same zero-byte segment and writer ledger as a
// first commit truncated to zero bytes. Remember one acknowledged lower bound,
// never a second history. Only Echo replay can establish a valid head.
const FLOOR: &str = "desk-verified-floor";

fn read_floor(root: &Path) -> Result<Option<(u64, [u8; 32])>, HostRefusal> {
    let bytes = match fs::read(root.join(FLOOR)) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(error(&err)),
    };
    let (number, hash) = bytes
        .split_at_checked(8)
        .ok_or_else(|| refusal("InvalidFloor", "verified floor truncated"))?;
    let number = u64::from_be_bytes(
        number
            .try_into()
            .map_err(|_| refusal("InvalidFloor", "invalid tick"))?,
    );
    let hash = hash
        .try_into()
        .map_err(|_| refusal("InvalidFloor", "invalid commit hash"))?;
    Ok(Some((number, hash)))
}

pub(super) fn check_and_advance(
    root: &Path,
    view: &ProjectProjection,
    minimum: u64,
) -> Result<(), HostRefusal> {
    let tick = view.head.worldline_tick;
    let path = root.join(FLOOR);
    let saved = if let Some((number, hash)) = read_floor(root)? {
        if !view
            .ticks
            .iter()
            .any(|row| row.worldline_tick == number && row.commit_hash == hash)
        {
            return Err(refusal(
                "WalHistoryDiverged",
                "verified commit missing from WAL",
            ));
        }
        number
    } else {
        0
    };
    if tick < minimum {
        return Err(refusal(
            "WalHistoryDiverged",
            "history precedes previously verified tick",
        ));
    }
    if saved == tick {
        return Ok(());
    }
    let hash = view
        .head
        .commit_hash
        .ok_or_else(|| refusal("MissingCommit", "missing head hash"))?;
    let (mut file, tmp) = PendingFloor::create(root)?;
    file.write_all(&tick.to_be_bytes())
        .map_err(|err| error(&err))?;
    file.write_all(&hash).map_err(|err| error(&err))?;
    file.sync_all().map_err(|err| error(&err))?;
    tmp.publish(&path)?;
    fs::File::open(root)
        .and_then(|dir| dir.sync_all())
        .map_err(|err| error(&err))
}

// A crash can leave a staging file. Never overwrite it or depend on its
// removal for the next writer to make progress, even if the OS reuses a PID.
struct PendingFloor(Option<PathBuf>);

impl PendingFloor {
    fn create(root: &Path) -> Result<(fs::File, Self), HostRefusal> {
        for suffix in 0..64 {
            let path = root.join(format!(
                ".desk-verified-floor.{}.{suffix}.tmp",
                std::process::id()
            ));
            match fs::File::create_new(&path) {
                Ok(file) => return Ok((file, Self(Some(path)))),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => (),
                Err(err) => return Err(error(&err)),
            }
        }
        Err(refusal(
            "WalGuardError",
            "no free staging file for verified floor",
        ))
    }

    fn publish(mut self, destination: &Path) -> Result<(), HostRefusal> {
        let path = self
            .0
            .as_ref()
            .ok_or_else(|| refusal("WalGuardError", "no staged floor"))?;
        fs::rename(path, destination).map_err(|err| error(&err))?;
        self.0 = None;
        Ok(())
    }
}

impl Drop for PendingFloor {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}
