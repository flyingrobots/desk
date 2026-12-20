//! Standalone `echo-presentation-verify` CLI (`flyingrobots/desk#133`, Gate A.1 `A.1.7`).
//!
//! Emits JSON Lines by default (`CLI_OUTPUT.md`), with `--human` (`--humanize`) for prose and
//! `--schema` for self-describing JSON Schemas. Exits `0` iff `verdict == "VERIFIED"`.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use group_chat_kernel::portable_bundle::DEFAULT_VERIFY_SESSION_ID;
use group_chat_kernel::verifier::{
    AnchorPolicy, TrustedVerificationPolicyV1, VERIFICATION_POLICY_SCHEMA_V1,
    VERIFICATION_REPORT_SCHEMA_V1, VerificationVerdict, verify_bundle_against_policy,
};

const SCHEMA_CLI_REPORT: &str = "desk.exp.presentation_verify.report";
const SCHEMA_CLI_MINTED: &str = "desk.exp.presentation_verify.policy_minted";
const SCHEMA_CLI_ERROR: &str = "desk.exp.presentation_verify.error";
const SCHEMA_CLI_HELP: &str = "desk.exp.presentation_verify.help";
const SCHEMA_VERSION: &str = "1.0.0";

const RAW_SCHEMA_REPORT: &str =
    include_str!("../../../schemas/presentation-verify-report.schema.json");
const RAW_SCHEMA_MINTED: &str =
    include_str!("../../../schemas/presentation-verify-policy-minted.schema.json");
const RAW_SCHEMA_ERROR: &str =
    include_str!("../../../schemas/presentation-verify-error.schema.json");
const RAW_SCHEMA_HELP: &str = include_str!("../../../schemas/presentation-verify-help.schema.json");

fn resolve_human_flag(args: &[String]) -> bool {
    let mut human = false;
    for arg in args {
        match arg.as_str() {
            "--human" | "--humanize" => human = true,
            "--json" => human = false,
            _ => {}
        }
    }
    human
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let human = resolve_human_flag(&args);

    if args.iter().any(|a| a == "--schema") {
        emit_schemas();
        return ExitCode::from(0);
    }
    if args.is_empty() {
        emit_help(human, None);
        return ExitCode::from(0);
    }
    if args[0] == "--help" || args[0] == "-h" {
        emit_help(human, None);
        return ExitCode::from(0);
    }
    if args.len() >= 2 && args[1..].iter().any(|a| a == "--help" || a == "-h") {
        match args[0].as_str() {
            "mint-policy" | "verify" => {
                emit_help(human, Some(args[0].as_str()));
                return ExitCode::from(0);
            }
            _ => {}
        }
    }

    match args[0].as_str() {
        "mint-policy" => run_mint_policy(&args[1..], human),
        "verify" => run_verify(&args[1..], human),
        other => {
            emit_error(
                human,
                "usage.unknown_subcommand",
                &format!("unknown subcommand '{other}' (expected 'mint-policy' or 'verify')"),
            );
            ExitCode::from(2)
        }
    }
}

fn run_mint_policy(args: &[String], human: bool) -> ExitCode {
    let mut out_path: Option<PathBuf> = None;
    let mut session_id = DEFAULT_VERIFY_SESSION_ID.to_owned();
    let mut include_anchors = true;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                let Some(val) = args.get(i + 1) else {
                    emit_error(human, "usage.missing_arg", "missing path after --out");
                    return ExitCode::from(2);
                };
                out_path = Some(PathBuf::from(val));
                i += 2;
            }
            "--session-id" => {
                let Some(val) = args.get(i + 1) else {
                    emit_error(
                        human,
                        "usage.missing_arg",
                        "missing value after --session-id",
                    );
                    return ExitCode::from(2);
                };
                session_id.clone_from(val);
                i += 2;
            }
            "--without-historical-anchors" => {
                include_anchors = false;
                i += 1;
            }
            "--json" | "--human" | "--humanize" => {
                i += 1;
            }
            unknown => {
                emit_error(
                    human,
                    "usage.unknown_flag",
                    &format!("unknown mint-policy flag '{unknown}'"),
                );
                return ExitCode::from(2);
            }
        }
    }

    let Some(dest) = out_path else {
        emit_error(
            human,
            "usage.missing_out",
            "mint-policy requires --out <path>",
        );
        return ExitCode::from(2);
    };

    let anchor_mode = if include_anchors {
        AnchorPolicy::Anchored
    } else {
        AnchorPolicy::Unanchored
    };
    let policy =
        match TrustedVerificationPolicyV1::mint_scene_04_out_of_band(&session_id, anchor_mode) {
            Ok(p) => p,
            Err(msg) => {
                emit_error(human, "policy.mint_failed", &msg);
                return ExitCode::from(1);
            }
        };
    let bytes = match policy.to_canonical_cbor() {
        Ok(b) => b,
        Err(msg) => {
            emit_error(human, "policy.encode_failed", &msg);
            return ExitCode::from(1);
        }
    };
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
        && let Err(err) = fs::create_dir_all(parent)
    {
        emit_error(human, "io.mkdir_failed", &err.to_string());
        return ExitCode::from(1);
    }
    if let Err(err) = fs::write(&dest, &bytes) {
        emit_error(human, "io.write_failed", &err.to_string());
        return ExitCode::from(1);
    }

    let digest_hex = blake3::hash(&bytes).to_hex().to_string();
    let mut out = io::stdout().lock();
    if human {
        let _ = writeln!(
            out,
            "Minted {} ({} bytes, blake3={}) -> {}",
            VERIFICATION_POLICY_SCHEMA_V1,
            bytes.len(),
            &digest_hex[..16],
            dest.display()
        );
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_MINTED, "version": SCHEMA_VERSION },
            "kind": "policy_minted",
            "policy_schema": VERIFICATION_POLICY_SCHEMA_V1,
            "session_id": session_id,
            "historical_anchors_included": include_anchors,
            "byte_len": bytes.len(),
            "policy_digest_hex": digest_hex,
            "out_path": dest.to_string_lossy(),
        });
        let _ = writeln!(out, "{line}");
    }
    ExitCode::from(0)
}

fn resolve_bundle_file(path: &Path) -> Result<PathBuf, String> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if path.is_dir() {
        for candidate in ["bundle.cbor", "honest.bundle.cbor"] {
            let p = path.join(candidate);
            if p.is_file() {
                return Ok(p);
            }
        }
        return Err(format!(
            "directory '{}' contains neither bundle.cbor nor honest.bundle.cbor",
            path.display()
        ));
    }
    let with_ext = PathBuf::from(format!("{}.bundle.cbor", path.display()));
    if with_ext.is_file() {
        return Ok(with_ext);
    }
    Err(format!("bundle path '{}' not found", path.display()))
}

fn run_verify(args: &[String], human: bool) -> ExitCode {
    let mut policy_path: Option<PathBuf> = None;
    let mut bundle_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--policy" => {
                let Some(val) = args.get(i + 1) else {
                    emit_error(human, "usage.missing_arg", "missing path after --policy");
                    return ExitCode::from(2);
                };
                policy_path = Some(PathBuf::from(val));
                i += 2;
            }
            "--bundle" => {
                let Some(val) = args.get(i + 1) else {
                    emit_error(human, "usage.missing_arg", "missing path after --bundle");
                    return ExitCode::from(2);
                };
                bundle_path = Some(PathBuf::from(val));
                i += 2;
            }
            "--json" | "--human" | "--humanize" => {
                i += 1;
            }
            unknown => {
                emit_error(
                    human,
                    "usage.unknown_flag",
                    &format!("unknown verify flag '{unknown}'"),
                );
                return ExitCode::from(2);
            }
        }
    }

    let Some(pol_p) = policy_path else {
        emit_error(
            human,
            "usage.missing_policy",
            "verify requires --policy <path>",
        );
        return ExitCode::from(2);
    };
    let Some(bun_arg) = bundle_path else {
        emit_error(
            human,
            "usage.missing_bundle",
            "verify requires --bundle <path>",
        );
        return ExitCode::from(2);
    };

    let policy_bytes = match fs::read(&pol_p) {
        Ok(b) => b,
        Err(err) => {
            emit_error(
                human,
                "io.read_policy_failed",
                &format!("failed to read policy '{}': {err}", pol_p.display()),
            );
            return ExitCode::from(1);
        }
    };
    let resolved_bundle = match resolve_bundle_file(&bun_arg) {
        Ok(p) => p,
        Err(msg) => {
            emit_error(human, "io.read_bundle_failed", &msg);
            return ExitCode::from(1);
        }
    };
    let bundle_bytes = match fs::read(&resolved_bundle) {
        Ok(b) => b,
        Err(err) => {
            emit_error(
                human,
                "io.read_bundle_failed",
                &format!(
                    "failed to read bundle '{}': {err}",
                    resolved_bundle.display()
                ),
            );
            return ExitCode::from(1);
        }
    };

    let report = verify_bundle_against_policy(&policy_bytes, &bundle_bytes);
    let mut out = io::stdout().lock();
    if human {
        let _ = writeln!(
            out,
            "Verdict: {} (original_wal_recovery={}, independent_reexecution={}, historical_anchor={})",
            report.verdict.as_str(),
            report.original_wal_recovery_passed,
            report.independent_reexecution_passed,
            report.historical_anchor_verified
        );
        for c in &report.checks {
            let _ = writeln!(
                out,
                "  [{}] {} :: {} — {}",
                c.ordinal, c.check_id, c.status, c.summary
            );
        }
        if let Some(fail) = &report.first_failure {
            let _ = writeln!(
                out,
                "  First failure: {} ({}) expected={} observed={} :: {}",
                fail.check_id, fail.field, fail.expected, fail.observed, fail.detail
            );
        }
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_REPORT, "version": SCHEMA_VERSION },
            "kind": "verification_report",
            "verdict": report.verdict,
            "report": report,
        });
        let _ = writeln!(out, "{line}");
    }

    if report.verdict == VerificationVerdict::Verified {
        ExitCode::from(0)
    } else {
        ExitCode::from(1)
    }
}

fn emit_compact_schema_line(out: &mut impl Write, raw_json: &str) {
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw_json) {
        let _ = writeln!(out, "{parsed}");
    }
}

fn emit_help(human: bool, subcommand: Option<&str>) {
    let mut out = io::stdout().lock();
    if human {
        match subcommand {
            Some("mint-policy") => {
                let _ = writeln!(
                    out,
                    "echo-presentation-verify mint-policy --out <policy.cbor> [--session-id <id>] [--without-historical-anchors] [--json] [--human]\n\
                     Default --session-id: {DEFAULT_VERIFY_SESSION_ID}"
                );
            }
            Some("verify") => {
                let _ = writeln!(
                    out,
                    "echo-presentation-verify verify --policy <policy.cbor> --bundle <bundle-file-or-dir> [--json] [--human]"
                );
            }
            _ => {
                let _ = writeln!(
                    out,
                    "echo-presentation-verify — standalone offline verifier for Echo Gate A.1 bundles\n\n\
                     Subcommands:\n  \
                     mint-policy --out <policy.cbor> [--session-id <id>] [--without-historical-anchors] (default --session-id: {DEFAULT_VERIFY_SESSION_ID})\n  \
                     verify --policy <policy.cbor> --bundle <bundle-file-or-dir> [--json] [--human]"
                );
            }
        }
    } else {
        let line = match subcommand {
            Some(sub) => serde_json::json!({
                "_schema": { "id": SCHEMA_CLI_HELP, "version": SCHEMA_VERSION },
                "kind": "help",
                "program": "echo-presentation-verify",
                "subcommand": sub,
                "default_session_id": DEFAULT_VERIFY_SESSION_ID,
                "report_schema": VERIFICATION_REPORT_SCHEMA_V1,
                "subcommands": ["mint-policy", "verify"],
                "flags": ["--policy", "--bundle", "--out", "--session-id", "--without-historical-anchors", "--json", "--human", "--schema", "--help"],
                "exit_codes": { "0": "VERIFIED (or mint-policy/help/schema ok)", "1": "REJECTED / INCOMPLETE / UNSUPPORTED / IO error", "2": "usage error" },
            }),
            None => serde_json::json!({
                "_schema": { "id": SCHEMA_CLI_HELP, "version": SCHEMA_VERSION },
                "kind": "help",
                "program": "echo-presentation-verify",
                "default_session_id": DEFAULT_VERIFY_SESSION_ID,
                "report_schema": VERIFICATION_REPORT_SCHEMA_V1,
                "subcommands": ["mint-policy", "verify"],
                "flags": ["--policy", "--bundle", "--out", "--session-id", "--without-historical-anchors", "--json", "--human", "--schema", "--help"],
                "exit_codes": { "0": "VERIFIED (or mint-policy/help/schema ok)", "1": "REJECTED / INCOMPLETE / UNSUPPORTED / IO error", "2": "usage error" },
            }),
        };
        let _ = writeln!(out, "{line}");
        match subcommand {
            Some("mint-policy") => {
                emit_compact_schema_line(&mut out, RAW_SCHEMA_MINTED);
                emit_compact_schema_line(&mut out, RAW_SCHEMA_ERROR);
            }
            Some("verify") => {
                emit_compact_schema_line(&mut out, RAW_SCHEMA_REPORT);
                emit_compact_schema_line(&mut out, RAW_SCHEMA_ERROR);
            }
            _ => {}
        }
    }
}

fn emit_schemas() {
    let mut out = io::stdout().lock();
    for raw in [
        RAW_SCHEMA_REPORT,
        RAW_SCHEMA_MINTED,
        RAW_SCHEMA_ERROR,
        RAW_SCHEMA_HELP,
    ] {
        emit_compact_schema_line(&mut out, raw);
    }
}

fn emit_error(human: bool, code: &str, message: &str) {
    let mut err = io::stderr().lock();
    if human {
        let _ = writeln!(err, "error [{code}]: {message}");
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_ERROR, "version": SCHEMA_VERSION },
            "kind": "error",
            "code": code,
            "message": message,
        });
        let _ = writeln!(err, "{line}");
    }
}
