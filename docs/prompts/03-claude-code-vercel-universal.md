# Prompt 3 — Claude Code: переделка GAINZ в универсальный Vercel-проект

**Как пользоваться.** Открой Claude Code в корне репозитория `GAINZ` (ветка с кодом). Вставь весь блок
`PROMPT` целиком как первое сообщение. Claude Code должен сам прочитать код, выполнить шаги, запустить
проверки и задеплоить на Vercel. Ключи (NodeReal API key, Vercel token, RPC overrides) передавай только
через Environment Variables проекта на Vercel — **не вставляй их в чат и не коммить в репозиторий**.

Полная спецификация мультичейн-версии лежит в `docs/prompts/02-multichain-vercel-prompt.md` — этот промпт
ссылается на неё как на источник истины по архитектуре, контрактам, Chainlink и UI. Если между ними
расхождение — приоритет у промпта 2.

---

## PROMPT

You are Claude Code operating on the existing **GAINZ** repository (NEAR agent-guard). Your task is to
**evolve this project into a universal, multi-chain Vercel deployment** that keeps the NEAR guard and adds
EVM chains (Base Sepolia, BSC testnet, Ethereum Sepolia, Polygon Amoy/mainnet-read, Arbitrum mainnet-read)
and optionally Solana devnet, wired through **NodeReal RPC** and **Chainlink** (Data Feeds, CCIP evidence
relay, optional Automation). You are not starting from scratch: read the existing code first and extend it.

### 0. Ground rules (do not violate)

- **Read before writing.** Start by reading `README.md`, `docs/SECURITY_MODEL.md`, `web/package.json`,
  `web/next.config.ts`, `web/src/lib/*`, `web/src/app/page.tsx`, `web/src/components/*`,
  `contracts/guard_vault/src/*`, `crates/near_guard_core/src/*`. Summarise what exists before editing.
- **Do not break what works.** Existing tests (`cargo test`, `vitest run`, `tsc --noEmit`, `next build`)
  must still pass after every step. If a change breaks them, fix the change, not the test.
- **Extend, do not replace.** NEAR enforcement stays native (Rust `near-sdk` contract + NodeReal RPC).
  Chains become data via a `ChainAdapter`, not `if/else` branches scattered through the UI.
- **Secrets stay server-side.** `NODEREAL_API_KEY` and any RPC key live only in Vercel Environment
  Variables (Production + Preview) and are read in server code. Never `NEXT_PUBLIC_*`, never logged,
  never returned from an API route. Verify with `curl` on a deployed URL.
- **No mainnet writes.** Testnets only for enforcement; mainnet chains are read-only (`guard: null`).
- **Honest about Chainlink.** Chainlink does not support NEAR (no CCIP lane, no Data Feed, no Functions).
  NEAR uses a native anchor referenced by CID. State this in code comments and the README. An unfunded CCIP
  lane is "pending", never "working".
- **Stop and report** at each checkpoint in §11 of `docs/prompts/02-multichain-vercel-prompt.md`. Report:
  what is deployed (address + explorer link), what is stubbed, what you could not verify, next step.

### 1. Deliverables (files you will create or change)

1. `web/src/lib/chains.ts` — `ChainAdapter` interface + per-chain config (id, family, label, guard, explorer,
   unit). A chain with `guard: null` renders read-only and has no "pay" button.
2. `web/src/lib/rpc.ts` — endpoint resolution for NodeReal, JSON-RPC POST helper, 8–9s timeout via
   `AbortSignal.timeout`, one retry on network error, structured error type distinguishing "chain answered
   with an error" vs "we could not reach the chain". NEAR sends one request object per call (no JSON
   arrays); EVM may batch.
3. `web/src/lib/oracle.ts` — extend to per-chain price source: Chainlink `AggregatorV3Interface` on EVM,
   server-side oracle on NEAR, labelled in the UI.
4. `contracts/GuardVault.sol` — Solidity guard with the same surface as the NEAR contract, deployed per
   EVM chain. Tests with foundry or hardhat.
5. `web/src/app/api/*` — add `/api/network?chain=`, `/api/evidence?chain=&cid=`, `/api/health`,
   `/api/ccip/relay` (owner-only); keep existing `/api/range`, `/api/transfer`, `/api/ipfs-status`,
   `/api/near-price`. All chain reads: `runtime = "nodejs"`, `dynamic = "force-dynamic"`.
6. `web/src/components/*` — chain selector with read-only marker, wallet (EVM injected + WalletConnect,
   NEAR Wallet Selector), feed-health chip (`fresh` / `stale 4m` / `no feed`), price chip with source.
7. `docs/addresses.md` (or README section) — deployed addresses, explorer links, read-only chains, Chainlink
   status (live vs pending), reproduction commands, limitations.

### 2. Work order (stop and report after each)

Follow §11 of `docs/prompts/02-multichain-vercel-prompt.md` exactly:

1. Policy types + `compilePolicy` + `analyticBound` + `runRange` + `buildReport` in TS with
   `fixtures/policy_vectors.json` and tests. **Checkpoint:** calendar-window policy reports
   `under_bounded` with `window_boundary_double_spend`; rolling-window identical policy reports `bounded`.
2. Rust mirror + vector test asserting identical CIDs/numbers. **Checkpoint:** both print the same
   report CID for the same fixture.
3. `GuardVault.sol` + tests + deploy to Base Sepolia and NEAR testnet; record addresses.
4. `rpc.ts` + chain adapter + `/api/network` + `/api/health` through NodeReal; page shows real block
   heights and guard state per chain.
5. Wallets (EVM + NEAR), network switching, disconnect cleanup, read-only chains.
6. Chainlink: Data Feeds in guard/UI, then CCIP evidence relay Base Sepolia ↔ BSC testnet, then optional
   Automation.
7. Range UI + tamper/anchor demo + console.
8. Deploy, verify live, write README + limitations.

If the agent starts with UI, that is an error — return to step 1.

### 3. Verification commands (run after each step)

```bash
cargo test -p near_guard_core -p near_guard_mcp
cargo test -p near_guard_core --test vectors
cargo test -p guard_vault --lib
cd web && npm ci && npx vitest run && npx tsc --noEmit && npx next build
```

Plus, after deploy:

```bash
curl -i https://<your-deployment>/api/health
curl -i https://<your-deployment>/api/network?chain=base-sepolia
# search the built JS for the NodeReal key:
grep -R "NODEREAL_API_KEY" .next/ || echo "key not leaked"
```

### 4. Acceptance criteria (the whole build fails without these)

1. Enforcement is onchain and per-chain; agent holds a scoped key, never an admin key.
2. The bound is computed, not claimed: closed-form worst case + deterministic adversarial search; report
   says `bounded` / `under_bounded` / `bound_violation`.
3. Report is content-addressed: same policy + same seed ⇒ same CID; hash anchorable onchain; different
   policy ⇒ different hash.
4. `bound_violation` is zero across the fixture suite.
5. Chainlink addresses come from `deployment/*.json` per chain + a validation script that asserts code exists
   at each address before boot. Nothing about Chainlink is mocked in the deployed build.
6. A chain with `guard: null` renders read-only with no "pay" button.
7. Disconnect actually clears session state (verify by reload).
8. No key appears in any browser response or built JS.

### 5. Non-goals (do not build)

Auth/accounts, database, job queue, admin panel, email/push, dark-mode toggle, i18n, analytics, token,
marketplace, or support for a chain not in §2 of the multichain spec. No mainnet writes.

### 6. Honest limitations to state in the README (adapt, do not delete)

- The bound is an analytic estimate under stated assumptions plus an empirical search, not a formal proof.
- Onchain enforcement covers what the contract can see; a recipient can forward funds.
- Proof requirement is a non-empty proof commitment unless a real verifier is deployed — state per chain.
- NEAR is not Chainlink-supported; cross-chain evidence on NEAR is a native anchor by CID.
- Rate limiting and slippage enforced by signer/engine, not vault, unless implemented in contract.
- CCIP lanes must be funded and configured; unfunded = "pending".

### 7. How to report

After each checkpoint output: deployed addresses + explorer links, stubbed items, unverified items, next
step. If a spec item is impossible for a provider's real capabilities, stop and say so instead of
implementing something that looks like it works.

## /PROMPT

---

### Что проверить после первого прогона

- Шаг 1 и 2 с чекпоинтом по CID: если Claude Code не может показать одинаковый report CID в TS и Rust,
  дальше идти нет смысла.
- Что ключ NodeReal не утекает: `curl` на `/api/*` и поиск по собранному JS.
- Что происходит без `GUARD_VAULT_*`: цепочка read-only, а не «pay» с ошибкой.
- Что CCIP-путь не выдаётся за работающий, пока lane не профинансирован: смотри `/api/health`.
- Что существующие тесты GAINZ не сломаны: `cargo test`, `vitest run`, `tsc --noEmit`, `next build`.
