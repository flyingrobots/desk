//! Headless CLI runner for `"Who gets to speak?"`
//!
//! Emits JSON Lines by default (`CLI_OUTPUT.md`), with `--human` for prose tables and `--schema`
//! for self-describing JSON Schemas.

#![forbid(unsafe_code)]

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use group_chat_kernel::fixtures::{build_wallet_walkthrough_universe, run_minimal_race_suite};
use group_chat_kernel::ids::U64Str;

const SCHEMA_STEP: &str = "desk.exp.group_chat.step";
const SCHEMA_SUMMARY: &str = "desk.exp.group_chat.summary";
const SCHEMA_ERROR: &str = "desk.exp.group_chat.error";
const SCHEMA_HELP: &str = "desk.exp.group_chat.help";
const SCHEMA_VERSION: &str = "1.0.0";

const RAW_SCHEMA_STEP: &str = include_str!("../../../schemas/headless-step.schema.json");
const RAW_SCHEMA_SUMMARY: &str = include_str!("../../../schemas/headless-summary.schema.json");
const RAW_SCHEMA_ERROR: &str = include_str!("../../../schemas/headless-error.schema.json");
const RAW_SCHEMA_HELP: &str = include_str!("../../../schemas/headless-help.schema.json");

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut human = false;
    let mut mode = "all".to_owned();
    let mut want_help = false;
    let mut want_schema = false;

    for arg in &args {
        match arg.as_str() {
            "--human" | "--humanize" => human = true,
            "--json" => human = false,
            "--help" | "-h" => want_help = true,
            "--schema" => want_schema = true,
            "--race" => mode = "race".to_owned(),
            "--wallet" => mode = "wallet".to_owned(),
            "--all" => mode = "all".to_owned(),
            unknown => {
                emit_error(
                    human,
                    "usage.unknown_flag",
                    &format!("unknown argument '{unknown}'"),
                );
                return ExitCode::from(2);
            }
        }
    }
    if want_schema {
        emit_schemas();
        return ExitCode::from(0);
    }
    if want_help {
        emit_help(human);
        return ExitCode::from(0);
    }

    if let Err(msg) = run(&mode, human) {
        emit_error(human, "runtime.failure", &msg);
        return ExitCode::from(1);
    }

    ExitCode::from(0)
}

fn run(mode: &str, human: bool) -> Result<(), String> {
    let mut out = io::stdout().lock();

    if mode == "race" || mode == "all" {
        let suite = run_minimal_race_suite().map_err(|e| e.to_string())?;
        let variants = [
            ("completion_first", &suite.completion_first),
            ("human_first", &suite.human_first),
            (
                "same_batch_human_then_bot",
                &suite.same_batch_human_first_array,
            ),
            (
                "same_batch_bot_then_human",
                &suite.same_batch_bot_first_array,
            ),
        ];
        for (variant_name, cuts) in variants {
            if human {
                let _ = writeln!(out, "\n=== Minimal Race Variant: {variant_name} ===");
            }
            for step in cuts {
                if human {
                    let _ = writeln!(
                        out,
                        "  [{}] t={}ms echo_tick={}->{} mutated={} root={}.. :: {}",
                        step.cut_id,
                        step.logical_time_ms,
                        step.echo_tick_before,
                        step.echo_tick_after,
                        step.room_mutated,
                        &step.post_root_hex[..12],
                        step.summary
                    );
                } else {
                    let line = serde_json::json!({
                        "_schema": { "id": SCHEMA_STEP, "version": SCHEMA_VERSION },
                        "kind": "step",
                        "suite": "minimal_race",
                        "variant": variant_name,
                        "cut_id": step.cut_id,
                        "logical_time_ms": step.logical_time_ms,
                        "echo_tick_before": step.echo_tick_before,
                        "echo_tick_after": step.echo_tick_after,
                        "pre_root_hex": step.pre_root_hex,
                        "post_root_hex": step.post_root_hex,
                        "room_mutated": step.room_mutated,
                        "summary": step.summary,
                        "candidate_outcomes": step.candidate_outcomes,
                    });
                    let _ = writeln!(out, "{line}");
                }
            }
        }
    }

    if mode == "wallet" || mode == "all" {
        let universe = build_wallet_walkthrough_universe().map_err(|e| e.to_string())?;
        for wl_id in ["w0", "w1", "w2"] {
            let replay = universe
                .cold_replay_worldline(wl_id)
                .map_err(|e| e.to_string())?;
            if !replay.passed {
                return Err(format!(
                    "cold replay failed on {wl_id}: {:?}",
                    replay.mismatches
                ));
            }
            let branch = &universe.branches[wl_id];
            if human {
                let _ = writeln!(
                    out,
                    "\n=== Wallet Walkthrough Worldline {wl_id} ({}) — {} cuts (cold_replay=PASS) ===",
                    branch.label,
                    branch.cuts.len()
                );
                for cp in &branch.cuts {
                    let s = &cp.decision;
                    let _ = writeln!(
                        out,
                        "  [{}] t={}ms echo={} mutated={} root={}.. :: {}",
                        s.cut_id,
                        s.logical_time_ms,
                        s.echo_tick_after,
                        s.room_mutated,
                        &s.post_root_hex[..12],
                        s.summary
                    );
                }
            } else {
                for cp in &branch.cuts {
                    let s = &cp.decision;
                    let step_line = serde_json::json!({
                        "_schema": { "id": SCHEMA_STEP, "version": SCHEMA_VERSION },
                        "kind": "wallet_cut",
                        "suite": "wallet_walkthrough",
                        "worldline_id": wl_id,
                        "cut_id": s.cut_id,
                        "cut_index": s.cut_index,
                        "logical_time_ms": s.logical_time_ms,
                        "echo_tick_before": s.echo_tick_before,
                        "echo_tick_after": s.echo_tick_after,
                        "pre_root_hex": s.pre_root_hex,
                        "post_root_hex": s.post_root_hex,
                        "room_mutated": s.room_mutated,
                        "summary": s.summary,
                    });
                    let _ = writeln!(out, "{step_line}");
                }
                let tip = &branch.cuts[branch.cuts.len() - 1].decision;
                let line = serde_json::json!({
                    "_schema": { "id": SCHEMA_SUMMARY, "version": SCHEMA_VERSION },
                    "kind": "worldline_summary",
                    "worldline_id": wl_id,
                    "label": branch.label,
                    "cuts_count": U64Str(u64::try_from(branch.cuts.len()).unwrap_or(0)),
                    "tip_cut_id": tip.cut_id,
                    "tip_echo_tick": tip.echo_tick_after,
                    "tip_root_hex": tip.post_root_hex,
                    "cold_replay_passed": replay.passed,
                });
                let _ = writeln!(out, "{line}");
            }
        }
    }

    Ok(())
}

fn emit_help(human: bool) {
    let mut out = io::stdout().lock();
    if human {
        let _ = writeln!(
            out,
            "headless [--all | --race | --wallet] [--human] [--schema] [--help]"
        );
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_HELP, "version": SCHEMA_VERSION },
            "kind": "help",
            "program": "headless",
            "flags": ["--all", "--race", "--wallet", "--human", "--schema", "--help"],
            "exit_codes": { "0": "success", "1": "runtime_failure", "2": "usage_error" }
        });
        let _ = writeln!(out, "{line}");
    }
}

fn emit_schemas() {
    let mut out = io::stdout().lock();
    for raw in [
        RAW_SCHEMA_STEP,
        RAW_SCHEMA_SUMMARY,
        RAW_SCHEMA_ERROR,
        RAW_SCHEMA_HELP,
    ] {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw) {
            let _ = writeln!(out, "{parsed}");
        }
    }
}

fn emit_error(human: bool, code: &str, message: &str) {
    let mut err = io::stderr().lock();
    if human {
        let _ = writeln!(err, "headless error ({code}): {message}");
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_ERROR, "version": SCHEMA_VERSION },
            "kind": "error",
            "code": code,
            "message": message,
        });
        let _ = writeln!(err, "{line}");
    }
}
