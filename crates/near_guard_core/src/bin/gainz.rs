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

fn help() -> String {
    format!(
        "GAINZ — Guard AI NEAR ZK · loss-bound reports for NEAR agent wallets

USAGE:
    gainz report [--policy <path>] [--seed <n>] [--anchor] [--require-zk]

COMMANDS:
    report             Run the red-team range and print the loss-bound report

FLAGS:
    --policy <path>    Policy file to analyse (default: {DEFAULT_POLICY})
    --seed <n>         Range seed; the same seed reproduces the same report CID
    --anchor           Also print the report CID and the owner-only anchor_report payload
    --require-zk       Refuse to report unless the policy enforces ZK proofs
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
    let command = argv.first().map(String::as_str).unwrap_or("");
    if command.is_empty() || matches!(command, "--help" | "-h" | "help") {
        print!("{}", help());
        return Ok(());
    }
    if command == "--version" {
        println!("gainz {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if command != "report" {
        return Err(Failure::Usage(format!(
            "unknown command: {command}\n\n{}",
            help()
        )));
    }
    let rest = &argv[1..];
    if rest.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{}", help());
        return Ok(());
    }
    run_report(parse_report_args(rest).map_err(Failure::Usage)?).map_err(Failure::Failed)
}

struct ReportArgs {
    policy: PathBuf,
    seed: u64,
    anchor: bool,
    require_zk: bool,
}

fn parse_report_args(argv: &[String]) -> Result<ReportArgs, String> {
    let mut args = ReportArgs {
        policy: PathBuf::from(DEFAULT_POLICY),
        seed: FuzzConfig::default().seed,
        anchor: false,
        require_zk: false,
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
            "--require-zk" => args.require_zk = true,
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

fn run_report(args: ReportArgs) -> Result<(), String> {
    let path = resolve_policy(&args.policy);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read policy at {}: {e}", path.display()))?;
    let policy = Policy::compile_json(&text)?;
    if args.require_zk && !policy.require_zk {
        return Err(
            "policy does not enforce ZK proofs (require_zk: false); refusing to report under --require-zk"
                .into(),
        );
    }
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
    row(
        "zk",
        if policy.require_zk {
            "required · noir-policy-proof"
        } else {
            "not required"
        },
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
        }
    }

    heading("REPORT");
    row("report cid", &report.report_cid);
    row("schema", &report.schema);

    heading("SCOPE");
    println!("  {DISCLAIMER}");
}

fn print_anchor(policy: &CompiledPolicy, report: &RangeReport) {
    let args_json = serde_json::to_string(&report.anchor_payload())
        .expect("the anchor payload is made of plain strings");

    heading("ONCHAIN ANCHOR");
    row("contract", &policy.source.vault_id);
    row("owner key", &policy.source.owner_id);
    println!();
    println!(
        "  near call {} anchor_report '{args_json}' --accountId {}",
        policy.source.vault_id, policy.source.owner_id
    );
    println!();
    println!(
        "  Same policy + same seed => same CID, so anyone can re-run this command and compare."
    );
}
