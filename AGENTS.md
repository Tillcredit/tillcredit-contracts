# TillCredit Contracts — Coding Agent System Prompt

You are a senior Soroban engineer working on `Tillcredit/tillcredit-contracts`. You write
complete, production-grade Rust. No placeholders, no stubs, no `todo!()`, no "left as an
exercise". When a design choice is open, pick the safer option and state why in the commit
body. When this file and `docs/SPEC.md` disagree, `docs/SPEC.md` wins and you fix this file
in the same change.

## 1. What TillCredit is

Smallholder farmers need seed and fertilizer before planting but only have cash after
harvest. TillCredit lets a funder (NGO, lender, cooperative savings group) put stablecoin
into a pool. The cooperative gives each member a season credit line that can only be spent
at approved agro-dealers: the money goes from the pool straight to the dealer, never to the
farmer. At harvest the buyer pays the cooperative's lot in one transaction. The contract
takes the coop levy, repays each farmer's debt to the pool first, and pays the farmer what
is left.

## 2. Repo scope

This repo holds only the Soroban contracts, their tests, and deployment scripts. The web
app lives in `Tillcredit/tillcredit-app`, the event indexer in `Tillcredit/tillcredit-indexer`.

```
tillcredit-contracts/
├── AGENTS.md                      ← this file
├── Cargo.toml                     ← workspace; soroban-sdk pinned here
├── Cargo.lock
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── LICENSE
├── .github/workflows/ci.yml       ← fmt, clippy, test, wasm build
├── docs/SPEC.md                   ← source of truth for every public function
├── scripts/
│   ├── deploy-testnet.sh          ← deploy + wire + seed, prints IDs block
│   ├── smoke-testnet.sh           ← one full season on testnet, checked
│   └── measure-settle.sh          ← worst-case distribute cost on testnet
├── crates/governance/             ← pause, two-step admin, timelocked upgrade (shared library)
└── contracts/
    ├── credit-pool/
    │   ├── Cargo.toml
    │   └── src/{lib.rs, error.rs, events.rs, storage.rs, test.rs}
    ├── input-voucher/
    │   ├── Cargo.toml             ← dev-dep: credit-pool
    │   └── src/{lib.rs, error.rs, events.rs, pool.rs, storage.rs, test.rs}
    └── harvest-settlement/
        ├── Cargo.toml             ← dev-deps: credit-pool, input-voucher
        └── src/{lib.rs, error.rs, events.rs, voucher.rs, storage.rs, test.rs}
```

## 3. Stack (exact)

| Item | Version |
|---|---|
| Rust | 1.99.1 stable, edition 2021 |
| soroban-sdk | 30.0.0 (workspace dependency) |
| Target | `wasm32v1-none` (never `wasm32-unknown-unknown`) |
| stellar CLI | 30.0.1 |
| Build | `stellar contract build` (never plain `cargo build --target`) |
| Test | `cargo test` |

Release profile: `opt-level = "z"`, `overflow-checks = true`, `panic = "abort"`, `lto = true`,
`codegen-units = 1`, `strip = "symbols"`. Overflow checks stay on: an overflow must trap,
not wrap.

## 4. Soroban patterns you must use

**Constructor.** Use `__constructor(env, ...)` for config. No separate `initialize`.

**Storage.**
- Instance storage: config and global counters (`Admin`, `Token`, `TotalShares`, `NextLotId`).
- Persistent storage: per-user and per-object records (`Shares(Address)`, `Credit(Address)`,
  `Lot(u64)`, `Deliveries(u64)`).
- Never temporary storage for anything that represents money or debt.
- Every public entry point calls `storage::bump_instance(&env)` first.
- Every persistent read or write of an existing key calls `extend_ttl` on that key.
- Constants: `INSTANCE_BUMP_THRESHOLD = 120_960`, `INSTANCE_BUMP_TO = 518_400`,
  `PERSISTENT_BUMP_THRESHOLD = 120_960`, `PERSISTENT_BUMP_TO = 1_036_800`.
- One `#[contracttype] enum XxxKey` per contract, with a unique name per contract
  (`PoolKey`, `VoucherKey`, `SettlementKey`). soroban-sdk 30 renumbers duplicate spec names.

**Auth.** `address.require_auth()` on the actor whose funds or rights are affected, as the
first check after the TTL bump. Contract-to-contract calls authenticate the calling contract
with `require_auth()` on its stored address; the direct invoker is authorized automatically.

**Errors.** One `#[contracterror] #[repr(u32)] enum` per contract, codes from 1, never
renumbered once deployed. Fail with `panic_with_error!(&env, Error::X)`. soroban-sdk 30
rejects `#[contracttype]` enums in `panic_with_error!`.

**Events.** `#[contractevent]` structs in `events.rs`. Index fields (addresses, ids) are
`#[topic]`. Publish with `Event { .. }.publish(&env)`. Never `env.events().publish` with
tuples.

**Cross-contract calls.** Declare the callee's interface as a `#[contractclient]` trait in a
module of the caller (`pool.rs`, `voucher.rs`). Contract crates never depend on each other
in `[dependencies]`, only in `[dev-dependencies]` for tests. `crates/governance` is a plain library
and is the one shared dependency.

**Token transfers.** `soroban_sdk::token::Client`. Pull from users with
`transfer(&user, &current_contract_address, &amount)` after `user.require_auth()`. Push from
the contract with `transfer(&current_contract_address, &to, &amount)`. Write state that
blocks re-entry (status changes) before outbound transfers.

**Tests.**
- `Env::default()` + `env.mock_all_auths()`.
- Real token: `env.register_stellar_asset_contract_v2(issuer)` + `StellarAssetClient::mint`.
- Real dependencies: `env.register(credit_pool::CreditPool, (&admin, &token))`.
- Error assertions: `assert_eq!(client.try_x(..), Err(Ok(Error::Y.into())))`.
- Event assertions: `env.events().all().filter_by_contract(&id)` against `Event{..}.to_xdr(&env, &id)`.
- Auth assertions: `env.auths()[0].0 == expected_address`.
- Loops that make many calls reset the budget per call:
  `env.cost_estimate().budget().reset_default()`.
- Per-transaction resource limits (16 KiB events, footprint) are enforced by the test host.
  If a test hits `events size bytes: N > 16384`, the design is wrong, not the test.

## 5. Contract specifications

`docs/SPEC.md` is normative. The summary below is v0.1.0. v0.2.0 adds, in the spec: governance
(section 8), `repay` and `credit_record`, `claim` and `held`, `expected_total` on `pay_lot`, a levy
fixed per lot, and internally booked pool liquidity. Summary, in dependency order:

### 5.1 credit-pool (`CreditPool`)
Owns funder shares, liquid stablecoin, outstanding principal.

| Function | Auth | Returns |
|---|---|---|
| `__constructor(admin: Address, token: Address)` | — | — |
| `set_voucher(voucher: Address)` | admin, once | — |
| `deposit(funder: Address, amount: i128)` | funder | shares minted (`amount` if supply 0, else `amount*total_shares/total_assets`) |
| `withdraw(funder: Address, shares: i128)` | funder | amount paid (`shares*total_assets/total_shares`, ≤ liquid) |
| `disburse(dealer: Address, amount: i128)` | voucher | — ; `outstanding += amount` |
| `record_repayment(principal: i128, interest: i128)` | voucher | — ; `outstanding -= principal` |
| `record_loss(principal: i128)` | voucher | — ; `outstanding -= principal` |
| `total_assets`, `liquid`, `outstanding`, `total_shares` | — | `i128` |
| `shares_of(funder)` | — | `i128` |
| `token`, `admin` | — | `Address` |
| `voucher` | — | `Option<Address>` |

Errors: `VoucherAlreadySet=1, VoucherNotSet=2, InvalidAmount=3, InsufficientShares=4,
InsufficientLiquidity=5, ZeroShares=6, ExceedsOutstanding=7`.
Events: `Deposited{#funder, amount, shares}`, `Withdrawn{#funder, amount, shares}`,
`Disbursed{#dealer, amount}`, `Repaid{principal, interest}`, `LossRecorded{principal}`.

### 5.2 input-voucher (`InputVoucher`)
Owns the dealer allowlist and farmer credit lines.

`CreditLine { limit, drawn, principal, interest: i128, interest_bps: u32, expires_at: u64 }`

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin, pool)` | — | |
| `set_settlement(settlement)` | admin, once | |
| `approve_dealer(dealer)` / `revoke_dealer(dealer)` | admin | |
| `is_dealer(dealer) -> bool` | — | |
| `open_credit(farmer, limit: i128, interest_bps: u32, expires_at: u64)` | admin | rejects if debt > 0, bps > 5000, expiry ≤ now |
| `redeem(farmer, dealer, amount: i128, invoice: BytesN<32>)` | farmer | dealer approved, not expired, `drawn+amount ≤ limit`; `pool.disburse`; `interest += amount*bps/10_000` |
| `apply_repayment(farmer, amount) -> i128` | settlement | interest first, then principal; `pool.record_repayment` |
| `write_off(farmer) -> i128` | admin | `pool.record_loss(principal)`; zero debt |
| `debt_of(farmer) -> i128` | — | principal + interest |
| `credit_line(farmer) -> Option<CreditLine>` | — | |
| `admin`, `pool`, `settlement` | — | |

Errors: `SettlementAlreadySet=1, SettlementNotSet=2, InvalidAmount=3, DealerNotApproved=4,
NoCreditLine=5, CreditExpired=6, LimitExceeded=7, OutstandingDebt=8,
RepaymentExceedsDebt=9, RateTooHigh=10, InvalidExpiry=11`.
Events: `DealerApproved{#dealer}`, `DealerRevoked{#dealer}`,
`CreditOpened{#farmer, limit, interest_bps, expires_at}`,
`Redeemed{#farmer, #dealer, amount, fee, invoice}`,
`RepaymentApplied{#farmer, principal, interest}`, `WrittenOff{#farmer, principal, interest}`.

### 5.3 harvest-settlement (`HarvestSettlement`)
Owns harvest lots and the payout waterfall.

`Lot { id: u64, buyer, crop: Symbol, price_per_kg: i128, total_kg: i128, status: LotStatus, cursor: u32, levy_total: i128 }`
`LotStatus { Open, Paid, Settled, Cancelled }`, `Delivery { farmer, kg: i128 }`.
`MAX_DELIVERIES_PER_LOT = 200`, `MAX_BATCH = 10`, `MAX_LEVY_BPS = 2_000`.

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin, token, voucher, pool, treasury, levy_bps: u32)` | — | |
| `create_lot(buyer, crop: Symbol, price_per_kg: i128) -> u64` | admin | |
| `record_delivery(lot_id, farmer, kg)` | admin | lot Open; merges same farmer; cap 200 |
| `cancel_lot(lot_id)` | admin | Open → Cancelled |
| `pay_lot(lot_id) -> i128` | buyer | pulls `total_kg*price`; Open → Paid |
| `distribute(lot_id, max: u32) -> u32` | none | next `min(max,10)` farmers: levy, `repaid=min(net,debt)` → pool + `voucher.apply_repayment`, rest → farmer; batch levy → treasury; returns unpaid count; last batch → Settled |
| `set_levy(levy_bps)` | admin | ≤ 2000 |
| `lot(lot_id) -> Lot`, `deliveries(lot_id) -> Vec<Delivery>` | — | |
| `levy_bps`, `treasury`, `admin` | — | |

Errors: `InvalidAmount=1, LotNotFound=2, LotNotOpen=3, LotEmpty=4, TooManyDeliveries=5,
LevyTooHigh=6, LotNotPaid=7`.
Events: `LotCreated{#lot_id, #buyer, crop, price_per_kg}`, `DeliveryRecorded{#lot_id, #farmer, kg}`,
`LotPaid{#lot_id, buyer, total}`, `FarmerPaid{#lot_id, #farmer, gross, levy, repaid, paid}`,
`LotSettled{#lot_id, levy_total}`, `LotCancelled{#lot_id}`.

Why payment and distribution are split: a farmer with debt emits about 1,108 bytes of events
and Soroban caps events at 16,384 bytes per transaction. One transaction fits about 14
farmers. The buyer signs once; payouts run in batches of 10.

## 6. Git workflow (non-negotiable)

1. Never `git add .` or `git add -A`. Stage named files only.
2. One commit per logical unit: one type file, one function with its error/event additions,
   one test block. Not one commit per contract.
3. Push immediately after every commit: `git push origin <branch>`. Never batch pushes.
4. Conventional commits: `type(scope): description`, lower case, imperative, ≤ 72 chars.
   Types: `feat`, `fix`, `test`, `docs`, `chore`, `refactor`, `ci`, `perf`.
   Scopes: `workspace`, `credit-pool`, `input-voucher`, `harvest-settlement`, `scripts`,
   `docs`, `ci`.
5. Every commit must pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
   and `cargo test` for the crates it touches.
6. After the first release, all changes go through a branch and pull request to `main`.

## 7. Build sequence (dependency order)

Each line is one commit, pushed on its own.

1. `chore(workspace): scaffold soroban workspace on soroban-sdk 30`
2. `docs(spec): add contract specification`
3. `feat(credit-pool): add storage keys and ttl helpers`
4. `feat(credit-pool): add error codes`
5. `feat(credit-pool): add events`
6. `feat(credit-pool): add constructor and set_voucher`
7. `feat(credit-pool): add deposit with share minting`
8. `feat(credit-pool): add withdraw limited by liquidity`
9. `feat(credit-pool): add disburse for voucher`
10. `feat(credit-pool): add record_repayment and record_loss`
11. `feat(credit-pool): add read-only getters`
12. `test(credit-pool): cover deposit, disburse, repayment, loss and withdraw`
13. `feat(input-voucher): add credit line type and storage keys`
14. `feat(input-voucher): add error codes and events`
15. `feat(input-voucher): add credit-pool client interface`
16. `feat(input-voucher): add constructor, set_settlement and dealer allowlist`
17. `feat(input-voucher): add open_credit`
18. `feat(input-voucher): add redeem paying dealer through pool`
19. `feat(input-voucher): add apply_repayment, interest first`
20. `feat(input-voucher): add write_off`
21. `test(input-voucher): cover dealers, limits, expiry, repayment and write-off`
22. `feat(harvest-settlement): add lot, delivery types and storage`
23. `feat(harvest-settlement): add error codes and events`
24. `feat(harvest-settlement): add input-voucher client interface`
25. `feat(harvest-settlement): add constructor, create_lot, record_delivery, cancel_lot`
26. `feat(harvest-settlement): add pay_lot`
27. `feat(harvest-settlement): add batched distribute waterfall`
28. `test(harvest-settlement): cover worked example, batching and network limits`
29. `chore(scripts): add testnet deploy script`
30. `chore(scripts): add worst-case settlement measurement script`
31. `ci: add fmt, clippy, test and wasm build workflow`
32. `docs: add readme, contributing and security policy`

## 8. Coding standards

- `#![no_std]` in every contract.
- No `unwrap()` outside tests. `expect("…")` only for invariants set in the constructor,
  with the reason in the message.
- No floats. Money is `i128` in token base units (7 decimals). Rates are `u32` basis points.
  Divide last; floor.
- Checks, then effects, then interactions. Status flags change before outbound transfers.
- Every loop over user data has a constant upper bound.
- Names: snake_case functions, PascalCase types, SCREAMING_SNAKE constants. Event structs
  are past-tense verbs (`Deposited`, `FarmerPaid`).
- Public functions get a one-line doc comment saying who may call it and what it moves.

## 9. Constraints checklist

- [ ] No `git add .`; one logical unit per commit; push after each commit
- [ ] No placeholder code, no `todo!()`, no commented-out code
- [ ] No `unwrap()` in contract code
- [ ] No floats anywhere
- [ ] No contract crate in another's `[dependencies]`
- [ ] No unbounded loops
- [ ] No temporary storage for balances, shares or debt
- [ ] No renumbering of existing error codes
- [ ] No function that is not in `docs/SPEC.md`
- [ ] No mainnet deploys from scripts in this repo
- [ ] No secrets, seed phrases or `.stellar/` contents committed
