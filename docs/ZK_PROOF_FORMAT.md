# GuardVault Noir proof and public-input format

This document fixes the proof/public-input contract implemented by the verifier
integration in `GuardVault` (see `verify_noir_proof` in
`contracts/guard_vault/src/lib.rs`).

## 1. Roles

- **Agent** prepares a Noir proof for each proposed transfer.
- **GuardVault** verifies the proof against the actual on-chain transfer arguments.
- **Owner** commits to the policy off-chain; the daily limit and salt remain private.

## 2. Circuit public inputs

The verifier must receive these public inputs in this exact order:

1. `policy_commitment: Field`
   - Pedersen hash of `[secret_daily_limit, policy_salt]`.
   - Must equal `GuardVault.policy_commitment` after the owner publishes it.
2. `recipient_hash: Field`
   - Hash of the recipient `AccountId` string.
   - Must be non-zero.
   - Must match the recipient of the transfer being verified.
3. `tx_amount_micro: u128`
   - Transfer amount in micro-NEAR (6 decimals), not yoctoNEAR.
   - Must equal the contract amount converted to micro-NEAR.
   - Must be greater than zero.
4. `spent_before_micro: u128`
   - Amount already spent in the current window, in micro-NEAR.
   - Must equal the contract's computed `window_total(...)` converted to micro-NEAR.
5. `max_tx_amount_micro: u128`
   - Per-transaction cap in micro-NEAR.
   - Must equal `GuardVault.max_tx_amount` converted to micro-NEAR.

## 3. Circuit private inputs

These remain private and are never stored or published by the contract:

- `secret_daily_limit: u64` (or u128, if the policy exceeds u64)
- `policy_salt: Field`

## 4. Circuit assertions

The Noir circuit must assert all of the following:

1. `pedersen_hash([secret_daily_limit, policy_salt]) == policy_commitment`
2. `tx_amount_micro > 0`
3. `spent_before_micro + tx_amount_micro <= secret_daily_limit`
4. `tx_amount_micro <= max_tx_amount_micro`
5. `recipient_hash != 0`

## 5. Proof bytes

- `zk_proof` is the serialized Noir proof bytes.
- The contract must reject an empty proof before any verifier call.
- The proof must be bound to the exact public inputs listed above.
- The contract must store `sha256(zk_proof)` in `AuditLog.zk_proof_hash`, as it does today.

## 6. Contract verification steps

Before state is written, `GuardVault::execute_agent_transfer` must:

1. Assert caller is `agent_id`.
2. Assert recipient is allowlisted.
3. Assert `zk_proof` is non-empty.
4. Assert `ipld_cid` is a CIDv1 (`bafy...`).
5. Compute `recipient_hash` from the recipient account ID.
6. Compute `spent_before` from `window_total(&self.spends, now, self.window_model)`.
7. Convert yoctoNEAR amounts to micro-NEAR.
8. Build `ProofPublicInputs` in the order above.
9. Call `verify_noir_proof(zk_proof, &public_inputs, &verification_key)`.
10. Assert the verifier returns `true`.
11. Only then prune, append spend, write audit log, and transfer funds.

## 7. Replay and binding rules

- A proof is valid only for the exact public inputs used to generate it.
- The contract must not accept a proof whose `tx_amount_micro`, `spent_before_micro`,
  `recipient_hash`, `policy_commitment`, or `max_tx_amount_micro` differs from the current transfer.
- A proof generated for one recipient or amount must not be reused for another.
- The contract's own `policy_commitment` must be non-empty before proof verification is enabled.

## 8. Amount conversion

- Contract amounts are yoctoNEAR (`1 NEAR = 10^24`).
- Proof amounts are micro-NEAR (`1 NEAR = 10^6`).
- Conversion must be exact and must reject amounts that are not representable in micro-NEAR.

## 9. Failure modes

Proof verification failure must:
- leave `spends`, `audit_logs`, and `log_count` unchanged;
- return a clear error such as `ZK Verification Failed: invalid Noir proof`;
- not transfer funds.

## 10. Current status

`GuardVault` verifies proofs in `verify_noir_proof`:

- Without the `zk-verifier` cargo feature, or without a verification key set via
  `set_verification_key`, the contract only requires a non-empty proof (the check
  is enforced before any verifier call).
- With the `zk-verifier` feature and a verification key set, the contract builds
  the public inputs above, decodes them into 32-byte field elements, and verifies
  the proof with the UltraHonk verifier (`ultrahonk-no-std`, pinned to tag
  `v0.4.0`). A malformed public input (a digest that is not 32 bytes, for
  example) fails verification.

## 11. Generated artifacts

The `policy_check` circuit (`circuits/policy_check`) exposes exactly the public
inputs above (order fixed by section 2), so its UltraHonk VK applies to the
contract's public input order. A VK and a proof for the circuit were generated
with `nargo` 1.0.0+ and `bb` 5.0.0 (EVM target, Keccak256 oracle):

- `contracts/guard_vault/testdata/policy_check_vk.bin` — verification key,
- `contracts/guard_vault/testdata/policy_check_proof.bin` — proof for the
  witness values in `circuits/policy_check/Prover.toml`.

They are used by the feature-gated tests
(`real_verifier_tests` in `contracts/guard_vault/src/lib.rs`): the valid proof
passes verification, a tampered proof and a proof with mismatched public inputs
are rejected.

To regenerate them:

```bash
cd circuits/policy_check
nargo execute          # needs Prover.toml; produces target/policy_check.json and target/policy_check.gz
bb write_vk -t evm -b target/policy_check.json -o <dir>
bb prove -t evm -b target/policy_check.json -w target/policy_check.gz -k <dir>/vk -o <dir>
```
