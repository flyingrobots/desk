//! JSON-lines stdio host bridge for Desk's authoritative Echo Project runtime.

#![forbid(unsafe_code)]

use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use desk_project_host::{MAX_IPC_LINE_BYTES, ProjectHostSession, handle_ipc_line};
use desk_project_warp::ProjectName;

fn read_bounded_line<R: BufRead>(reader: &mut R, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let cap = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(2);
    let mut buf = Vec::new();
    let n = reader.take(cap).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > limit && !buf.ends_with(b"\n") {
        // Drain the rest of the oversized line without retaining it in memory.
        let mut discard = Vec::new();
        loop {
            discard.clear();
            let drained = reader.take(4096).read_until(b'\n', &mut discard)?;
            if drained == 0 || discard.ends_with(b"\n") {
                break;
            }
        }
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
    }
    Ok(Some(buf))
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(root_arg) = args.next() else {
        let _ = writeln!(
            io::stderr(),
            "usage: desk-project-host <project-root> <project-name>"
        );
        return ExitCode::from(2);
    };
    let Some(name_arg) = args.next() else {
        let _ = writeln!(
            io::stderr(),
            "usage: desk-project-host <project-root> <project-name>"
        );
        return ExitCode::from(2);
    };
    if args.next().is_some() {
        let _ = writeln!(io::stderr(), "unexpected extra arguments");
        return ExitCode::from(2);
    }

    let Some(name_str) = name_arg.to_str() else {
        let _ = writeln!(io::stderr(), "project name must be valid UTF-8");
        return ExitCode::from(2);
    };
    let project = match ProjectName::parse(name_str) {
        Ok(name) => name,
        Err(err) => {
            let _ = writeln!(io::stderr(), "invalid project name: {err}");
            return ExitCode::from(2);
        }
    };

    let mut session = ProjectHostSession::new(PathBuf::from(root_arg), project);
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    while let Ok(Some(raw)) = read_bounded_line(&mut input, MAX_IPC_LINE_BYTES) {
        let reply = if raw.len() > MAX_IPC_LINE_BYTES {
            handle_ipc_line(&mut session, &" ".repeat(MAX_IPC_LINE_BYTES + 1))
        } else {
            let Ok(line) = std::str::from_utf8(&raw) else {
                let err_reply = handle_ipc_line(&mut session, "{");
                if writeln!(out, "{err_reply}").is_err() || out.flush().is_err() {
                    break;
                }
                continue;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            handle_ipc_line(&mut session, trimmed)
        };
        if writeln!(out, "{reply}").is_err() || out.flush().is_err() {
            break;
        }
    }

    session.close();
    ExitCode::SUCCESS
}
