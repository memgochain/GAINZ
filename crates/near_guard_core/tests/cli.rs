//! The CLI is a product surface: a report only means something if the same
//! command reproduces the same CID and the printed anchor payload is exactly the
//! shape `GuardVault::anchor_report` accepts.

use std::process::Command;

fn gainz(args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gainz"));
    cmd.args(args);
    cmd
}

fn policy() -> String {
    format!("{}/../../policy/policy.json", env!("CARGO_MANIFEST_DIR"))
}

fn report(seed: &str, anchor: bool) -> String {
    let path = policy();
    let mut args = vec!["report", "--policy", path.as_str(), "--seed", seed];
    if anchor {
        args.push("--anchor");
    }
    let out = gainz(&args).output().expect("gainz should run");
    assert!(
        out.status.success(),
        "gainz {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("stdout should be utf-8")
}

/// The JSON between the shell quotes of the printed `near call` command.
fn payload(stdout: &str) -> serde_json::Value {
    let command = stdout
        .lines()
        .find(|line| line.contains("anchor_report"))
        .expect("the anchor command should be printed");
    let start = command.find('\'').expect("the payload is shell-quoted") + 1;
    let end = command.rfind('\'').expect("the payload is shell-quoted");
    serde_json::from_str(&command[start..end]).expect("the payload is JSON")
}

/// The CID printed on the `report cid` row.
fn cid(stdout: &str) -> String {
    stdout
        .lines()
        .find(|line| line.trim_start().starts_with("report cid"))
        .and_then(|line| line.split_whitespace().last())
        .map(str::to_string)
        .expect("the report should print a CID")
}

#[test]
fn report_prints_the_loss_bound_and_is_reproducible() {
    let first = report("42", false);
    let second = report("42", false);
    let first_cid = cid(&first);

    assert!(
        first_cid.starts_with("bafyrei"),
        "expected a CIDv1, got {first_cid}"
    );
    assert_eq!(
        first_cid,
        cid(&second),
        "same policy + seed must give same CID"
    );
    assert!(first.contains("worst case at risk"));
    assert!(first.contains("observed max loss"));
    assert!(first.contains("verdict"));
    assert!(
        !first.contains("anchor_report"),
        "without --anchor no onchain call should be printed"
    );
}

#[test]
fn a_different_seed_changes_the_report() {
    assert_ne!(cid(&report("42", false)), cid(&report("43", false)));
}

#[test]
fn anchor_prints_the_cid_and_a_submittable_payload() {
    let stdout = report("42", true);
    assert_eq!(cid(&stdout), cid(&report("42", false)));

    let value = payload(&stdout);

    for key in [
        "report_hash",
        "policy_commitment",
        "declared_cap",
        "analytic_bound",
        "observed_loss",
        "counterexample_count",
        "verdict",
    ] {
        assert!(value.get(key).is_some(), "payload is missing {key}");
    }
    assert_eq!(value["report_hash"], cid(&stdout));
    for key in ["declared_cap", "analytic_bound", "observed_loss"] {
        let amount = value[key].as_str().expect("amounts are yoctoNEAR strings");
        assert!(
            amount.ends_with(" yoctoNEAR"),
            "{key} must be a NearToken literal, got {amount}"
        );
    }
    assert!(stdout.contains("near call"));
}

#[test]
fn require_zk_refuses_a_policy_without_proofs() {
    let enforced = gainz(&["report", "--policy", &policy(), "--require-zk"])
        .output()
        .expect("gainz runs");
    assert_eq!(enforced.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&enforced.stdout).contains("noir-policy-proof"));

    let path = std::env::temp_dir().join(format!("gainz-no-zk-{}.json", std::process::id()));
    std::fs::write(
        &path,
        r#"{"owner_id":"owner.testnet","vault_id":"vault.testnet","agent_id":"agent.testnet",
            "per_tx_cap":5.0,"daily_cap":10.0,"rate_limit_per_hour":4,"window_model":"calendar",
            "allowlist":["api.testnet"],"allowed_assets":["NEAR"],"max_slippage_bps":100,
            "require_zk":false}"#,
    )
    .expect("temp policy should be writable");

    let refused = gainz(&["report", "--policy", path.to_str().unwrap(), "--require-zk"])
        .output()
        .expect("gainz runs");
    std::fs::remove_file(&path).ok();

    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("ZK proofs"));
}

#[test]
fn usage_errors_are_refused() {
    let unknown = gainz(&["report", "--nope"]).output().expect("gainz runs");
    assert_eq!(unknown.status.code(), Some(2));

    let missing = gainz(&["report", "--policy", "/no/such/policy.json"])
        .output()
        .expect("gainz runs");
    assert_eq!(missing.status.code(), Some(1));
}
