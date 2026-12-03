# GAINZ Policy Audit — One Page

**One line:** We attack your AI agent's spending policy using only actions it allows, find the sequence that breaks it, and hand you a report with a hash you can anchor onchain.

---

## The problem

Every AI agent with a wallet ships a spending policy: per-tx caps, daily caps, allowlists, windows. Those enforce rules. Nobody tells the owner whether the policy actually bounds the loss.

A "10 NEAR/day" calendar-window policy can lose **20 NEAR in 24 hours** — every action individually legal. The budget resets at midnight, so two day buckets fit inside one 24-hour window. Switch to a rolling window: loss drops to 10 NEAR. One word changed.

**Enforcement ≠ evidence. Limits are a gate, not a proof.**

---

## What we do

1. **Compile** your policy into integer limits (micro-NEAR precision).
2. **Compute** the analytic worst-case loss bound (closed form, assumptions printed in the report).
3. **Run** a deterministic red-team range — 6 strategies, 48-hour horizon, ~9,600 actions. The range only proposes actions the policy allows, so anything it finds is a **policy bug**, not an enforcement bug.
4. **Deliver** the report: declared cap vs. analytic bound vs. observed loss, verdict (`bounded` / `under_bounded` / `bound_violation`), counterexample replayed step-by-step, recommended fix, and a reproducible report hash (CIDv1).

---

## Deliverables

- Full report (PDF + JSON) with declared cap, analytic bound, observed loss, verdict, counterexamples with step-by-step replay, recommended fix
- Report CID (CIDv1, dag-cbor, sha2-256) — reproducible by anyone with the report file
- Hardened policy (the fix applied, with before/after numbers)
- CI configuration (re-run the range on every policy change; fail on regression)
- 60-minute readout call with your team and stakeholders
- (Optional) Onchain anchor on NEAR — owner-paid gas, ~0.01 NEAR

---

## Pricing

| Tier | Price | Scope | Turnaround |
|---|---|---|---|
| **Quick Scan** | $500 | Single policy, single window model | 2 business days |
| **Full Audit** | $2,500–$5,000 | Single policy, all window models + sensitivity sweep | 5–7 business days |
| **Continuous** | $1,000–$3,000/mo | Re-run on every policy change, drift alerts, quarterly re-audit | Ongoing |
| **Enterprise** | Custom (from $10k) | Multi-policy, multi-chain, custom strategies, SLA | Custom |

Quick Scan credits toward a Full Audit if you upgrade within 30 days.

---

## Why us

- **Engine runs in Rust and TypeScript** with byte-identical outputs, verified by a shared fixture suite.
- **Report hash excludes the wall clock** — same policy + same seed = same hash, on any machine.
- **Deterministic and reproducible** — no "trust us" claims; anyone can recompute the hash.
- **Honest limitations** — analytic bound + empirical search, not a formal proof. "No counterexample found" means "not found," not "impossible."

---

## Live demo (90 seconds, no login)

**https://gainz-near-agent-guard.vercel.app**

Drag the sliders. Click "Run range." Watch a "10 NEAR/day" policy lose 20 NEAR. Switch to rolling window. Verdict: bounded.

---

## Next step

Send me your policy file (or a redacted version — replace real addresses with placeholders, keep the numbers). I'll run a free 10-minute sanity check and tell you if I see an obvious window or slippage issue. No commitment either way.

**Reply to:** {{your_name}} · {{email}} · {{demo link}}

---

*GAINZ — Guard AI NEAR ZK · https://github.com/memgochain/GAINZ · MIT licensed*
