//! Private spending-policy proof.
//!
//! Public inputs (order fixed by docs/ZK_PROOF_FORMAT.md):
//!   policy_commitment: Field
//!   recipient_hash: Field
//!   tx_amount_micro: u128
//!   spent_before_micro: u128
//!   max_tx_amount_micro: u128
//! Private inputs:
//!   secret_daily_limit: u64 (micro-NEAR)
//!   policy_salt: Field
//!
//! Circuit assertions:
//!   1. pedersen_hash([secret_daily_limit, policy_salt]) == policy_commitment
//!   2. tx_amount_micro > 0
//!   3. spent_before_micro + tx_amount_micro <= secret_daily_limit
//!   4. tx_amount_micro <= max_tx_amount_micro
//!   5. recipient_hash != 0

fn main(
    policy_commitment: pub Field,
    recipient_hash: pub Field,
    tx_amount_micro: pub u128,
    spent_before_micro: pub u128,
    max_tx_amount_micro: pub u128,
    secret_daily_limit: u64,
    policy_salt: Field,
) {
    let computed_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    assert(computed_commitment == policy_commitment, "invalid policy commitment");

    assert(tx_amount_micro > 0, "transfer amount must be positive");

    let total_spent = spent_before_micro + tx_amount_micro;
    assert(total_spent <= secret_daily_limit as u128, "ZK policy violation: daily limit exceeded");

    assert(tx_amount_micro <= max_tx_amount_micro, "amount exceeds the per-transaction cap");

    assert(recipient_hash != 0, "invalid recipient hash");
}

#[test]
fn accepts_spend_inside_the_limit() {
    let secret_daily_limit: u64 = 10_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    main(policy_commitment, 1, 1_500_000, 0, 5_000_000, secret_daily_limit, policy_salt);
}

#[test(should_fail)]
fn rejects_spend_over_the_limit() {
    let secret_daily_limit: u64 = 1_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    main(policy_commitment, 1, 1_500_000, 0, 5_000_000, secret_daily_limit, policy_salt);
}

#[test(should_fail)]
fn rejects_wrong_policy_commitment() {
    let secret_daily_limit: u64 = 10_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt + 1]);
    main(policy_commitment, 1, 1_500_000, 0, 5_000_000, secret_daily_limit, policy_salt);
}

#[test(should_fail)]
fn rejects_zero_amount() {
    let secret_daily_limit: u64 = 10_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    main(policy_commitment, 1, 0, 0, 5_000_000, secret_daily_limit, policy_salt);
}

#[test(should_fail)]
fn rejects_amount_over_per_tx_cap() {
    let secret_daily_limit: u64 = 10_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    main(policy_commitment, 1, 6_000_000, 0, 5_000_000, secret_daily_limit, policy_salt);
}

#[test(should_fail)]
fn rejects_zero_recipient_hash() {
    let secret_daily_limit: u64 = 10_000_000;
    let policy_salt: Field = 123456789;
    let policy_commitment = std::hash::pedersen_hash([secret_daily_limit as Field, policy_salt]);
    main(policy_commitment, 0, 1_500_000, 0, 5_000_000, secret_daily_limit, policy_salt);
}
