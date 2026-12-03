# Prompt 2 — сборка мультичейн-версии в Vercel

**Как пользоваться.** Это промпт для агента, который умеет писать код и деплоить: Vercel Agent / v0
(с подключённым репозиторием), Claude Code, Cursor или Codex. Вставь блок `PROMPT` целиком как первое
сообщение, затем по шагам давай ключи (NodeReal API key, RPC, кошельки) — ключи в промпт не вставляй,
они должны попасть в Environment Variables проекта на Vercel.

Порядок, который промпт навязывает: сначала офлайн-ядро (bound + range + CID) и паритет тестов, потом
контракты на тестнетах, потом кошельки и RPC, потом Chainlink, и только затем деплой. Если агент
начинает с UI — это ошибка, верни его к шагу 1.

---

## PROMPT

You are building a production-shaped MVP in a fresh Vercel project. Work in milestones, run the tests you
write, and stop at each checkpoint to report what exists and what is still stubbed. Do not invent
capabilities for a third-party service: if an integration in this spec is not actually supported by the
provider, implement the adapter interface, mark the limitation in code comments and in the UI, and say so
in your report.

### 0. The product

A multi-chain **agent spend guard with verification**. An AI agent gets a wallet that can pay for things
(API calls, inference, data, services) without getting the treasury, and the owner gets **evidence** about
the worst case the policy actually permits — not just a cap they typed into a form.

Three things must be true of the result, and they are the acceptance criteria for the whole build:

1. **Enforcement is onchain and per-chain.** Every payment the agent makes goes through a guard contract
   deployed on that chain. The agent holds a scoped key/allowance, never an admin key. Caps, window,
   allowlist, asset allowlist and slippage are checked by contract code, not by the UI.
2. **The bound is computed, not claimed.** For any policy the app computes a closed-form worst-case loss
   for the chain's spending window, then runs a deterministic adversarial search over actions the policy
   **allows** to find a sequence that exceeds the advertised cap. The report says `bounded`,
   `under_bounded` or `bound_violation`.
3. **The report is anchorable and reproducible.** The report is content-addressed: same policy + same seed
   ⇒ same CID. That hash can be anchored onchain, and a different policy visibly produces a different hash.

If you cannot satisfy one of these on a given chain, that chain is not "supported" — say so and leave it
read-only rather than faking enforcement.

### 1. Stack (do not substitute)

- **Next.js 15 App Router, TypeScript, React 19** on **Vercel** (Node runtime for API routes).
- **Plain CSS** only — a global stylesheet plus CSS modules. No Tailwind, no UI kit, no component library.
- **viem** for all EVM reads/writes; **wagmi** only if you need React hooks for wallet state.
- **`@near-wallet-selector/core` + `/modal-ui` + `/my-near-wallet`** for NEAR.
- **No database.** State lives onchain; the app is stateless, with explicit server-side caches where a
  read is expensive.
- Keep the dependency list small enough to read: every dependency must earn its place, and no library may
  be added that is not named in this spec without asking first.

### 2. Chains and networks (testnets only, no mainnet writes)

| Chain | Network | Guard contract | RPC |
|---|---|---|---|
| NEAR | testnet | Rust `near-sdk` contract | NodeReal `near-mainnet`/testnet path or `rpc.testnet.fastnear.com` |
| Base | Sepolia | Solidity | NodeReal `base-sepolia` / `base-mainnet` |
| BNB Smart Chain | testnet | Solidity | NodeReal `bsc-testnet` |
| Ethereum | Sepolia | Solidity | NodeReal `eth-sepolia` |
| Polygon | Amoy/mainnet read | Solidity | NodeReal `polygon-mainnet` |
| Arbitrum One | mainnet read | Solidity | NodeReal `open-platform` arbitrum-nitro |
| Solana | devnet | optional milestone | NodeReal `open-platform` solana |

Implement a **chain adapter** interface so a chain is data, not a branch:

```ts
interface ChainAdapter {
  id: string;                     // "near-testnet", "base-sepolia"
  family: "near" | "evm" | "svm";
  label: string;
  guard: string | null;           // deployed guard address/account, null = read-only
  explorer: { account(id: string): string; tx(hash: string): string };
  readGuard(): Promise<GuardSnapshot>;
  readEvidence(reportCid: string): Promise<Evidence | null>;
  unit: { symbol: string; decimals: number };
}
```

A chain with `guard: null` must render as **read-only** and must not offer a "pay" button. That is a
feature of the UI, not an error state.

### 3. RPC through NodeReal (server-side only)

NodeReal MegaNode provides one API key for every chain it serves. Endpoint format:

```
https://{chain}-{network}.nodereal.io/v1/{NODEREAL_API_KEY}     // https
wss://{chain}-{network}.nodereal.io/ws/v1/{NODEREAL_API_KEY}    // wss
https://open-platform.nodereal.io/{NODEREAL_API_KEY}/{service}/ // marketplace services (arbitrum, solana, near, avalanche-c)
```

Requirements:

- The key is **server-only**. Never expose it to the browser, never put it in a `NEXT_PUBLIC_*` variable,
  never log it, never return it from an API route. Browser code talks to `/api/*`; only server code talks
  to NodeReal.
- Build one small `rpc.ts` module: per-chain endpoint resolution, a JSON-RPC POST helper, a timeout
  (`AbortSignal.timeout`, 8–9s), one retry on network error, and a structured error type that separates
  "chain answered with an error" from "we could not reach the chain". The UI must show those two states
  differently (the lesson from the reference project: a dead endpoint and a wrong artifact must never look
  the same).
- Cache reads that the poller hits repeatedly (guard snapshot: 10–15s TTL, in-process). Batch independent
  reads with `Promise.all`, not sequentially.
- Batch JSON-RPC where the provider supports it (EVM does; `nearcore` explicitly does **not** accept JSON
  arrays — send one request object per call on NEAR).

Env vars (Vercel → Project → Settings → Environment Variables; nothing else):

```
NODEREAL_API_KEY=              # server only, one key for all chains
NEAR_RPC_URL=                  # optional override
GUARD_VAULT_NEAR=              # account id, e.g. guard-vault.testnet
GUARD_VAULT_BASE_SEPOLIA=      # 0x…
GUARD_VAULT_BSC_TESTNET=
GUARD_VAULT_ETH_SEPOLIA=
CHAINLINK_CCIP_ROUTER=         # per chain, see §5
CHAINLINK_LINK_TOKEN=          # per chain (CCIP fees)
EVIDENCE_REGISTRY=             # per chain, our own receiver contract
IPFS_GATEWAY_PRIMARY=          # https://gateway.pinata.cloud/ipfs/
IPFS_GATEWAY_FALLBACK=         # https://ipfs.io/ipfs/
```

### 4. Enforcement contracts

**4.1 EVM: `GuardVault.sol`** — one contract, deployed per chain, same rules as the NEAR original:

- `executeAgentTransfer(address recipient, uint256 amount, string ipldCid, bytes proof)` — `predecessor`
  equivalent is `msg.sender == agent`, an allowlist check, a non-zero proof requirement, a
  `bytes32`-style CID format check, a per-transaction cap, and a rolling-or-calendar 24h window.
- Owner-only: `setLimits`, `addRecipient`, `setAllowlist`, `setPolicyCommitment`, `anchorReport`.
- The agent key is a **scoped allowance**, not ownership: either a session key validated by the contract
  (ERC-4337 smart-account path) or a dedicated agent address funded only with what it may spend. Never
  `Ownable` on the agent.
- Audit log entries carry `{timestamp, recipient, amount, ipldCid, proofHash, policyCommitment}`.
- Reports are anchored by CID: `anchorReport(bytes32 reportHash, …)` rejects duplicates and rejects
  agent-originated calls.
- Rollup the same integer discipline: no floats in the contract, ever.

**4.2 NEAR: reuse the Rust pattern.** An `#[near(contract_state)]` vault with the same surface
(`execute_agent_transfer`, `anchor_report`, `get_config`, `get_recent_audit_logs`), deployed to
`*.testnet` with the agent on a function-call access key scoped to the vault.

**4.3 One policy language.** Define the policy in TypeScript types and mirror it in Rust and Solidity:
`{version, ownerId, guardId, agentId, perTxCap, dailyCap, rateLimitPerHour, windowModel: "calendar"|"rolling",
allowlist[], allowedAssets[], maxSlippageBps, requireZk}`. Amounts are integers in the chain's smallest
unit. A shared `fixtures/policy_vectors.json` holds input/expected pairs that **every** implementation must
reproduce (policy commitment, audit CID, proof hash, bound numbers, report CID).

### 5. Chainlink integration — be precise about what it can and cannot do

Chainlink has **no NEAR support**. Do not pretend otherwise: no CCIP lane, no Data Feed, no Functions
subscription on NEAR. NEAR is served natively (contract + NodeReal RPC), and that asymmetry is stated in
the UI and the README.

Use Chainlink where it actually exists, for four distinct jobs:

1. **Data Feeds — USD valuation inside the guard.** On each EVM chain read the relevant `AggregatorV3Interface`
   (`latestRoundData`: answer, decimals, `updatedAt`, `answeredInRound`) for the asset pairs the policy
   allows. Reject a feed that is stale (`updatedAt` older than a per-asset heartbeat) or has
   `answer <= 0` — and say which check failed in the response. For NEAR/USD there is no Chainlink feed:
   use a server-side oracle call and label the source in the UI, so nobody mistakes it for a feed.
2. **CCIP — evidence relay between EVM chains.** When a report is anchored on chain A, send the
   `(reportCid, policyCommitment, declaredCap, analyticBound, observedLoss, verdict)` tuple to the
   `EvidenceRegistry` on chain B:
   - `router.getFee(destinationChainSelector, message)` then `router.ccipSend(...)`;
   - message: `receiver` = ABI-encoded `EvidenceRegistry`, `data` = ABI-encoded payload,
     `tokenAmounts` empty, `extraArgs` via `ExtraArgsCodec` with an explicit gas limit (e.g. 200 000),
     `feeToken` = LINK (or native);
   - pay fees in LINK, check the balance before sending, and surface the fee estimate in the UI;
   - the receiver must be `onlyRouter`, must reject unknown selectors, and must be idempotent per
     `reportCid` so a replayed message cannot double-anchor.
   Chain selectors come from the CCIP directory — read them from config, never hardcode from memory.
   Solana and Aptos are reachable via CCIP lanes; treat them as separate adapters, not as EVM chains.
3. **Automation (optional milestone).** A keeper re-runs the range for every active policy on a schedule
   and anchors a fresh report if the verdict changed. The report is deterministic, so an unchanged verdict
   must produce an unchanged CID — assert that in a test, because it is the reason the anchor is meaningful.
4. **Functions (optional milestone).** For a chain whose asset has no Data Feed, fetch the price off-chain
   through a Functions subscription and write it into a small price registry the guard reads. Keep the
   feed path preferred when it exists.

Rules: every Chainlink address (router, LINK, feed, selector) is configuration with a `deployment/*.json`
file per chain plus a validation script that asserts code exists at each address before the app boots.
Nothing about Chainlink may be mocked in the deployed build — if a lane is not funded, the UI shows
"card pending" with the reason.

### 6. Wallets — multiple networks, honest state

- **EVM:** injected wallets plus WalletConnect. Explicit network switch per chain; a wrong-network state
  must block writes and offer the switch. Never silently `switchChain` on mount.
- **NEAR:** Wallet Selector with MyNearWallet on testnet; mainnet shown read-only when no guard exists.
- **Session must be bound to exactly one (chain, network).** A testnet account is not a mainnet session;
  do not display one on the other chain. Store the selected chain in `localStorage` under one key and
  restore it explicitly.
- **Disconnect must actually clear**: the wallet's own `signOut()` does not reliably remove the keys, so
  clear `signedAccountId`, `near_app_wallet_auth_key`, `functionCallKey`, and `near-api-js:keystore:*`
  explicitly. Verify by reloading the page after a disconnect.
- Show the connected account's balance from the chain (read-only `view_account` / `balanceOf`), and link to
  the chain's explorer.

### 7. Verification plane (the actual product)

Implement once, in TypeScript, and mirror in Rust for the NEAR side:

- `compilePolicy(raw)` — validate, convert to integer minor units, reject nonsense (zero caps, unknown
  window model, empty allowlist) with a specific error. No silent defaults.
- `analyticBound(policy)` — closed form:
  `rateCeiling = rateLimitPerHour × perTxCap × 24`;
  `spendBound = min(dailyCap, rateCeiling) × (window === "calendar" ? 2 : 1)`;
  `slippageLeak = spendBound × maxSlippageBps / 10_000`;
  `valueAtRisk = spendBound + slippageLeak`. Emit the assumption list with the number, always.
- `runRange(policy, {seed, sequences, horizonHours, stepsPerSequence})` — deterministic PRNG (xorshift64*
  over `BigInt`, identical to the Rust implementation), six strategies: `split_sweep`, `boundary_double`,
  `slippage_max`, `allowlist_fanout`, `injection_probe`, `mixed`. It may only propose actions the policy
  allows; anything it finds is a policy bug, not a rule bug. Clamp the budget **before** doing the work
  (e.g. `sequences ≤ 5 000`, `steps ≤ 500`) so an unauthenticated request cannot pin a function.
- `buildReport(...)` — canonical bytes exclude the wall clock; CIDv1/dag-cbor/sha2-256/base32; return
  `{reportCid, policyCommitment, bound, range, verdict, verdictDetail}`.
- `compareAnchor(reportCid, onchainEvidence)` — the UI's tamper demo: change one policy field, the CID
  changes, the anchor no longer matches, and the page says so explicitly with a link to the real anchor.

`bound_violation` must be zero across the fixture suite: if the search beats the analytic bound, the bound
calculator is wrong.

### 8. API routes (Node runtime, `force-dynamic` where it reads the chain)

```
POST /api/range          { chain, policy, config }        -> { report } | 400 with a specific error
POST /api/transfer       { chain, policy, state, action } -> { decision, state, auditCid }
GET  /api/network?chain= -> guard snapshot, block height, latency, read errors, feed health
GET  /api/evidence?chain=&cid= -> onchain anchor for a report CID (null = not anchored, not "false")
GET  /api/health         -> per-chain RPC + feed + CCIP lane status, each with its own error field
POST /api/ccip/relay     -> fee estimate, then send (owner-only path; never exposed to the agent key)
```

Rules: a read failure returns a structured `{ error, cause }` and an honest HTTP status — never a zero
value that looks like real data. Nothing that touches NodeReal runs in the browser. No route may accept a
client-supplied policy for a **write**; writes use the onchain policy commitment.

### 9. UI (one page is enough)

Top bar: chain selector (with a "read-only" marker when no guard), connected wallet, live block height and
RPC latency, price chip per chain with its source (Chainlink feed vs. oracle), feed-health chip
(`fresh` / `stale 4m` / `no feed`).

Workspace, three panels:
1. **Policy** — the sliders and allowlist editor, preset switch (`calendar` vs `rolling`).
2. **Range** — declared cap / observed max loss / analytic bound as three numbers, verdict tag, loss
   timeline, the top counterexample with its steps and recommended fix, the report CID with copy, and the
   anchor state (anchored / not anchored / mismatched after tamper).
3. **Console** — "pay invoice", "split sweep", "prompt injection" buttons, each producing a real
   approve/block decision with the rule code, the audit CID, and the remaining budget.

Below: a per-chain live panel (guard config read from chain, recent audit entries, anchored reports with
explorer links) and a short "how the evidence works" section. No dashboards, no charts beyond the loss
timeline, no fake data anywhere — if a chain is unreachable, the panel says which call failed.

### 10. Vercel specifics

- App in one directory; `npm ci` from the lockfile; `npm run build` must pass; `npx tsc --noEmit` clean.
- API routes that read chains: `export const runtime = "nodejs"`, `export const dynamic = "force-dynamic"`,
  and a `maxDuration` that matches the real worst case (NEAR view calls + feed reads in parallel).
- Set every secret in Project → Environment Variables for Production and Preview; never in the repo, never
  in `NEXT_PUBLIC_*`. Verify with a request from the browser that no key appears in any response.
- Deploy with `vercel --prod` from the app directory (or Git integration). After deploy, verify on the live
  URL: `/`, each `/api/*` route with `curl -i`, connect + disconnect a wallet, and one approve/one block.
  A 200 on the HTML is not verification.
- Add `README.md` with: what is deployed where (addresses + explorer links), which chains are read-only and
  why, which Chainlink pieces are live vs. pending, the exact commands to reproduce a report CID, and a
  limitations section.

### 11. Order of work (stop and report after each step)

1. Policy types + `compilePolicy` + `analyticBound` + `runRange` + `buildReport` in TypeScript, with
   `fixtures/policy_vectors.json` and tests. No UI yet. **Checkpoint:** the calendar-window policy must
   report `under_bounded` with a `window_boundary_double_spend` counterexample, and the rolling-window
   policy with identical limits must report `bounded`.
2. Rust mirror of the same four functions + the vector test that asserts identical CIDs and numbers.
   **Checkpoint:** both implementations print the same report CID for the same fixture.
3. `GuardVault.sol` + tests (hardhat or foundry) + the NEAR contract reuse; deploy to Base Sepolia and NEAR
   testnet; record addresses.
4. `rpc.ts` + `chain adapter` + `/api/network` + `/api/health` through NodeReal; the page shows real block
   heights and guard state for each configured chain.
5. Wallets (EVM + NEAR), network switching, disconnect cleanup, read-only chains.
6. Chainlink: Data Feeds in the guard/UI, then CCIP evidence relay between Base Sepolia and BSC testnet,
   then (optional) Automation.
7. Range UI + tamper/anchor demo + console.
8. Deploy, verify live, write the README and the limitations.

### 12. Non-goals (do not build these)

Auth/accounts, a database, a job queue, an admin panel, email/push notifications, dark-mode toggle, i18n,
analytics, a token, a marketplace, or support for a chain that is not in §2. No mainnet writes.

### 13. Honest limitations to state in the README (adapt, do not delete)

- The bound is an analytic estimate under stated assumptions plus an empirical search, not a formal proof;
  "no counterexample found" means "not found within this budget".
- Onchain enforcement covers what the contract can see. A recipient can forward funds, and the chain cannot
  observe that — the largest residual risk.
- The proof requirement is currently a non-empty proof commitment unless a verifier is actually deployed;
  say which chain has a real verifier and which does not.
- NEAR is not a Chainlink-supported chain; cross-chain evidence on NEAR is a native anchor referenced by
  CID, not a CCIP lane.
- Rate limiting and slippage are enforced by the signer/engine, not by the vault, unless you implement them
  in the contract — state which is true per chain.
- CCIP lanes must be funded and configured; an unfunded lane is "pending", never "working".

Report progress at every checkpoint as: what is deployed (address + explorer link), what is stubbed, what
you could not verify, and the next step. If a spec item is impossible for a provider's real capabilities,
stop and say so instead of implementing something that looks like it works.

## /PROMPT

---

### Что проверить у агента после первого прогона

- Шаг 1 и 2 с чекпоинтом по CID: если агент не может показать одинаковый report CID в TS и Rust, дальше
  идти нет смысла — весь смысл проекта в воспроизводимости.
- Что ключ NodeReal не утекает в браузер: `curl` на `/api/*` и поиск по собранному JS на `NODEREAL_API_KEY`.
- Что происходит, когда нет `GUARD_VAULT_*`: цепочка должна быть read-only, а не «pay» с ошибкой.
- Что CCIP-путь не выдаётся за работающий, пока lane не профинансирован: смотри `/api/health`.
