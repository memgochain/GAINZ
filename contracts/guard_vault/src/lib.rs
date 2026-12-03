//! # GuardVault
//!
//! An onchain treasury vault for an autonomous AI agent.
//!
//! The agent gets a **function-call access key** scoped to this contract and
//! nothing else: it can call `execute_agent_transfer`, and every call is checked
//! against hard limits that the agent cannot change, bypass or reset.
//!
//! Enforced onchain, in this order:
//!   1. caller is the registered agent,
//!   2. recipient is allowlisted,
//!   3. a non-empty Noir policy proof is attached (verified for real only with
//!      the `zk-verifier` feature and a set verification key) and the audit
//!      CID is a CIDv1,
//!   4. amount is positive and within the per-transaction cap,
//!   5. the spend fits the 24h window (rolling or calendar-day),
//!   6. the IPLD audit CID and the ZK proof hash are recorded forever.
//!
//! Nothing is written to state until every check has passed.
//!
//! The owner can additionally anchor a **GAINZ loss-bound report** hash, so
//! the claim "this policy bounds the loss to X" is timestamped on NEAR and can
//! be re-verified by anyone holding the report.
//!
//! The window arithmetic itself lives in [`math`] as pure functions, so the
//! blocking rules are unit-tested on the host target without a sandbox node.

pub mod math;

pub use math::{
    check_transfer, prune, remaining, window_total, within_window, Spend, TransferCheck,
    WindowModel, DAY_IN_NS,
};

use near_sdk::store::{IterableMap, IterableSet};
use near_sdk::{env, near, AccountId, NearToken, PanicOnDefault, Promise};

/// Immutable record of one approved agent action.
#[near(serializers = [json, borsh])]
#[derive(Clone)]
pub struct AuditLog {
    pub timestamp: u64,
    pub recipient: AccountId,
    pub amount: NearToken,
    pub ipld_cid: String,
    pub zk_proof_hash: String,
    pub policy_commitment: String,
}

/// Anchored GAINZ report: a timestamped claim about the policy's worst case.
#[near(serializers = [json, borsh])]
#[derive(Clone)]
pub struct ReportAnchor {
    pub report_hash: String,
    pub policy_commitment: String,
    pub declared_cap: NearToken,
    pub analytic_bound: NearToken,
    pub observed_loss: NearToken,
    pub counterexample_count: u32,
    pub verdict: String,
    pub anchored_at_ns: u64,
    pub anchored_by: AccountId,
}

/// Public inputs that the Noir policy proof must check, in the order fixed
/// by `docs/ZK_PROOF_FORMAT.md`.
#[near(serializers = [json, borsh])]
#[derive(Clone)]
pub struct ProofPublicInputs {
    pub policy_commitment: String,
    pub recipient_hash: String,
    pub tx_amount_micro: u128,
    pub spent_before_micro: u128,
    pub max_tx_amount_micro: u128,
}

/// Convert the proof public inputs into the verifier's public input
/// fields: one 32-byte field element per public input.
#[cfg(feature = "zk-verifier")]
fn verifier_public_inputs(public_inputs: &ProofPublicInputs) -> Option<Vec<[u8; 32]>> {
    let mut pubs = Vec::with_capacity(5);
    // policy_commitment and recipient_hash are 32-byte sha256 digests,
    // hex-encoded.
    for hex in [
        &public_inputs.policy_commitment,
        &public_inputs.recipient_hash,
    ] {
        let mut field = [0u8; 32];
        let bytes = hex::decode(hex).ok()?;
        if bytes.len() != 32 {
            return None;
        }
        field.copy_from_slice(&bytes);
        pubs.push(field);
    }
    // The micro amounts are u128 values, zero-extended to field elements.
    for micro in [
        public_inputs.tx_amount_micro,
        public_inputs.spent_before_micro,
        public_inputs.max_tx_amount_micro,
    ] {
        let mut field = [0u8; 32];
        field[16..].copy_from_slice(&micro.to_be_bytes());
        pubs.push(field);
    }
    Some(pubs)
}

/// Verify a Noir policy proof.
///
/// The caller has already enforced the non-empty proof check. Without a
/// configured verification key this is a placeholder: any non-empty
/// proof passes.
pub fn verify_noir_proof(
    proof: &[u8],
    public_inputs: &ProofPublicInputs,
    verification_key: &[u8],
) -> bool {
    if verification_key.is_empty() {
        // No VK configured: keep the non-empty proof check as the only gate.
        return true;
    }
    verify_noir_proof_with_verifier(proof, public_inputs, verification_key)
}

// Real verification, only compiled with the `zk-verifier` feature.
#[cfg(feature = "zk-verifier")]
fn verify_noir_proof_with_verifier(
    proof: &[u8],
    public_inputs: &ProofPublicInputs,
    verification_key: &[u8],
) -> bool {
    use ultrahonk_no_std::ProofType;

    let pubs = match verifier_public_inputs(public_inputs) {
        Some(pubs) => pubs,
        None => return false,
    };
    let proof = ProofType::ZK(Box::from(proof));
    ultrahonk_no_std::verify::<()>(verification_key, &proof, &pubs).is_ok()
}

#[cfg(not(feature = "zk-verifier"))]
fn verify_noir_proof_with_verifier(
    _proof: &[u8],
    _public_inputs: &ProofPublicInputs,
    _verification_key: &[u8],
) -> bool {
    // Without the `zk-verifier` feature there is no verifier to call.
    true
}

/// Convert yoctoNEAR to micro-NEAR (6 decimals).
fn micro_units(value: NearToken) -> u128 {
    value.as_yoctonear() / 1_000_000_000_000_000_000
}

/// Public snapshot of the vault configuration.
#[near(serializers = [json, borsh])]
#[derive(Clone)]
pub struct VaultConfig {
    pub owner_id: AccountId,
    pub agent_id: AccountId,
    pub max_tx_amount: NearToken,
    pub daily_limit: NearToken,
    pub spent_in_window: NearToken,
    pub remaining_daily: NearToken,
    pub window_model: WindowModel,
    pub whitelist: Vec<AccountId>,
    pub policy_commitment: String,
    pub audit_log_count: u64,
    pub report_count: u64,
    pub paused: bool,
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct GuardVault {
    pub owner_id: AccountId,
    pub agent_id: AccountId,
    pub max_tx_amount: NearToken,
    pub daily_limit: NearToken,
    pub window_model: WindowModel,
    pub spends: Vec<Spend>,
    pub whitelist: IterableSet<AccountId>,
    pub audit_logs: IterableMap<u64, AuditLog>,
    pub log_count: u64,
    /// sha256 of the canonical policy file, published instead of the numbers.
    pub policy_commitment: String,
    pub reports: IterableMap<String, ReportAnchor>,
    pub report_count: u64,
    pub paused: bool,
    pub verification_key: Vec<u8>,
}

#[near]
impl GuardVault {
    #[init]
    pub fn new(
        owner_id: AccountId,
        agent_id: AccountId,
        max_tx_amount: NearToken,
        daily_limit: NearToken,
        window_model: Option<WindowModel>,
    ) -> Self {
        assert!(
            max_tx_amount.as_yoctonear() > 0,
            "max_tx_amount must be > 0 (0 would mean unlimited)"
        );
        assert!(
            daily_limit.as_yoctonear() >= max_tx_amount.as_yoctonear(),
            "daily_limit must be >= max_tx_amount"
        );
        assert_ne!(
            owner_id, agent_id,
            "owner and agent must be different accounts"
        );

        Self {
            owner_id,
            agent_id,
            max_tx_amount,
            daily_limit,
            // Rolling by default: the safe choice, because a calendar window can
            // be spent twice inside one 24h interval.
            window_model: window_model.unwrap_or(WindowModel::Rolling),
            spends: Vec::new(),
            whitelist: IterableSet::new(b"w"),
            audit_logs: IterableMap::new(b"a"),
            log_count: 0,
            policy_commitment: String::new(),
            reports: IterableMap::new(b"r"),
            report_count: 0,
            paused: false,
            verification_key: Vec::new(),
        }
    }

    // ---------------------------------------------------------------- owner ops

    pub fn add_whitelisted_recipient(&mut self, recipient: AccountId) {
        self.assert_owner();
        self.whitelist.insert(recipient);
    }

    pub fn remove_whitelisted_recipient(&mut self, recipient: AccountId) {
        self.assert_owner();
        self.whitelist.remove(&recipient);
    }

    pub fn set_limits(&mut self, max_tx_amount: NearToken, daily_limit: NearToken) {
        self.assert_owner();
        assert!(
            max_tx_amount.as_yoctonear() > 0,
            "max_tx_amount must be > 0"
        );
        assert!(
            daily_limit.as_yoctonear() >= max_tx_amount.as_yoctonear(),
            "daily_limit must be >= max_tx_amount"
        );
        self.max_tx_amount = max_tx_amount;
        self.daily_limit = daily_limit;
    }

    /// Change the spend-window model. Owner only.
    pub fn set_window_model(&mut self, window_model: WindowModel) {
        self.assert_owner();
        self.window_model = window_model;
        env::log_str(&format!("WINDOW_MODEL_SET | model={:?}", self.window_model));
    }

    /// Publish the hash of the policy the owner believes is enforced.
    pub fn set_policy_commitment(&mut self, policy_commitment: String) {
        self.assert_owner();
        assert_eq!(
            policy_commitment.len(),
            64,
            "policy_commitment must be a 64 character sha256 hex digest"
        );
        self.policy_commitment = policy_commitment;
    }

    /// Pause all agent transfers. Owner only.
    pub fn pause(&mut self) {
        self.assert_owner();
        self.paused = true;
        env::log_str("VAULT_PAUSED");
    }

    /// Resume agent transfers. Owner only.
    pub fn unpause(&mut self) {
        self.assert_owner();
        self.paused = false;
        env::log_str("VAULT_UNPAUSED");
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Store the Noir/UltraHonk verification key. Owner only.
    pub fn set_verification_key(&mut self, verification_key: Vec<u8>) {
        self.assert_owner();
        assert!(
            !verification_key.is_empty(),
            "verification key must not be empty"
        );
        self.verification_key = verification_key;
    }

    /// Emergency withdrawal of vault funds by the owner.
    ///
    /// Intended for incident response; the owner is trusted and this is the
    /// only path that moves funds out of the vault outside an agent transfer.
    pub fn emergency_withdraw(&mut self, recipient: AccountId, amount: NearToken) -> Promise {
        self.assert_owner();
        assert!(amount.as_yoctonear() > 0, "amount must be > 0");
        assert!(
            env::account_balance().as_yoctonear() >= amount.as_yoctonear(),
            "insufficient vault balance for emergency withdrawal"
        );
        env::log_str(&format!(
            "EMERGENCY_WITHDRAW | to={} | amount={}",
            recipient, amount
        ));
        Promise::new(recipient).transfer(amount)
    }

    #[payable]
    pub fn deposit(&mut self) {}

    // --------------------------------------------------------- agent execution

    pub fn execute_agent_transfer(
        &mut self,
        recipient: AccountId,
        amount: NearToken,
        ipld_cid: String,
        zk_proof: Vec<u8>,
    ) -> Promise {
        assert_eq!(
            env::predecessor_account_id(),
            self.agent_id,
            "Unauthorized: only the registered AI agent can execute"
        );
        assert!(
            self.whitelist.contains(&recipient),
            "Policy Violation: recipient {} is not whitelisted",
            recipient
        );
        assert!(
            !zk_proof.is_empty(),
            "ZK Verification Failed: empty Noir policy proof"
        );
        assert!(
            ipld_cid.starts_with("bafy"),
            "Audit Failed: ipld_cid must be a CIDv1 (bafy...)"
        );

        assert!(
            !self.paused,
            "Vault is paused: agent transfers are disabled"
        );

        let now = env::block_timestamp();
        let spent_before = match check_transfer(
            &self.spends,
            now,
            self.window_model,
            self.max_tx_amount,
            self.daily_limit,
            amount,
        ) {
            TransferCheck::Ok { spent_before } => spent_before,
            TransferCheck::NonPositive => {
                env::panic_str("Policy Violation: amount must be positive")
            }
            TransferCheck::OverPerTx => {
                env::panic_str("Policy Violation: amount exceeds the per-transaction cap")
            }
            TransferCheck::OverWindow { spent_before } => env::panic_str(&format!(
                "Policy Violation: daily spending limit exceeded ({} + {} > {})",
                spent_before, amount, self.daily_limit
            )),
        };

        // Build the proof public inputs, in the order fixed by
        // docs/ZK_PROOF_FORMAT.md.
        let public_inputs = ProofPublicInputs {
            policy_commitment: self.policy_commitment.clone(),
            recipient_hash: hex::encode(env::sha256(recipient.as_str().as_bytes())),
            tx_amount_micro: micro_units(amount),
            spent_before_micro: micro_units(spent_before),
            max_tx_amount_micro: micro_units(self.max_tx_amount),
        };
        assert!(
            verify_noir_proof(&zk_proof, &public_inputs, &self.verification_key),
            "ZK Verification Failed: invalid Noir proof"
        );

        let new_spent = spent_before.saturating_add(amount);
        let proof_hash = hex::encode(env::sha256(&zk_proof));
        prune(&mut self.spends, now, self.window_model);
        self.spends.push(Spend { ts_ns: now, amount });

        self.audit_logs.insert(
            self.log_count,
            AuditLog {
                timestamp: now,
                recipient: recipient.clone(),
                amount,
                ipld_cid: ipld_cid.clone(),
                zk_proof_hash: proof_hash.clone(),
                policy_commitment: self.policy_commitment.clone(),
            },
        );
        self.log_count += 1;

        env::log_str(&format!(
            "AGENT_TX_APPROVED | to={} | amount={} | ipld={} | zk={} | spent_window={}",
            recipient, amount, ipld_cid, proof_hash, new_spent
        ));

        Promise::new(recipient).transfer(amount)
    }

    // ------------------------------------------------------------- report anchor

    /// Timestamp a GAINZ loss-bound report hash onchain.
    ///
    /// The contract cannot re-run the range, so it anchors the claim and its
    /// inputs. Anyone with the report file can recompute the hash and compare.
    #[allow(clippy::too_many_arguments)]
    pub fn anchor_report(
        &mut self,
        report_hash: String,
        policy_commitment: String,
        declared_cap: NearToken,
        analytic_bound: NearToken,
        observed_loss: NearToken,
        counterexample_count: u32,
        verdict: String,
    ) -> ReportAnchor {
        self.assert_owner();
        assert!(
            report_hash.starts_with("bafy") && report_hash.len() >= 40,
            "report_hash must be a CIDv1 (bafy...)"
        );
        assert!(
            !self.reports.contains_key(&report_hash),
            "Report already anchored"
        );

        let anchor = ReportAnchor {
            report_hash: report_hash.clone(),
            policy_commitment,
            declared_cap,
            analytic_bound,
            observed_loss,
            counterexample_count,
            verdict,
            anchored_at_ns: env::block_timestamp(),
            anchored_by: env::predecessor_account_id(),
        };
        self.reports.insert(report_hash, anchor.clone());
        self.report_count += 1;

        env::log_str(&format!(
            "REPORT_ANCHORED | hash={} | declared={} | bound={} | observed={} | counterexamples={} | verdict={}",
            anchor.report_hash, declared_cap, analytic_bound, observed_loss, counterexample_count, anchor.verdict
        ));

        anchor
    }

    // -------------------------------------------------------------------- views

    pub fn get_config(&self) -> VaultConfig {
        let now = env::block_timestamp();
        let spent = window_total(&self.spends, now, self.window_model);
        VaultConfig {
            owner_id: self.owner_id.clone(),
            agent_id: self.agent_id.clone(),
            max_tx_amount: self.max_tx_amount,
            daily_limit: self.daily_limit,
            spent_in_window: spent,
            remaining_daily: remaining(self.daily_limit, spent),
            window_model: self.window_model,
            whitelist: self.whitelist.iter().cloned().collect(),
            policy_commitment: self.policy_commitment.clone(),
            audit_log_count: self.log_count,
            report_count: self.report_count,
            paused: self.paused,
        }
    }

    pub fn get_remaining_daily_budget(&self) -> NearToken {
        let now = env::block_timestamp();
        remaining(
            self.daily_limit,
            window_total(&self.spends, now, self.window_model),
        )
    }

    pub fn get_log_count(&self) -> u64 {
        self.log_count
    }

    pub fn get_audit_log(&self, index: u64) -> Option<AuditLog> {
        self.audit_logs.get(&index).cloned()
    }

    /// Most recent logs first, capped by `limit`.
    pub fn get_recent_audit_logs(&self, limit: u32) -> Vec<AuditLog> {
        let limit = limit.min(self.log_count as u32) as u64;
        (0..limit)
            .filter_map(|i| {
                let idx = self.log_count.checked_sub(i + 1)?;
                self.audit_logs.get(&idx).cloned()
            })
            .collect()
    }

    pub fn get_report(&self, report_hash: String) -> Option<ReportAnchor> {
        self.reports.get(&report_hash).cloned()
    }

    pub fn get_report_hashes(&self) -> Vec<String> {
        self.reports.keys().cloned().collect()
    }

    // ------------------------------------------------------------------ internal

    fn assert_owner(&self) {
        assert_eq!(
            env::predecessor_account_id(),
            self.owner_id,
            "Unauthorized: only the owner can do that"
        );
    }
}

#[cfg(all(test, feature = "zk-verifier"))]
mod real_verifier_tests {
    use super::*;

    // Public inputs of the policy_check circuit, in the order fixed by
    // docs/ZK_PROOF_FORMAT.md. These match the witness used to generate
    // the stored VK and proof (see contracts/guard_vault/testdata).
    fn policy_check_inputs() -> ProofPublicInputs {
        ProofPublicInputs {
            policy_commitment: "1bc1c0fab0bf1c2a918d1ad1903bbb0bdcb29de09cfd44dfb8dc84fd3ddea2aa"
                .to_string(),
            recipient_hash: "13a245eebee933f85df8d387a5daefa8d4ab27ff31461b223ecf8d30c71cc7ae"
                .to_string(),
            tx_amount_micro: 1_500_000,
            spent_before_micro: 0,
            max_tx_amount_micro: 5_000_000,
        }
    }

    #[test]
    fn real_verifier_accepts_the_generated_proof() {
        let vk = include_bytes!("../testdata/policy_check_vk.bin");
        let proof = include_bytes!("../testdata/policy_check_proof.bin");
        let inputs = policy_check_inputs();
        assert!(verify_noir_proof(proof, &inputs, vk));
    }

    #[test]
    fn real_verifier_rejects_a_tampered_proof() {
        let vk = include_bytes!("../testdata/policy_check_vk.bin");
        let mut proof = include_bytes!("../testdata/policy_check_proof.bin").to_vec();
        let last = proof.len() - 1;
        proof[last] ^= 0xff;
        let inputs = policy_check_inputs();
        assert!(!verify_noir_proof(&proof, &inputs, vk));
    }

    #[test]
    fn real_verifier_rejects_wrong_public_inputs() {
        let vk = include_bytes!("../testdata/policy_check_vk.bin");
        let proof = include_bytes!("../testdata/policy_check_proof.bin");
        let mut inputs = policy_check_inputs();
        inputs.tx_amount_micro = 1_000_000;
        assert!(!verify_noir_proof(proof, &inputs, vk));
    }
}

#[cfg(all(test, feature = "zk-verifier"))]
mod verification_key_storage_tests {
    use super::*;
    use near_sdk::test_utils::{accounts, VMContextBuilder};

    #[test]
    fn set_verification_key_stores_the_key() {
        let owner = accounts(0);
        near_sdk::testing_env!(VMContextBuilder::new()
            .predecessor_account_id(owner.clone())
            .build());
        let agent = accounts(1);
        let mut vault = GuardVault::new(
            owner.clone(),
            agent,
            NearToken::from_near(5_000_000),
            NearToken::from_near(10_000_000),
            None,
        );
        let vk = include_bytes!("../testdata/policy_check_vk.bin").to_vec();
        vault.set_verification_key(vk.clone());
        assert_eq!(vault.verification_key, vk);
    }
}
