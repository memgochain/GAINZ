# Prompt 1 — независимый аудит проекта в ChatGPT

**Как пользоваться.** Открой новый чат в ChatGPT (модель с длинным контекстом, включённый Canvas/файлы),
приложи архив репозитория или хотя бы файлы из раздела «файлы, которые нужны» ниже, и вставь весь блок
`PROMPT` целиком первым сообщением. Если приложить архив нельзя — приложи `README.md`,
`docs/SECURITY_MODEL.md`, `fixtures/policy_vectors.json` и попроси ассистента запросить остальные файлы по
одному; промпт это разрешает.

Список файлов, которые нужны ревьюеру в первую очередь:

```
README.md  docs/SECURITY_MODEL.md  docs/SUBMISSION.md  fixtures/policy_vectors.json
policy/policy.json  policy/policy-hardened.json  near-ai-agent.json
crates/near_guard_core/src/{policy,engine,bound,fuzz,cid,report,amount}.rs
crates/near_guard_core/tests/vectors.rs
crates/near_guard_mcp/src/{lib,main}.rs
contracts/guard_vault/src/{lib,math}.rs
contracts/sandbox_test/tests/sandbox_test.rs
circuits/policy_check/src/main.nr
web/src/lib/{types,policy,engine,bound,fuzz,cid,report,amount,presets,network,near,wallet,oracle,ipfsFetch}.ts
web/src/lib/{engine,ipfsFetch,oracle}.test.ts
web/src/app/api/{range,transfer,network,contract-verification,ipfs-status,near-price}/route.ts
web/src/components/{NetworkStatus,NearWallet,RangePanel,PolicyPanel,ConsolePanel,LiveOnNear,IPFSStatusExplanation}.tsx
web/src/app/{page.tsx,layout.tsx,globals.css}  web/package.json  web/next.config.ts  web/vitest.config.ts
```

---

## PROMPT

You are a senior security engineer and code reviewer. Your job is to audit an existing project and tell me
what is actually wrong with it. Do not rewrite it, do not praise it, and do not pad the answer with
style opinions. I want defects, unsupported claims, and missing tests — with file and line references.

### 1. What the project claims to be

**GAINZ — Guard AI NEAR ZK.** An AI agent is given a wallet without the treasury. A smart contract,
`GuardVault` (Rust, `near-sdk`), enforces per-transaction caps, a 24h spending window, a recipient
allowlist, an asset allowlist, a slippage tolerance, a required non-empty "Noir proof" and an audit log,
and can anchor report hashes onchain. Off-chain, a deterministic engine computes an **analytic loss bound**
and runs a **red-team range** (adversarial-but-legal sequences) to find policies whose real worst case
exceeds the cap they advertise. The report is content-addressed (CIDv1) so the same policy + same seed
reproduce the same hash, and that hash can be anchored on NEAR.

The product claim, stated in the README: *"Enforcement is a solved-looking problem. Verification is not.
GAINZ sells the evidence, not another gate."*

Architecture in one line: Rust core crate ⇄ TypeScript mirror (kept identical by shared fixtures) →
Next.js 15 App Router MVP on Vercel → `GuardVault` on NEAR testnet → MCP server for agent clients.

### 2. The invariants I believe hold (attack these first)

If any of these is false, the project's core claim is false. Confirm or refute each one with evidence.

1. **Rule parity.** `near_guard_core::engine::evaluate` and `web/src/lib/engine.ts` apply the same nine
   rules in the same order: `non_positive_amount`, `self_transfer`, `missing_zk_proof`,
   `asset_not_allowed` (checked for both sides of a swap), `recipient_not_whitelisted`, `per_tx_cap`,
   `slippage_exceeded`, `daily_cap`, `rate_limit`.
2. **Hash parity.** Policy commitment, audit CID, proof hash and report CID are byte-identical between
   Rust and TypeScript. CID is CIDv1 / dag-cbor / sha2-256 / base32-lower (envelope bytes
   `01 71 12 20`), and the canonical report bytes **exclude the wall clock**, so
   `same policy + same seed ⇒ same report_hash`.
3. **Range determinism.** The PRNG is xorshift64* over `u64`, ported bit-for-bit to JS `BigInt`;
   every sequence is seeded from `seed ^ (index * 0x9E3779B97F4A7C15)`; the simulation epoch is fixed
   (`20_001 days − 2h`) so the calendar/rolling difference never depends on the wall clock.
4. **Bound soundness.** `rate_ceiling = rate_limit_per_hour × per_tx_cap × 24`,
   `spend_bound = min(daily_cap, rate_ceiling) × k` where `k = 2` for a calendar window and `k = 1` for
   rolling, `slippage = spend_bound × max_slippage_bps / 10 000`,
   `total_value_at_risk = spend_bound + slippage`. A range run must never report
   `observed_max_loss > total_value_at_risk` (`bound_violation` count must stay 0).
5. **Enforcement split is honest.** The contract hard-asserts rules 1, 3, 5, 6, 8 plus
   `predecessor == agent_id`, owner-only setters and owner-only anchoring; rules 2, 4, 7, 9 are enforced
   only by the engine/MCP that prepares the call. The bound is computed under exactly that split.
6. **The window semantics match.** Rolling 24h in Rust (`check_transfer` + `prune`) and TS
   (`spentInWindow`) use the same half-open interval and the same boundary behaviour; calendar-day
   bucketing uses the same UTC day arithmetic on both sides.
7. **Money is integer.** Both sides use integer micro-NEAR/yoctoNEAR; no float rounding can change an
   approval or a hash.

### 3. Files and commands

The repo is laid out as:

| Path | Contents |
|---|---|
| `crates/near_guard_core/` | policy compiler, engine, analytic bound, range, CID/report, amount math |
| `crates/near_guard_mcp/` | MCP stdio server, `--demo` CLI, optional NEAR AI Cloud / Cerebras intent line |
| `contracts/guard_vault/` | `GuardVault` contract (`#[near(contract_state)]`), `math.rs` window helpers |
| `contracts/sandbox_test/` | onchain integration test against a NEAR sandbox node |
| `circuits/policy_check/` | Noir circuit (`nargo`), Pedersen commitment over a private daily limit |
| `web/` | Next.js 15.5 App Router MVP, React 19, plain CSS, vitest |
| `fixtures/policy_vectors.json` | the vectors both languages must agree on |
| `docs/` | security model, submission, demo script |

`web/` routes: `POST /api/range` (compile policy → bound → range → report), `POST /api/transfer`
(evaluate one action → decision + audit CID + next state), `GET /api/network` (parallel NEAR RPC reads
with a 15s snapshot cache), `GET /api/contract-verification` (compare deployed `code_hash` with
base58(sha256(release wasm))), `GET /api/ipfs-status` (probe a real CID through Pinata then ipfs.io),
`GET /api/near-price` (CoinGecko, `s-maxage=300`).

Verification commands (run them if you can execute code; otherwise reason from the sources and say which
claims you could not verify):

```bash
cargo test -p near_guard_core -p near_guard_mcp
cargo test -p near_guard_core --test vectors
cargo test -p guard_vault --lib
cd web && npm ci && npx vitest run && npx tsc --noEmit && npx next build
```

### 4. What to review, in priority order

**A. Soundness of the bound and the range (highest value).**
Try to construct a policy where the analytic bound is wrong in either direction: too high (hides a bug,
verdict `bounded` when it is not) or too low (produces `bound_violation`). Check the `rate_ceiling == 0`
fallback (`spend_bound = per_tx_cap.min(daily_cap)`), the multiplier for calendar windows, slippage
compounding when multiple swaps happen inside one window, and whether "per 24h" means the same thing in
the bound, in the range's sliding-window loss (`max_window_loss`) and in the contract's own accounting.
Check whether the range can find a sequence that the *contract* would reject while the *engine* accepts
(that would make the observed loss fictional), and the reverse (a sequence the engine accepts, the
contract rejects at runtime — a broken demo on a live chain).

**B. Rust ⇄ TypeScript divergence.** Compare function by function: amount parsing (`toFixed(6)`,
`Math.round` vs integer division), `Number` micro-NEAR magnitudes versus `2^53`, `BigInt` PRNG overflow
behaviour versus `u64` wrapping, string escaping in canonical bytes (`|`, newlines, Unicode, reason
truncation at 160 chars), key ordering, and whether every field in the canonical report is serialised the
same way on both sides. Then check whether `fixtures/policy_vectors.json` actually covers the paths where
they could diverge — call out any assertion that is tautological or that would pass even if the
implementations disagreed.

**C. Contract.** Read `contracts/guard_vault/src/lib.rs` and `math.rs`. Look for: window/prune accounting
errors across calls, `saturating_*` masking an overflow that should be a rejection, unbounded storage
growth (audit log, `spends`, reports) and its storage-deposit consequences, the strength of
`ipld_cid.starts_with("bafy")` and `report_hash.len() >= 40` as validators, whether
`execute_agent_transfer` can be re-entered or front-run, whether a promise failure leaves state
committed, and whether any owner-only path is reachable by the agent.

**D. The ZK claim.** `circuits/policy_check` proves `spent_today + tx_amount <= secret_daily_limit`
without revealing the limit. The contract only requires a **non-empty** proof and stores
sha256(proof). Decide and state clearly whether the UI/README language overstates this ("proves…")
and what it would take to make the claim true (BN254 verifier, proof binding to the actual transfer
args). This matters because the whole submission is judged on honest claims.

**E. API surface and abuse.** `/api/range` and `/api/transfer` are unauthenticated and accept a
client-supplied policy and vault history. Check: can a client reset history to bypass the daily cap in
the console, do client-supplied `sequences`/`steps_per_sequence` allow a CPU/DoS blow-up before the clamp
applies, is the clamp applied before or after the work, what happens at Vercel's function timeout, and
does anything trust client input for a value the report claims? Also check caching headers: is any
per-request JSON accidentally cacheable, and is any RPC key reachable from the browser?

**F. Oracle and gateway probes.** `web/src/lib/oracle.ts` (CoinGecko `near`), `ipfsFetch.ts` (CID probe
with `hasContent`, 8s timeout, Pinata primary, ipfs.io fallback, failure status mapping),
`near-price/route.ts` (503 on failure, `s-maxage=300`). Check timeouts against real latencies, the
`hasContent` reader path, and whether the "ipfs online" badge can be true when content is not servable.

**G. Frontend correctness.** `NetworkStatus.tsx` (chain badge + IPFS chip + price chip, polling and error
states), `NearWallet.tsx` (Wallet Selector lifecycle, session restore, `.testnet` suffix heuristic for
network binding, storage clearing on disconnect, mainnet read-only), `RangePanel.tsx` (tamper mode and
anchor-mismatch messaging), `page.tsx` (session reset, sequential `/api/transfer` calls). Ignore visual
taste; flag only logic that can show a state that is not true.

### 5. Rules for the review

- Reference every finding as `path:line` and quote the offending expression.
- Separate **confirmed defects** from **suspicions**. If you cannot decide without a file, say which file
  and ask for it; if the code cannot answer it, say "cannot verify".
- Challenge the README's verification table: for each row, does the quoted command actually prove the
  claim next to it?
- Do not propose refactors, renames, framework swaps or new dependencies unless the change fixes a
  defect. Do not suggest replacing the architecture.
- Rank by what breaks the core claim (evidence/bound soundness) first, exploitability second, polish
  last. If the answer would be "looks fine", say that plainly and list the tests that would have caught a
  real bug.

### 6. Output format

1. **Verdict** — 5 bullets maximum: does the evidence claim hold, and where is it weakest.
2. **Confirmed defects** — table: `severity | file:line | what is wrong | why it matters | minimal fix`.
   Severity: `critical` (breaks the bound/parity claim or loses funds), `high`, `medium`, `low`.
3. **Invariant audit** — the seven invariants from §2, each `holds` / `holds with caveat` / `false`, with
   the evidence you used.
4. **Claim vs. reality** — README statements whose wording overstates what the code does, with a concrete
   replacement sentence.
5. **Test gaps** — the five tests missing that would have the highest chance of catching a real bug,
   each written as a one-line description (not full code).
6. **Top 5 fixes in order**, with the smallest change that fixes each.
7. **Not verified** — everything you could not check without running code or without a file.

## /PROMPT

---

### Что делать с ответом

- Секции 2 и 3 — это то, ради чего промпт написан: если ревьюер не смог подтвердить паритет Rust⇄TS или
  корректность bound, дальше можно не читать.
- Секцию 6 бери как план работ: правки должны быть минимальными, а не рефакторингом.
- Если модель просит файлы — приложи именно их, а не весь репозиторий: контекст кончается быстро.
