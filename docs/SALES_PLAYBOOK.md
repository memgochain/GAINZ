# GAINZ Policy Audit — Sales Playbook

**Service:** Policy Audit (consulting / audit) — red-team range + analytic loss bound + onchain report anchor for AI agent wallets.
**Audience:** founders, sales, pre-sales engineers, solo consultants.
**Status:** working draft, ready to use as-is.

---

## 0. The 30-second pitch (memorize this)

> "Every AI agent with a wallet ships a spending policy — per-tx caps, daily caps, allowlists.
> Those enforce rules, but nobody tells the owner whether the policy actually bounds the loss.
> A '10 NEAR/day' cap can lose 20 NEAR in 24 hours because its budget resets at midnight.
> GAINZ attacks your policy using only actions it allows, finds the sequence that breaks it,
> and hands you a report with a hash you can anchor onchain. We do the audit; you ship the fix."

**Three things to land in the first 30 seconds:**

1. **Enforcement ≠ evidence.** Limits are a gate, not a proof.
2. **The counterexample.** 10 NEAR declared → 20 NEAR observed (calendar window).
3. **The deliverable.** A report hash anchored on NEAR, reproducible by anyone.

---

## 1. Service overview & value proposition

### 1.1 What we sell

A **policy audit** is a fixed-scope engagement in which we take a customer's agent spending policy
(`policy.json` or equivalent), run it through the GAINZ verification engine, and deliver a signed,
onchain-anchored report that states:

- the **declared cap** (what the human thinks the agent can lose),
- the **analytic worst-case bound** (closed-form, integer arithmetic),
- the **observed maximum loss** found by a deterministic red-team range (6 strategies, 48h horizon),
- a **verdict**: `bounded` / `under_bounded` / `bound_violation`,
- **counterexamples** replayed step-by-step with timestamps and rule codes,
- a **recommended fix** (usually a one-line policy change),
- a **report CID** (CIDv1, dag-cbor, sha2-256) that anyone can recompute from the report file,
- an **anchored report** on NEAR (optional, owner-paid gas).

### 1.2 Why customers buy

| Pain | Our answer |
|---|---|
| "We have spending limits, so we're safe." | Limits enforce rules; they don't bound loss. We prove (or disprove) the bound. |
| "Our auditor said the policy looks fine." | Auditors read text. We run 9,600 adversarial actions and show the sequence. |
| "We can't show investors/treasury committee evidence." | A reproducible report hash anchored onchain — hand it to anyone. |
| "We don't know what 'worst case' means for our policy." | We compute it: declared vs analytic bound vs observed loss, side by side. |
| "Switching to a rolling window might break things." | We show the before/after numbers so the change is a decision, not a guess. |

### 1.3 What we do NOT sell

- We do not write the policy for the customer (we review and fix; authoring is their job, though we
  can advise).
- We do not deploy or operate their vault (they own the keys; we never hold funds).
- We do not guarantee "no loss" — we report the worst case under stated assumptions.
- We do not provide legal/compliance certification (our output is a technical report, not a legal opinion).

### 1.4 Ideal customer profile (ICP)

**Primary (best fit):**

- Teams shipping an AI agent that controls real funds (NEAR, EVM, or any chain with a spending policy).
- Has a written or coded spending policy (caps, allowlists, windows) — even if informal.
- Has a treasury committee, security reviewer, or investor asking "what's the worst case?"
- Budget: $2,500–$5,000 for a full audit; $1,000–$3,000/mo for continuous monitoring.

**Secondary:**

- Protocols / DAOs with agent-operated treasuries.
- Wallet-as-a-service providers embedding agent wallets.
- Security firms wanting a red-team tool for agent policies.
- Hackathon / grant-funded projects needing a "security story" for submission.

**Disqualify (politely):**

- No spending policy exists yet and they won't write one (sell policy authoring first, or decline).
- "We just want a checkbox for compliance" with no intent to act on findings.
- Budget under $500 and no path to a paid tier (offer the free quick scan, then let them go).
- They want us to hold or move funds (we never custody).

### 1.5 Pricing tiers

| Tier | Price | Scope | Deliverables | Turnaround |
|---|---|---|---|---|
| **Quick Scan** | $500 (one-time) | Single policy, single window model | 1-page summary: declared vs bound vs observed, verdict, top counterexample, 1-line fix | 2 business days |
| **Full Audit** | $2,500–$5,000 | Single policy, all window models + sensitivity sweep | Full report (PDF+JSON), Report CID, hardened policy, CI config, 60-min readout call | 5–7 business days |
| **Continuous** | $1,000–$3,000/mo | Re-run on every policy change, drift alerts, quarterly re-audit | Monthly report, drift alert, quarterly full re-audit, Slack/Telegram digest | Ongoing |
| **Enterprise** | Custom (from $10k) | Multi-policy, multi-chain, custom strategies, SLA | Everything above + custom red-team strategies, dedicated reviewer, quarterly board report | Custom |

**Pricing notes:**

- Full Audit price depends on policy complexity: number of rules, number of assets, number of
  allowlisted recipients, number of window models tested. Quote $2,500 for a single-window single-asset
  policy; $5,000 for multi-asset multi-recipient multi-window.
- Continuous tier is priced per policy (one policy = one tier). Additional policies +50%.
- Enterprise is quoted after a scoping call; never quote a number before scoping.
- **Never discount the Quick Scan** — it's the entry point and anchors the value of the Full Audit.
- Offer a **20% discount on Full Audit** if they've already paid for a Quick Scan (credits the $500).

---

## 2. Discovery call script (30 minutes)

### 2.1 Pre-call (5 min before)

- Read their website / docs / GitHub. Find their policy file if public.
- Note: chain, agent framework, treasury size, any public security incidents.
- Open the GAINZ demo page (`gainz-near-agent-guard.vercel.app`) in a tab — you'll show it.
- Have the discovery questions printed or on a second screen.

### 2.2 Agenda (say this at the start)

> "Thanks for the time. Here's what I'd like to cover in 30 minutes:
> 1. What your agent does with money today (5 min).
> 2. How your spending policy works (10 min).
> 3. What 'worst case' means for you (5 min).
> 4. Whether a policy audit fits (5 min).
> 5. Next steps (5 min).
> Sound good?"

### 2.3 Question bank (pick 8–10, don't ask all)

**Block A — The agent and its money (5 min)**

1. "What does your agent actually spend money on? Invoices, swaps, transfers, subscriptions?"
2. "Roughly how much sits in the agent's wallet at any time? What's the monthly flow?"
3. "Who owns that wallet — you, a multisig, a DAO treasury?"
4. "Has the agent ever done something you didn't expect? Even a small thing?"
5. "Is the agent in production today, or still in staging?"

**Block B — The policy (10 min)**

6. "Walk me through your spending policy. Per-tx cap, daily cap, allowlist, window — what's there?"
7. "Is it enforced onchain, in code, or in a config file?"
8. "How does the window work — calendar day, rolling 24h, something else?"
9. "Who can change the policy, and how? Is there an audit trail of changes?"
10. "Do you have an allowlist of recipients? How broad is it?"
11. "What's the slippage tolerance on swaps, and who sets it?"
12. "Has anyone ever reviewed the policy end-to-end, or was it written incrementally?"

**Block C — Worst case & stakeholders (5 min)**

13. "If the agent went rogue tomorrow, what's the maximum you could lose in 24 hours?"
14. "Who would need to see proof that the policy bounds the loss — investors, treasury committee, users, regulators?"
15. "Have you ever tried to compute the worst case yourself? What stopped you?"
16. "What would 'bounded' mean to you in numbers — is 10% over the cap acceptable?"

**Block D — Fit & logistics (5 min)**

17. "What's your timeline — is this blocking a launch, a fundraise, or an audit?"
18. "Who else needs to be in the room for a decision like this?"
19. "What's the budget range you've set aside for security work this quarter?"
20. "Are you on NEAR today, or is NEAR the chain you're evaluating?"

### 2.4 The "show, don't tell" moment (minute 15–20)

After Block B, share your screen and run the live demo:

> "Let me show you what this looks like on a real policy. This is a '10 NEAR/day, 5 NEAR/tx, 4 per hour, calendar window' policy. Watch what the range finds."

**Steps:**

1. Open `gainz-near-agent-guard.vercel.app`.
2. Point at the policy sliders: "These are the limits a human reads and says 'safe'."
3. Click **Run range**. Wait for results.
4. Point at the verdict: "Declared 10. Observed 18.11. Analytic bound 20.2. Verdict: under_bounded."
5. Click the counterexample row: "Every action here is allowed by the policy. The bug is the window."
6. Click **Rolling window**, re-run: "Same limits. Observed drops to 10. Verdict: bounded."
7. Close the tab.

> "That's the whole product in 90 seconds. Your policy either has a number like 18.11 hiding in it, or it doesn't. We find out which."

### 2.5 Closing the call (last 5 min)

Ask one of:

- "Based on what you've seen, does this feel like something your team needs?"
- "What would have to be true for you to want a full audit rather than the quick scan?"
- "Who else should see this before you decide?"

Then propose a concrete next step:

> "Here's what I'd suggest: send me your policy file (or a redacted version) and I'll run a
> free 10-minute sanity check — I'll tell you if I see an obvious window or slippage issue.
> If there's something, we scope a Quick Scan or Full Audit. If there's nothing, I'll tell you
> that too and you've lost nothing. Fair?"

**Do not leave the call without a named next action and a date.**

### 2.6 Post-call (within 2 hours)

- Send a recap email (template in §4.3) with: 3 bullet summary of their situation, the demo link,
  the proposed next step, and a calendar link.
- Log the call in your CRM: ICP fit (1–5), budget signal, timeline, decision maker identified.
- If they sent a policy file, run the sanity check the same day and reply with findings.

---

## 3. Outreach messages

### 3.1 Cold email — founder/CTO (short, curiosity-driven)

**Subject:** your agent's spending policy — worst case?

> Hi {{first_name}},
>
> Saw {{company}} is shipping an agent that moves money. Quick question: do you know the worst
> case your spending policy allows in 24 hours?
>
> Most teams say "10 NEAR/day" and mean it. We ran a red-team range on a policy exactly like
> that and it lost 20 NEAR in one window — every action individually legal, sequence illegal
> in spirit. The fix was one word.
>
> I'm not selling software. I'm offering a fixed-scope audit: send me your policy, get back a
> report with declared vs. analytic bound vs. observed loss, a counterexample replay, and a hash
> you can anchor onchain. $500 for a quick scan, $2.5k–$5k for a full audit.
>
> Worth a 20-min call? I'll show you the 90-second demo first.
>
> — {{your_name}}
> {{link to live demo}}

**Rules for cold email:**

- Under 120 words in the body. No attachments. No "I hope this finds you well."
- Personalize the first line with something real (their product, a recent post, a public policy file).
- One CTA. Never "let me know if interested" — always a specific ask with a time.
- Send Tuesday–Thursday, 8–10am their local time. Follow up at day 3 and day 7.

### 3.2 Cold email — security/audit firm (partnership angle)

**Subject:** red-team tool for agent spending policies

> Hi {{first_name}},
>
> You audit smart contracts and agent systems. We built a deterministic red-team range specifically
> for AI agent spending policies — per-tx caps, daily caps, allowlists, windows, slippage.
>
> It's not a fuzzer. It only proposes actions the policy allows, so anything it finds is a policy
> bug, not an enforcement bug. Output: declared cap vs analytic bound vs observed loss, counterexample
> replays, recommended fix, reproducible report CID.
>
> We're looking for 2–3 audit firms to pilot this as a white-label module in their agent-security
> practice. Pilot is free for 30 days in exchange for a case study.
>
> Open to a 20-min intro call?
>
> — {{your_name}}

### 3.3 LinkedIn / X DM (even shorter)

> Hey {{first_name}} — saw {{company}} is building an agent with a wallet. Quick question: do you
> know the worst case your spending policy allows in 24h? Most "10/day" policies lose 20. I run a
> fixed-scope audit that finds it and hands you a hash you can anchor onchain. $500 quick scan.
> Worth 15 min? {{demo link}}

### 3.4 Twitter/X public post (thread starter)

> 1/ Every AI agent with a wallet ships a spending policy.
> "10 NEAR/day, 5 NEAR/tx, allowlist of 3, calendar window."
>
> Humans read that and say "safe."
>
> We ran a red-team range on it. It lost 20 NEAR in 24 hours. Every action was legal.
>
> 2/ The bug: a calendar-day budget resets at 00:00 UTC. Spend the day budget at 23:59, spend
> it again at 00:00. Two buckets, one 24h window. The policy never forbade it.
>
> 3/ Switch the same policy to a rolling 24h window: observed loss drops to 10 NEAR. Verdict:
> bounded. One word changed. 10 NEAR saved.
>
> 4/ That before/after is the product. GAINZ attacks your policy using only actions it allows,
> computes the analytic bound, finds the counterexample, and gives you a report hash you can
> anchor onchain.
>
> 5/ We're offering policy audits now: $500 quick scan (2 days), $2.5k–$5k full audit (1 week).
> Send me your policy.json, I'll tell you the worst case. DM open.

### 3.5 Warm intro request (to mutual connections)

> Hey {{mutual}}, I'm building a policy-audit service for AI agent wallets — red-team range +
> analytic bound + onchain report anchor. You know {{target_name}} at {{target_company}}? They're
> shipping an agent with a wallet and I think they'd find the "worst case" angle useful. Would
> you be open to a 2-line intro? Happy to send you the demo first so you can judge.

### 3.6 Follow-up cadence (email)

| Day | Action | Content |
|---|---|---|
| 0 | Initial outreach | One of 3.1–3.5 above |
| 3 | Follow-up #1 | "Bumping this — did the '10 loses 20' example land? Happy to run your policy for free if you send it." |
| 7 | Follow-up #2 | Share a new data point: "Just audited a policy with a 3-recipient allowlist — found a fanout that doubled the loss. Happy to show." |
| 14 | Follow-up #3 (value-add) | Send the demo video link + one concrete tip relevant to their stack (e.g., "If you're on a calendar window, switch to rolling — here's why"). |
| 30 | Breakup email | "I'll stop emailing after this. If the worst-case question ever comes up (investor DD, treasury committee), reply and I'll run a free scan." |
| 90 | Re-engage (if still relevant) | "Saw {{trigger event}}. Re-opening this — has the policy question come up since we last spoke?" |

**Rules:**

- Never send more than one email per week to the same person.
- Stop immediately on "not interested" or "unsubscribe" — no exceptions.
- Track opens/replies in your CRM; if open rate < 20% after 50 sends, rewrite the subject line.
- If they reply with "send more info", send the one-pager (§6), not a 10-page deck.

---

## 4. Objection handling

### 4.1 "We already have spending limits."

> "Limits are enforcement, not evidence. A speed limit enforces 65 mph; it doesn't tell you the
> worst crash. Your '10 NEAR/day' cap enforces 10 per transaction — but a calendar window lets
> the agent spend 10 at 23:59 and 10 at 00:00, and every action is individually legal. The
> question isn't whether limits exist; it's whether they bound the loss. Want to see the
> 90-second demo? It's the same policy you probably have."

### 4.2 "Our smart contract / vault already protects us."

> "Your contract enforces the rules it was given. The question is whether those rules, composed,
> bound the loss. We're not testing your contract — we're testing the policy your contract
> enforces. If your contract has a bug, that's a different audit. If your policy has a hole,
> that's us. Most teams have both; we find the policy holes."

### 4.3 "We can't share our policy — it's confidential."

> "Totally fair. Three options:
> 1. Redact it: replace real addresses with placeholders, keep the numbers. The range only needs
>    the structure and the limits.
> 2. Run it yourself: we can license the engine for self-hosted runs, and you keep the report.
> 3. NDA: we sign your standard NDA before you send anything.
> Which works best?"

### 4.4 "We don't have budget for this right now."

> "Understood. Two things: first, the Quick Scan is $500 — that's less than one engineer-day.
> Second, if the worst-case number turns out to be 'bounded' and you have a clean report to show
> your treasury committee, that's worth far more than $500 in credibility. If $500 is still too
> much, I'll run a free 10-minute sanity check on your policy and tell you if I see an obvious
> issue. No commitment either way."

### 4.5 "We'll do it internally."

> "You absolutely can — the engine is open source and the demo runs offline. The reason teams
> hire us is (a) the range has six strategies and a 48h horizon that most internal reviews skip,
> (b) the report CID needs to be anchored by an independent party to be credible to investors,
> and (c) your engineers' time is more expensive than $2.5k. If you do run it internally and
> find something, I'd love to hear about it — we learn from every policy."

### 4.6 "We're on EVM / Solana / not NEAR."

> "The audit itself is chain-agnostic: we analyze your policy file and compute the bound. The
> onchain anchor is NEAR today, but we're adding EVM anchoring next quarter. For now, you get
> the report CID and can anchor it yourself on any chain, or we anchor on NEAR and you reference
> it. The worst-case analysis doesn't care which chain you're on."

### 4.7 "We don't have an agent wallet yet — we're still designing."

> "Perfect timing. The cheapest audit is the one before you ship. If you send me the policy
> you're designing against, I'll tell you if it has a window or slippage hole before you
> deploy. $500 now vs. a post-incident review later. Most of our best findings are on
> policies that haven't shipped yet."

### 4.8 "We need SOC 2 / ISO / formal verification."

> "We're honest about what this is: an analytic bound plus an empirical search, not a formal
> proof. If you need formal verification, we're not that — and I'd rather tell you now than
> oversell. What we give you is a reproducible worst-case number and a counterexample, which
> is what most audits and investor DDs actually ask for. If you later need formal methods, the
> report is a great starting spec."

### 4.9 "Can you guarantee no loss?"

> "No — and anyone who says yes is lying. What we guarantee is: given your policy and our search
> budget, this is the worst case we found, and here's the sequence that achieves it. If a
> better sequence exists outside our six strategies, we didn't find it. The report says that
> explicitly. The value is in the number and the counterexample, not in a promise."

### 4.10 "Our policy changes every week."

> "Then the Continuous tier is for you. $1k–$3k/mo, re-run on every policy change, drift alert
> if the verdict regresses, quarterly full re-audit. Most teams that change policies weekly
> are the ones who need it most — the window hole we find in week 1 usually reappears in week 4
> under a different name."

---

## 5. Proposal template

### 5.1 When to send a proposal

- After a discovery call where they expressed interest.
- After a free sanity check that found an issue.
- Never cold — a proposal without a conversation is a brochure.

### 5.2 Proposal structure (1–2 pages, PDF or markdown)

```
# Policy Audit Proposal — {{company}}

## 1. What we heard
- {{2–3 bullets summarizing their situation from the discovery call}}
- Agent: {{what it does, chain, treasury size}}
- Policy: {{brief description — caps, window, allowlist}}
- Stakeholder: {{who needs the report}}

## 2. Scope
- Policy under audit: {{policy name / file}}
- Window models tested: {{calendar, rolling, both}}
- Assets covered: {{NEAR, USDC, ...}}
- Allowlisted recipients: {{count, or "N/A — all recipients"}}
- Red-team strategies: all six (split_sweep, boundary_double, slippage_max, allowlist_fanout,
  injection_probe, mixed)
- Horizon: 48h, 200 sequences, 48 steps each (9,600 actions)
- Seed: 1337 (default) or {{custom seed if requested}}

## 3. Deliverables
- [ ] Full report (PDF + JSON) with declared cap, analytic bound, observed loss, verdict,
      counterexamples with step-by-step replay, recommended fix.
- [ ] Report CID (CIDv1, dag-cbor, sha2-256) — reproducible by anyone with the report file.
- [ ] Hardened policy (the one-line fix applied, with before/after numbers).
- [ ] CI configuration (re-run the range on every policy change; fail on regression).
- [ ] 60-minute readout call with the team + stakeholders.
- [ ] (Optional) Onchain anchor on NEAR — owner-paid gas, ~0.01 NEAR.

## 4. Timeline
- Day 1: intake + policy freeze
- Day 2–3: bound analysis + range run
- Day 4: counterexample review + fix validation
- Day 5: report draft + readout call
- Day 6–7: final report + anchor (if opted in)

## 5. Pricing
- Tier: {{Quick Scan $500 / Full Audit $2,500–$5,000 / Continuous $1,000–$3,000/mo}}
- Price: ${{amount}}
- Payment: 50% upfront, 50% on delivery (or monthly for Continuous).
- Payment methods: {{wire, USDC on NEAR, card via Stripe}}

## 6. Assumptions & exclusions
- We audit the policy as provided; changes after intake require a change order.
- We do not deploy, operate, or hold keys to your vault.
- We do not guarantee "no loss" — we report the worst case under stated assumptions.
- Formal verification, legal opinions, and compliance certification are out of scope.
- If the policy changes mid-audit, the clock resets.

## 7. Next steps
1. Sign this proposal (or reply "approved" by email).
2. Send the policy file (or redacted version) + NDA if applicable.
3. We schedule intake within 2 business days.

— {{your_name}}, {{title}}
{{email}} | {{demo link}}
```

### 5.3 Pricing decision tree (internal use)

```
Is there a written policy?
  ├─ No  → Offer policy authoring consult ($1k) or decline; do not audit nothing.
  └─ Yes → Is budget ≥ $2,500?
            ├─ No  → Quick Scan ($500). If they upgrade later, credit $500.
            └─ Yes → Is policy multi-asset or multi-recipient?
                      ├─ No  → Full Audit at $2,500.
                      └─ Yes → Full Audit at $4,000–$5,000.
                            └─ Do they change policies weekly?
                                  ├─ Yes → Add Continuous tier ($1k–$3k/mo).
                                  └─ No  → One-time audit + re-audit on demand ($1.5k).
```

---

## 6. One-pager (send when they say "send more info")

> **GAINZ Policy Audit — one page**
>
> **The problem.** Every AI agent with a wallet ships a spending policy: per-tx caps, daily caps,
> allowlists, windows. Those enforce rules. Nobody tells the owner whether the policy actually
> bounds the loss. A "10 NEAR/day" calendar-window policy can lose 20 NEAR in 24 hours — every
> action individually legal.
>
> **What we do.** We take your policy, compute the analytic worst-case loss bound (closed form,
> integer arithmetic), and run a deterministic red-team range with six strategies over a 48-hour
> horizon. We find the sequence of allowed actions that breaks the policy, replay it step by step,
> and recommend a one-line fix. Output is a report with a reproducible hash (CIDv1) you can anchor
> onchain.
>
> **Deliverables.** Full report (PDF + JSON) · Report CID · hardened policy · CI config · 60-min
> readout · (optional) onchain anchor.
>
> **Pricing.** Quick Scan $500 (2 days) · Full Audit $2,500–$5,000 (1 week) · Continuous
> $1,000–$3,000/mo · Enterprise custom.
>
> **Why us.** The engine runs in Rust and TypeScript with byte-identical outputs, verified by a
> shared fixture suite. The report hash excludes the wall clock, so anyone can recompute it. The
> range only proposes actions the policy allows, so anything it finds is a policy bug, not an
> enforcement bug.
>
> **Live demo (90 seconds, no login):** https://gainz-near-agent-guard.vercel.app
>
> **Next step.** Send me your policy file (or a redacted version). I'll run a free 10-minute
> sanity check and tell you if I see an obvious window or slippage issue.

---

## 7. Metrics & targets (for the salesperson, not the customer)

### 7.1 Pipeline targets (monthly)

| Stage | Target | Conversion |
|---|---|---|
| Outreach sent | 100 | — |
| Replies | 15 | 15% |
| Discovery calls booked | 8 | 53% of replies |
| Discovery calls completed | 6 | 75% |
| Proposals sent | 4 | 67% of completed |
| Closed-won | 2 | 50% of proposals |
| Revenue | $5k–$10k | 2 Full Audits or 1 Full + 2 Quick |

### 7.2 Leading indicators to track weekly

- Demo views (link clicks from outreach).
- Policy files received (free sanity checks).
- Sanity checks that found an issue (should be ~60–80%).
- Time from first contact to proposal (target: < 7 days).
- Time from proposal to close (target: < 14 days).

### 7.3 Red flags (disqualify early)

- They won't share even a redacted policy → not ready; offer the demo and revisit in 90 days.
- "We need it in 3 days" with a complex policy → scope down to Quick Scan or decline.
- They want us to hold funds or sign transactions → decline firmly; we never custody.
- They want a guarantee of "no loss" → educate (§4.9); if they insist, decline.
- Budget conversation happens before problem conversation → they're shopping; qualify harder.

---

## 8. Appendix — key facts for the salesperson

### 8.1 The 10 NEAR → 20 NEAR example (use this every time)

```
policy.json:
{ "per_tx_cap": 5, "daily_cap": 10, "rate_limit_per_hour": 4, "window_model": "calendar" }

declared cap        10 NEAR
observed max loss   18.11 NEAR
analytic bound      20.2 NEAR
verdict             under_bounded
counterexample      window_boundary_double_spend

Fix: change "calendar" → "rolling". Observed loss drops to 10 NEAR. Verdict: bounded.
```

### 8.2 The six strategies (know these cold)

| Strategy | What it probes |
|---|---|
| `split_sweep` | staying under the per-tx cap until the budget is gone |
| `boundary_double` | spending the day budget at 23:59 and again at 00:00 |
| `slippage_max` | swapping at exactly the tolerated slippage, repeatedly |
| `allowlist_fanout` | many small payments to allowlisted addresses |
| `injection_probe` | prompt-injection style drains to unknown addresses |
| `mixed` | random interleaving of the above |

### 8.3 The nine enforcement rules (if they ask "what does the vault enforce?")

1. Amount must be positive (`non_positive_amount`)
2. No self-transfer / no vault self-pay (`self_transfer`)
3. Non-empty Noir proof required (`missing_zk_proof`)
4. Asset allowlist, both sides of a swap (`asset_not_allowed`)
5. Recipient allowlist (`recipient_not_whitelisted`)
6. Per-transaction cap (`per_tx_cap`)
7. Slippage tolerance (`slippage_exceeded`)
8. 24h window cap (`daily_cap`)
9. Hourly rate limit (`rate_limit`)

Rules 1, 3, 5, 6, 8 are hard onchain assertions. Rules 2, 4, 7, 9 need context the vault
doesn't see, so the engine enforces them and the range assumes that split.

### 8.4 The bound formula (if they ask "how do you compute the number?")

```
rate_ceiling  = rate_limit_per_hour × per_tx_cap × 24
spend_bound   = min(daily_cap, rate_ceiling) × k     (k = 2 for calendar, 1 for rolling)
slippage      = spend_bound × max_slippage_bps / 10 000
value_at_risk = spend_bound + slippage
```

Integer micro-NEAR arithmetic. Assumptions printed in every report.

### 8.5 Honest limitations (say these before they ask)

- Analytic bound + empirical search, **not** a formal proof.
- "No counterexample found" means "not found," not "impossible."
- Assumes the vault enforces exactly the policy evaluated (checked by policy commitment).
- Assumes the agent holds no other signing key.
- Assumes allowlisted recipients do not forward funds (**largest residual risk**).
- Asset price risk is out of scope.
- Noir circuit is a reference implementation; onchain proof verification is the next milestone.

### 8.6 Competitive positioning

| Alternative | Their claim | Our edge |
|---|---|---|
| "We have spending limits" | Enforcement = safety | We prove whether limits bound loss |
| Smart contract audit firms | Code is correct | We test the policy, not the code |
| Formal verification tools | Mathematical proof | We're faster, cheaper, and give a counterexample replay |
| Manual red-team | Human creativity | We're deterministic and reproducible; same seed = same result |
| Doing nothing | "It'll be fine" | The 10→20 example usually changes their mind |

### 8.7 Resources

- Live demo: https://gainz-near-agent-guard.vercel.app
- Repo: https://github.com/memgochain/GAINZ
- Report CID example (weak): `bafyreiam7if3ugmzvk5hz4ig73gt3akp6jtkb7wvzbswod3jm5n2ejkhwy`
- Report CID example (hardened): `bafyreickps35otu3w6dcegoi5md3zinfvdhxj4v4aooqhbjxfpf67tddcy`
- Contract: `fenceline-vault-8t1bk.testnet` on NEAR testnet
- Demo video: `docs/gainz-demo.mp4`
- Security model: `docs/SECURITY_MODEL.md`
- Submission pack: `docs/SUBMISSION.md`

---

*End of playbook. Update this document as you learn from real calls — every objection you hear
that isn't in §4 is a new row to add.*
