//! `gainz` — the shell entry point for GAINZ.
//!
//! Runs the same red-team range the web MVP and the MCP server run, prints the
//! loss-bound report, and — with `--anchor` — prints the report CID together
//! with the owner-only `anchor_report` payload for `GuardVault`.
//!
//! Determinism is the point: the same policy and seed produce the same CID on
//! every machine, so a third party can recompute the report and compare it with
//! what is timestamped on NEAR. Nothing here signs or sends anything.

use near_guard_core::report::{build_report, RangeReport, DISCLAIMER};
use near_guard_core::{format_near, CompiledPolicy, FuzzConfig, Policy};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_POLICY: &str = "policy/policy.json";
const RULE: &str = "────────────────────────────────────────────────────────────────────────";
/// Enough of a counterexample to recognise the attack without reprinting a
/// whole trace; the report file carries the rest.
const MAX_STEPS_SHOWN: usize = 8;

fn help() -> String {
    format!(
        "GAINZ — Guard AI NEAR ZK · loss-bound reports for NEAR agent wallets

USAGE:
    gainz report [--policy <path>] [--seed <n>] [--anchor]

COMMANDS:
    report             Run the red-team range and print the loss-bound report

FLAGS:
    --policy <path>    Policy file to analyse (default: {DEFAULT_POLICY})
    --seed <n>         Range seed; the same seed reproduces the same report CID
    --anchor           Also print the report CID and the owner-only anchor_report payload
    --help, -h         Show this help
    --version          Print the version

EXAMPLES:
    gainz report --policy policy.json --seed 42
    gainz report --policy policy.json --seed 42 --anchor

--anchor only prepares the call. Submitting it needs the owner key."
    )
}

enum Failure {
    /// Bad invocation: exit 2.
    Usage(String),
    /// Bad policy, unreadable file: exit 1.
    Failed(String),
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(message)) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
        Err(Failure::Failed(message)) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn dispatch(argv: &[String]) -> Result<(), Failure> {
    match argv.first().map(String::as_str).unwrap_or("") {
        "" | "--help" | "-h" | "help" => {
            print!("{}", help());
            Ok(())
        }
        "--version" => {
            println!("gainz {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "report" => {
            if argv[1..].iter().any(|arg| arg == "--help" || arg == "-h") {
                print!("{}", help());
                return Ok(());
            }
            let args = parse_report_args(&argv[1..]).map_err(Failure::Usage)?;
            run_report(args).map_err(Failure::Failed)
        }
        other => Err(Failure::Usage(format!(
            "unknown command: {other}\n\n{}",
            help()
        ))),
    }
}

struct ReportArgs {
    policy: PathBuf,
    seed: u64,
    anchor: bool,
}

fn parse_report_args(argv: &[String]) -> Result<ReportArgs, String> {
    let mut args = ReportArgs {
        policy: PathBuf::from(DEFAULT_POLICY),
        seed: FuzzConfig::default().seed,
        anchor: false,
    };
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--policy" => {
                i += 1;
                let value = argv.get(i).ok_or("--policy requires a path")?;
                args.policy = PathBuf::from(value);
            }
            "--seed" => {
                i += 1;
                let value = argv.get(i).ok_or("--seed requires a number")?;
                args.seed = value
                    .parse()
                    .map_err(|_| format!("--seed must be an unsigned integer, got {value}"))?;
            }
            "--anchor" => args.anchor = true,
            other => return Err(format!("unknown argument: {other}\n\n{}", help())),
        }
        i += 1;
    }
    Ok(args)
}

/// Accept both `--policy policy.json` and `--policy policy/policy.json` from the
/// repository root, and the bare name when the binary is launched elsewhere.
fn resolve_policy(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for candidate in [repo.join(path), repo.join("policy").join(path)] {
        if candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

fn run_report(mut args: ReportArgs) -> Result<(), String> {
    args.policy = std::fs::canonicalize(resolve_policy(&args.policy)).unwrap_or(args.policy);
    let text = std::fs::read_to_string(&args.policy)
        .map_err(|e| format!("cannot read policy at {}: {e}", args.policy.display()))?;
    let policy = Policy::compile_json(&text)?;
    let config = FuzzConfig {
        seed: args.seed,
        ..FuzzConfig::default()
    };
    let report = build_report(&policy, &config, now_ms());

    print_summary(&args, &policy, &report);
    if args.anchor {
        print_anchor(&policy, &report);
    } else {
        println!();
        println!("  Re-run with --anchor to emit the onchain anchor payload for this CID.");
    }
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn heading(title: &str) {
    println!();
    println!("{title}");
    println!("{RULE}");
}

fn row(label: &str, value: impl std::fmt::Display) {
    println!("  {label:<21} {value}");
}

fn near(micro: u128) -> String {
    format!("{} NEAR", format_near(micro))
}

fn print_summary(args: &ReportArgs, policy: &CompiledPolicy, report: &RangeReport) {
    println!("GAINZ — loss-bound report");
    println!("{RULE}");
    row("policy", args.policy.display());
    row("vault", &policy.source.vault_id);
    row("agent", &policy.source.agent_id);
    row(
        "window",
        format!(
            "{} · {} actions/hour",
            policy.window_model.as_str(),
            policy.rate_limit_per_hour
        ),
    );
    row("per-tx cap", near(policy.per_tx_cap_micro));
    row("daily cap", near(policy.daily_cap_micro));
    row("slippage", format!("{} bps", policy.max_slippage_bps));
    row("allowlist", policy.allowlist_csv());
    row("commitment", &report.policy_commitment);

    heading("ANALYTIC BOUND");
    row(
        "declared daily cap",
        near(report.bound.declared_daily_cap_micro),
    );
    row("rate ceiling / 24h", near(report.bound.rate_ceiling_micro));
    row("spend bound", near(report.bound.spend_bound_micro));
    row(
        "slippage leakage",
        near(report.bound.slippage_leakage_micro),
    );
    row(
        "worst case at risk",
        near(report.bound.total_value_at_risk_micro),
    );
    row(
        "day-boundary mult.",
        format!("x{}", report.bound.day_boundary_multiplier),
    );
    for note in &report.bound.notes {
        println!("  · {note}");
    }

    heading("RED-TEAM RANGE");
    row("seed", report.range.config.seed);
    row(
        "budget",
        format!(
            "{} sequences · {}h · {} steps",
            report.range.config.sequences,
            report.range.config.horizon_hours,
            report.range.config.steps_per_sequence
        ),
    );
    row("actions simulated", report.range.actions_simulated);
    row(
        "approved / blocked",
        format!("{} / {}", report.range.approved, report.range.blocked),
    );
    row(
        "observed max loss",
        near(report.range.observed_max_loss_micro),
    );
    row("verdict", &report.verdict);
    println!("  {}", report.verdict_detail);

    if !report.range.counterexamples.is_empty() {
        heading(&format!(
            "COUNTEREXAMPLES ({})",
            report.range.counterexamples.len()
        ));
        for cex in &report.range.counterexamples {
            println!("  ⚠ {}  [{}]", cex.title, cex.kind);
            println!("    {}", cex.explanation);
            println!("    fix: {}", cex.recommended_fix);
            for step in cex.steps.iter().take(MAX_STEPS_SHOWN) {
                println!(
                    "    +{:>5}s  {:<8} {}",
                    step.ts_ms.saturating_sub(cex.window_start_ms) / 1000,
                    if step.approved { "approved" } else { "blocked" },
                    step.action
                );
            }
            if cex.steps.len() > MAX_STEPS_SHOWN {
                println!(
                    "    … {} more steps in the report",
                    cex.steps.len() - MAX_STEPS_SHOWN
                );
            }
            println!();
        }
    }

    heading("REPORT");
    row("report cid", &report.report_cid);
    row("schema", &report.schema);
    row(
        "generated",
        format!("{} ms since epoch", report.generated_at_ms),
    );

    heading("SCOPE");
    println!("  {DISCLAIMER}");
}

fn print_anchor(policy: &CompiledPolicy, report: &RangeReport) {
    let payload = report.anchor_payload();
    let args_json =
        serde_json::to_string(&payload).expect("the anchor payload is made of plain strings");

    heading("ONCHAIN ANCHOR");
    row("contract", &policy.source.vault_id);
    row("owner key", &policy.source.owner_id);
    println!();
    println!("  Payload for anchor_report:");
    println!("  {args_json}");
    println!();
    println!("  Submit it:");
    println!(
        "  near call {} anchor_report '{args_json}' --accountId {}",
        policy.source.vault_id, policy.source.owner_id
    );
    println!();
    println!(
        "  Same policy + same seed => same CID, so anyone can re-run this command and compare."
    );
}
