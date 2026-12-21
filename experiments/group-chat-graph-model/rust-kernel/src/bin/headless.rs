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
        return match emit_schemas() {
            Ok(()) => ExitCode::from(0),
            Err(err) => {
                emit_error(human, "io.stdout_failed", &err.to_string());
                ExitCode::from(1)
            }
        };
    }
    if want_help {
        return match emit_help(human) {
            Ok(()) => ExitCode::from(0),
            Err(err) => {
                emit_error(human, "io.stdout_failed", &err.to_string());
                ExitCode::from(1)
            }
        };
    }

    if let Err((code, msg)) = run(&mode, human) {
        emit_error(human, code, &msg);
        return ExitCode::from(1);
    }

    ExitCode::from(0)
}

#[expect(
    clippy::too_many_lines,
    reason = "runs deterministic minimal-race and wallet suites and formats JSONL or human output"
)]
fn run(mode: &str, human: bool) -> Result<(), (&'static str, String)> {
    let mut out = io::stdout().lock();

    if mode == "race" || mode == "all" {
        let suite = run_minimal_race_suite().map_err(|e| ("runtime.failure", e.to_string()))?;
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
            if human
                && !write_stdout_line(
                    &mut out,
                    &format!("\n=== Minimal Race Variant: {variant_name} ==="),
                )
                .map_err(|e| ("io.stdout_failed", e.to_string()))?
            {
                return Ok(());
            }
            for step in cuts {
                let text = if human {
                    format!(
                        "  [{}] t={}ms echo_tick={}->{} mutated={} root={}.. :: {}",
                        step.cut_id,
                        step.logical_time_ms,
                        step.echo_tick_before,
                        step.echo_tick_after,
                        step.room_mutated,
                        &step.post_root_hex[..12],
                        step.summary
                    )
                } else {
                    serde_json::json!({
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
                    })
                    .to_string()
                };
                if !write_stdout_line(&mut out, &text)
                    .map_err(|e| ("io.stdout_failed", e.to_string()))?
                {
                    return Ok(());
                }
            }
        }
    }

    if mode == "wallet" || mode == "all" {
        let universe =
            build_wallet_walkthrough_universe().map_err(|e| ("runtime.failure", e.to_string()))?;
        for wl_id in ["w0", "w1", "w2"] {
            let replay = universe
                .cold_replay_worldline(wl_id)
                .map_err(|e| ("runtime.failure", e.to_string()))?;
            if !replay.passed {
                return Err((
                    "runtime.failure",
                    format!("cold replay failed on {wl_id}: {:?}", replay.mismatches),
                ));
            }
            let branch = &universe.branches[wl_id];
            if human {
                if !write_stdout_line(
                    &mut out,
                    &format!(
                        "\n=== Wallet Walkthrough Worldline {wl_id} ({}) — {} cuts (cold_replay=PASS) ===",
                        branch.label,
                        branch.cuts.len()
                    ),
                )
                .map_err(|e| ("io.stdout_failed", e.to_string()))?
                {
                    return Ok(());
                }
                for cp in &branch.cuts {
                    let s = &cp.decision;
                    let text = format!(
                        "  [{}] t={}ms echo={} mutated={} root={}.. :: {}",
                        s.cut_id,
                        s.logical_time_ms,
                        s.echo_tick_after,
                        s.room_mutated,
                        &s.post_root_hex[..12],
                        s.summary
                    );
                    if !write_stdout_line(&mut out, &text)
                        .map_err(|e| ("io.stdout_failed", e.to_string()))?
                    {
                        return Ok(());
                    }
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
                        "cut_index": U64Str(u64::try_from(s.cut_index).unwrap_or(0)),
                        "logical_time_ms": s.logical_time_ms,
                        "echo_tick_before": s.echo_tick_before,
                        "echo_tick_after": s.echo_tick_after,
                        "pre_root_hex": s.pre_root_hex,
                        "post_root_hex": s.post_root_hex,
                        "room_mutated": s.room_mutated,
                        "summary": s.summary,
                    });
                    if !write_stdout_line(&mut out, &step_line.to_string())
                        .map_err(|e| ("io.stdout_failed", e.to_string()))?
                    {
                        return Ok(());
                    }
                }
                let tip = &branch.cuts[branch.cuts.len().saturating_sub(1)].decision;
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
                if !write_stdout_line(&mut out, &line.to_string())
                    .map_err(|e| ("io.stdout_failed", e.to_string()))?
                {
                    return Ok(());
                }
            }
        }
    }

    finish_stdout(&mut out).map_err(|e| ("io.stdout_failed", e.to_string()))
}

fn emit_help(human: bool) -> Result<(), io::Error> {
    let mut out = io::stdout().lock();
    if human {
        let _ = write_stdout_line(
            &mut out,
            "headless — deterministic headless trace runner for the Echo group-chat causal debugger\n\
             Usage: headless [--all | --race | --wallet] [--json] [--human | --humanize] [--schema] [--help | -h]",
        )?;
    } else {
        let line = serde_json::json!({
            "_schema": { "id": SCHEMA_HELP, "version": SCHEMA_VERSION },
            "kind": "help",
            "program": "headless",
            "description": "Deterministic headless trace runner for the Echo group-chat causal debugger.",
            "flags": ["--all", "--race", "--wallet", "--json", "--human", "--humanize", "--schema", "--help", "-h"],
            "exit_codes": { "0": "success", "1": "runtime_or_io_failure", "2": "usage_error" }
        });
        if !write_stdout_line(&mut out, &line.to_string())? {
            return Ok(());
        }
        for raw in [RAW_SCHEMA_STEP, RAW_SCHEMA_SUMMARY, RAW_SCHEMA_ERROR] {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw)
                && !write_stdout_line(&mut out, &parsed.to_string())?
            {
                return Ok(());
            }
        }
    }
    finish_stdout(&mut out)
}

fn emit_schemas() -> Result<(), io::Error> {
    let mut out = io::stdout().lock();
    for raw in [
        RAW_SCHEMA_STEP,
        RAW_SCHEMA_SUMMARY,
        RAW_SCHEMA_ERROR,
        RAW_SCHEMA_HELP,
    ] {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw)
            && !write_stdout_line(&mut out, &parsed.to_string())?
        {
            return Ok(());
        }
    }
    finish_stdout(&mut out)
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
