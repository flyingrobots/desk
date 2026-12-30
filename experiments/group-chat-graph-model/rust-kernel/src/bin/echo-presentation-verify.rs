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
    AnchorOriginKind, AnchorPolicy, PrerequisiteOrder, SubjectHistoricalAnchorV1,
    TrustedVerificationPolicyV1, VERIFICATION_POLICY_SCHEMA_V1, VERIFICATION_REPORT_SCHEMA_V1,
    VerificationVerdict, verify_bundle_against_policy,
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

fn write_stdout_line(out: &mut impl Write, text: &str) -> Result<bool, io::Error> {
    match writeln!(out, "{text}") {
        Ok(()) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(err) => Err(err),
    }
}

fn finish_stdout(out: &mut impl Write) -> Result<(), io::Error> {
    match out.flush() {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err),
    }
}

fn split_output_mode_flags(args: &[String]) -> (bool, Vec<String>) {
    let mut human = false;
    let mut rest = Vec::with_capacity(args.len());
    for arg in args {
        match arg.as_str() {
            "--human" | "--humanize" => human = true,
            "--json" => human = false,
            _ => rest.push(arg.clone()),
        }
    }
    (human, rest)
}

fn next_value_arg<'a>(
    args: &'a [String],
    index: usize,
    flag: &str,
    value_hint: &str,
) -> Result<&'a str, String> {
    let Some(val) = args.get(index.saturating_add(1)) else {
        return Err(format!("missing {value_hint} after {flag}"));
    };
    if val.starts_with('-') {
        return Err(format!(
            "missing {value_hint} after {flag} (found flag '{val}')"
        ));
    }
    Ok(val.as_str())
}

fn parse_hex32(hex_s: &str, label: &str) -> Result<[u8; 32], String> {
    let bytes = hex::decode(hex_s).map_err(|e| format!("invalid hex in {label}: {e}"))?;
    <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| {
        format!(
            "{label} must be 32 bytes (64 hex chars), got {}",
            hex_s.len()
        )
    })
}

fn parse_external_anchor_spec(
    spec: &str,
    worldline_label: &str,
) -> Result<SubjectHistoricalAnchorV1, String> {
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() != 3 {
        return Err(format!(
            "invalid {worldline_label} anchor '{spec}': expected <frontier_tick>:<tip_state_root_hex>:<tip_commit_hash_hex>"
        ));
    }
    let tick: u64 = parts[0]
        .parse()
        .map_err(|e| format!("invalid frontier_tick in {worldline_label} anchor: {e}"))?;
    let root = parse_hex32(parts[1], &format!("{worldline_label} state_root"))?;
    let commit = parse_hex32(parts[2], &format!("{worldline_label} commit_hash"))?;
    Ok(SubjectHistoricalAnchorV1 {
        anchor_provenance: format!("external_historical_commitment:{worldline_label}@tick-{tick}"),
        anchor_origin: AnchorOriginKind::ExternalHistoricalCommitment,
        expected_frontier_tick: tick,
        expected_tip_state_root: root,
        expected_tip_commit_hash: commit,
    })
}

fn parse_director_clock_steps(spec: &str) -> Result<Vec<u64>, String> {
    let mut steps = Vec::new();
    for raw in spec.split(',') {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("empty entry in --director-clock-ms".to_owned());
        }
        let ms: u64 = trimmed
            .parse()
            .map_err(|e| format!("invalid millisecond integer '{trimmed}': {e}"))?;
        if let Some(&prev) = steps.last()
            && ms <= prev
        {
            return Err(format!(
                "--director-clock-ms steps must be strictly increasing ({prev} -> {ms})"
            ));
        }
        steps.push(ms);
    }
    if steps.is_empty() {
        return Err("--director-clock-ms requires at least one millisecond value".to_owned());
    }
    Ok(steps)
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let (human, args) = split_output_mode_flags(&raw_args);

    if args.is_empty() {
        emit_error(
            human,
            "usage.missing_subcommand",
            "missing subcommand (expected 'mint-policy' or 'verify'; pass --help for usage)",
        );
        return ExitCode::from(2);
    }
    if args.len() == 1 && args[0] == "--schema" {
        return match emit_schemas() {
            Ok(()) => ExitCode::from(0),
            Err(err) => {
                emit_error(human, "io.stdout_failed", &err.to_string());
                ExitCode::from(1)
            }
        };
    }
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return match emit_help(human, None) {
            Ok(()) => ExitCode::from(0),
            Err(err) => {
                emit_error(human, "io.stdout_failed", &err.to_string());
                ExitCode::from(1)
            }
        };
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

#[expect(
    clippy::too_many_lines,
    reason = "parses mint-policy CLI flags including request_id, clock trajectory, arrival-order, subject-only, and external historical commitment anchors"
)]
fn run_mint_policy(args: &[String], human: bool) -> ExitCode {
    let mut out_path: Option<PathBuf> = None;
    let mut session_id = DEFAULT_VERIFY_SESSION_ID.to_owned();
    let mut request_id = "req-scene-04-verify".to_owned();
    let mut director_clock_steps = vec![23_600_u64];
    let mut include_anchors = true;
    let mut subject_only = false;
    let mut arrival_order = PrerequisiteOrder::EvidenceFirst;
    let mut external_chat_anchor: Option<SubjectHistoricalAnchorV1> = None;
    let mut external_director_anchor: Option<SubjectHistoricalAnchorV1> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                return match emit_help(human, Some("mint-policy")) {
                    Ok(()) => ExitCode::from(0),
                    Err(err) => {
                        emit_error(human, "io.stdout_failed", &err.to_string());
                        ExitCode::from(1)
                    }
                };
            }
            "--schema" => {
                return match emit_schemas() {
                    Ok(()) => ExitCode::from(0),
                    Err(err) => {
                        emit_error(human, "io.stdout_failed", &err.to_string());
                        ExitCode::from(1)
                    }
                };
            }
            "--out" => {
                let val = match next_value_arg(args, i, "--out", "path") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                out_path = Some(PathBuf::from(val));
                i = i.saturating_add(2);
            }
            "--session-id" => {
                let val = match next_value_arg(args, i, "--session-id", "value") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                val.clone_into(&mut session_id);
                i = i.saturating_add(2);
            }
            "--request-id" => {
                let val = match next_value_arg(args, i, "--request-id", "value") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                val.clone_into(&mut request_id);
                i = i.saturating_add(2);
            }
            "--director-clock-ms" => {
                let val = match next_value_arg(args, i, "--director-clock-ms", "ms[,ms...]") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                match parse_director_clock_steps(val) {
                    Ok(steps) => director_clock_steps = steps,
                    Err(msg) => {
                        emit_error(human, "usage.invalid_director_clock", &msg);
                        return ExitCode::from(2);
                    }
                }
                i = i.saturating_add(2);
            }
            "--arrival-order" => {
                let val = match next_value_arg(args, i, "--arrival-order", "value") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                match val {
                    "evidence-first" | "evidence_first" => {
                        arrival_order = PrerequisiteOrder::EvidenceFirst;
                    }
                    "time-first" | "due-time-first" | "due_time_first" => {
                        arrival_order = PrerequisiteOrder::DueTimeFirst;
                    }
                    other => {
                        emit_error(
                            human,
                            "usage.invalid_arrival_order",
                            &format!(
                                "invalid --arrival-order '{other}' (expected 'evidence-first' or 'time-first')"
                            ),
                        );
                        return ExitCode::from(2);
                    }
                }
                i = i.saturating_add(2);
            }
            "--without-historical-anchors" => {
                include_anchors = false;
                i = i.saturating_add(1);
            }
            "--subject-anchor-only" => {
                subject_only = true;
                i = i.saturating_add(1);
            }
            "--external-chat-anchor" => {
                let val = match next_value_arg(
                    args,
                    i,
                    "--external-chat-anchor",
                    "<tick>:<root_hex>:<commit_hex>",
                ) {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                match parse_external_anchor_spec(val, "w_chat") {
                    Ok(a) => external_chat_anchor = Some(a),
                    Err(msg) => {
                        emit_error(human, "usage.invalid_external_anchor", &msg);
                        return ExitCode::from(2);
                    }
                }
                i = i.saturating_add(2);
            }
            "--external-director-anchor" => {
                let val = match next_value_arg(
                    args,
                    i,
                    "--external-director-anchor",
                    "<tick>:<root_hex>:<commit_hex>",
                ) {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                match parse_external_anchor_spec(val, "w_director") {
                    Ok(a) => external_director_anchor = Some(a),
                    Err(msg) => {
                        emit_error(human, "usage.invalid_external_anchor", &msg);
                        return ExitCode::from(2);
                    }
                }
                i = i.saturating_add(2);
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

    let has_external = external_chat_anchor.is_some() || external_director_anchor.is_some();
    let anchor_mode = if has_external || !include_anchors {
        AnchorPolicy::Unanchored
    } else if subject_only {
        AnchorPolicy::SubjectOnly
    } else if arrival_order == PrerequisiteOrder::EvidenceFirst {
        AnchorPolicy::Anchored
    } else {
        AnchorPolicy::AnchoredWithOrder(arrival_order)
    };

    let mut policy = match TrustedVerificationPolicyV1::mint_scene_04_with_trajectory(
        &session_id,
        anchor_mode,
        &request_id,
        &director_clock_steps,
    ) {
        Ok(p) => p,
        Err(msg) => {
            emit_error(human, "policy.mint_failed", &msg);
            return ExitCode::from(1);
        }
    };
    if has_external {
        policy.expected_subject_tip_anchor = external_chat_anchor;
        policy.expected_director_tip_anchor = external_director_anchor;
    }

    let anchors_included = policy.expected_subject_tip_anchor.is_some()
        || policy.expected_director_tip_anchor.is_some();
    let dual_anchors_included = policy.expected_subject_tip_anchor.is_some()
        && policy.expected_director_tip_anchor.is_some();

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
    let text = if human {
        format!(
            "Minted {} ({} bytes, dual_anchors={}, blake3={}) -> {}",
            VERIFICATION_POLICY_SCHEMA_V1,
            bytes.len(),
            dual_anchors_included,
            &digest_hex[..16],
            dest.display()
        )
    } else {
        serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_MINTED, "version": SCHEMA_VERSION },
            "kind": "policy_minted",
            "policy_schema": VERIFICATION_POLICY_SCHEMA_V1,
            "session_id": session_id,
            "historical_anchors_included": anchors_included,
            "dual_world_anchors_included": dual_anchors_included,
            "byte_len": bytes.len(),
            "policy_digest_hex": digest_hex,
            "out_path": dest.to_string_lossy(),
        })
        .to_string()
    };
    if let Err(err) = write_stdout_line(&mut out, &text).and_then(|_| finish_stdout(&mut out)) {
        emit_error(human, "io.stdout_failed", &err.to_string());
        return ExitCode::from(1);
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

#[expect(
    clippy::too_many_lines,
    reason = "parses verify subcommand flags, runs 9-check verification, and handles stdout errors"
)]
fn run_verify(args: &[String], human: bool) -> ExitCode {
    let mut policy_path: Option<PathBuf> = None;
    let mut bundle_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                return match emit_help(human, Some("verify")) {
                    Ok(()) => ExitCode::from(0),
                    Err(err) => {
                        emit_error(human, "io.stdout_failed", &err.to_string());
                        ExitCode::from(1)
                    }
                };
            }
            "--schema" => {
                return match emit_schemas() {
                    Ok(()) => ExitCode::from(0),
                    Err(err) => {
                        emit_error(human, "io.stdout_failed", &err.to_string());
                        ExitCode::from(1)
                    }
                };
            }
            "--policy" => {
                let val = match next_value_arg(args, i, "--policy", "path") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                policy_path = Some(PathBuf::from(val));
                i = i.saturating_add(2);
            }
            "--bundle" => {
                let val = match next_value_arg(args, i, "--bundle", "path") {
                    Ok(v) => v,
                    Err(msg) => {
                        emit_error(human, "usage.missing_arg", &msg);
                        return ExitCode::from(2);
                    }
                };
                bundle_path = Some(PathBuf::from(val));
                i = i.saturating_add(2);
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
    let write_res: Result<(), io::Error> = (|| {
        if human {
            let scope = report.verified_claim_scope.as_deref().unwrap_or("none");
            if !write_stdout_line(
                &mut out,
                &format!(
                    "Verdict: {} (wal_recovery={}, replay_self_consistent={}, causal_protocol={}, historical_anchors={}, claim_scope={}, authenticated_historical_performance={})",
                    report.verdict.as_str(),
                    report.original_wal_recovery_passed,
                    report.replay_self_consistent,
                    report.causal_protocol_verified,
                    report.historical_anchor_verified,
                    scope,
                    report.authenticated_historical_performance
                ),
            )? {
                return Ok(());
            }
            for c in &report.checks {
                if !write_stdout_line(
                    &mut out,
                    &format!(
                        "  [{}] {} :: {} — {}",
                        c.ordinal, c.check_id, c.status, c.summary
                    ),
                )? {
                    return Ok(());
                }
            }
            if let Some(fail) = &report.first_failure {
                let _ = write_stdout_line(
                    &mut out,
                    &format!(
                        "  First failure: {} ({}) expected={} observed={} :: {}",
                        fail.check_id, fail.field, fail.expected, fail.observed, fail.detail
                    ),
                )?;
            }
        } else {
            let line = serde_json::json!({
                "_schema": { "id": SCHEMA_CLI_REPORT, "version": SCHEMA_VERSION },
                "kind": "verification_report",
                "verdict": report.verdict,
                "report": report,
            });
            let _ = write_stdout_line(&mut out, &line.to_string())?;
        }
        finish_stdout(&mut out)
    })();

    if let Err(err) = write_res {
        emit_error(human, "io.stdout_failed", &err.to_string());
        return ExitCode::from(1);
    }

    if report.verdict == VerificationVerdict::Verified {
        ExitCode::from(0)
    } else {
        ExitCode::from(1)
    }
}

fn emit_compact_schema_line(out: &mut impl Write, raw_json: &str) -> Result<bool, io::Error> {
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw_json) {
        write_stdout_line(out, &parsed.to_string())
    } else {
        Ok(true)
    }
}

fn emit_help(human: bool, subcommand: Option<&str>) -> Result<(), io::Error> {
    let mut out = io::stdout().lock();
    if human {
        let text = match subcommand {
            Some("mint-policy") => format!(
                "echo-presentation-verify mint-policy — mint an out-of-band Gate A.1 verification policy\n\
                 Usage: echo-presentation-verify mint-policy --out <policy.cbor> [--session-id <id>] [--request-id <id>] [--director-clock-ms <ms[,ms...]>] [--arrival-order <evidence-first|time-first>] [--subject-anchor-only] [--without-historical-anchors] [--external-chat-anchor <tick>:<root>:<commit>] [--external-director-anchor <tick>:<root>:<commit>] [--json] [--human]\n\
                 Default --session-id: {DEFAULT_VERIFY_SESSION_ID}"
            ),
            Some("verify") => "echo-presentation-verify verify — run all 9 non-suppressing cross-worldline checks on a WAL bundle\n\
                 Usage: echo-presentation-verify verify --policy <policy.cbor> --bundle <bundle-file-or-dir> [--json] [--human]".to_owned(),
            _ => "echo-presentation-verify — standalone 9-check offline verifier for Echo Gate A.1 bundles\n\n\
                 Subcommands:\n  \
                 mint-policy --out <policy.cbor> [--session-id <id>] [--request-id <id>] [--director-clock-ms <ms[,ms...]>] [--arrival-order <evidence-first|time-first>] [--subject-anchor-only] [--without-historical-anchors]\n  \
                 verify --policy <policy.cbor> --bundle <bundle-file-or-dir> [--json] [--human]".to_owned(),
        };
        let _ = write_stdout_line(&mut out, &text)?;
        return finish_stdout(&mut out);
    }

    let (description, flags): (&str, &[&str]) = match subcommand {
        Some("mint-policy") => (
            "Mint an out-of-band TrustedVerificationPolicyV1 canonical CBOR file without reading an untrusted bundle.",
            &[
                "--out",
                "--session-id",
                "--request-id",
                "--director-clock-ms",
                "--arrival-order",
                "--subject-anchor-only",
                "--without-historical-anchors",
                "--external-chat-anchor",
                "--external-director-anchor",
                "--json",
                "--human",
                "--humanize",
                "--schema",
                "--help",
                "-h",
            ],
        ),
        Some("verify") => (
            "Execute all 9 non-suppressing cross-worldline Gate A.1 verification checks on a portable WAL evidence bundle.",
            &[
                "--policy",
                "--bundle",
                "--json",
                "--human",
                "--humanize",
                "--schema",
                "--help",
                "-h",
            ],
        ),
        _ => (
            "Standalone 9-check offline verifier and out-of-band policy minter for Echo Gate A.1 WAL evidence bundles.",
            &[
                "--json",
                "--human",
                "--humanize",
                "--schema",
                "--help",
                "-h",
            ],
        ),
    };

    let line = match subcommand {
        Some(sub) => serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_HELP, "version": SCHEMA_VERSION },
            "kind": "help",
            "program": "echo-presentation-verify",
            "description": description,
            "subcommand": sub,
            "default_session_id": DEFAULT_VERIFY_SESSION_ID,
            "report_schema": VERIFICATION_REPORT_SCHEMA_V1,
            "subcommands": ["mint-policy", "verify"],
            "flags": flags,
            "exit_codes": { "0": "VERIFIED (or mint-policy/help/schema ok)", "1": "REJECTED / INCOMPLETE / UNSUPPORTED / IO error", "2": "usage error" },
        }),
        None => serde_json::json!({
            "_schema": { "id": SCHEMA_CLI_HELP, "version": SCHEMA_VERSION },
            "kind": "help",
            "program": "echo-presentation-verify",
            "description": description,
            "default_session_id": DEFAULT_VERIFY_SESSION_ID,
            "report_schema": VERIFICATION_REPORT_SCHEMA_V1,
            "subcommands": ["mint-policy", "verify"],
            "flags": flags,
            "exit_codes": { "0": "VERIFIED (or mint-policy/help/schema ok)", "1": "REJECTED / INCOMPLETE / UNSUPPORTED / IO error", "2": "usage error" },
        }),
    };
    if !write_stdout_line(&mut out, &line.to_string())? {
        return Ok(());
    }
    let schemas_to_emit: &[&str] = match subcommand {
        Some("mint-policy") => &[RAW_SCHEMA_MINTED, RAW_SCHEMA_ERROR],
        Some("verify") => &[RAW_SCHEMA_REPORT, RAW_SCHEMA_ERROR],
        _ => &[RAW_SCHEMA_REPORT, RAW_SCHEMA_MINTED, RAW_SCHEMA_ERROR],
    };
    for raw in schemas_to_emit {
        if !emit_compact_schema_line(&mut out, raw)? {
            return Ok(());
        }
    }
    finish_stdout(&mut out)
}

fn emit_schemas() -> Result<(), io::Error> {
    let mut out = io::stdout().lock();
    for raw in [
        RAW_SCHEMA_REPORT,
        RAW_SCHEMA_MINTED,
        RAW_SCHEMA_ERROR,
        RAW_SCHEMA_HELP,
    ] {
        if !emit_compact_schema_line(&mut out, raw)? {
            return Ok(());
        }
    }
    finish_stdout(&mut out)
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
