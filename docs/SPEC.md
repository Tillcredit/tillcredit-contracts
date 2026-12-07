# TillCredit Contract Specification

Version 0.1.0 · soroban-sdk 30.0.0 · target `wasm32v1-none`

This document is the source of truth for the three TillCredit contracts. Every public
function below maps to a step in the user flow. If a function is not listed here, it does
not exist.

## 1. User flow

| Step | Actor | Contract call |
|---|---|---|
| 1 | Funder (NGO, lender, coop savings group) adds USDC to the pool | `credit_pool.deposit` |
| 2 | Coop operator approves an agro-dealer | `input_voucher.approve_dealer` |
| 3 | Coop operator opens a season credit line for a farmer | `input_voucher.open_credit` |
| 4 | Farmer buys seed or fertilizer at an approved dealer | `input_voucher.redeem` → `credit_pool.disburse` |
| 5 | Coop operator opens a harvest lot with a buyer at an agreed price | `harvest_settlement.create_lot` |
| 6 | Coop operator records each farmer's delivered weight | `harvest_settlement.record_delivery` |
| 7 | Buyer pays the lot once | `harvest_settlement.pay_lot` |
| 7b | Anyone pays out farmers, 10 per call | `harvest_settlement.distribute` → `input_voucher.apply_repayment` → `credit_pool.record_repayment` |
| 8 | Funder takes money out with earned interest | `credit_pool.withdraw` |
| 9 | Coop operator writes off a defaulted line after the season | `input_voucher.write_off` → `credit_pool.record_loss` |

## 2. Contracts and responsibilities

| Contract | Owns | Holds funds? |
|---|---|---|
| `credit-pool` | Funder shares, liquid USDC, outstanding principal | Yes |
| `input-voucher` | Dealer allowlist, farmer credit lines, farmer debt | No |
| `harvest-settlement` | Harvest lots, deliveries, the repayment waterfall | Between `pay_lot` and the last `distribute` call |

## 3. Dependency graph and deploy order

```
harvest-settlement ──calls──▶ input-voucher ──calls──▶ credit-pool ──calls──▶ USDC (SAC)
        │                                                                        ▲
        └──────────────────────────── transfers ─────────────────────────────────┘
```

Deploy and wire in this order:

1. `credit-pool` (constructor: admin, token)
2. `input-voucher` (constructor: admin, pool)
3. `harvest-settlement` (constructor: admin, token, voucher, pool, treasury, levy_bps)
4. `credit_pool.set_voucher(voucher)`
5. `input_voucher.set_settlement(settlement)`

Cross-contract calls use `#[contractclient]` traits declared in the calling crate, so no
contract crate depends on another at build time. Tests register the real contracts through
dev-dependencies.

## 4. Shared conventions

- Amounts are `i128` in the token's smallest unit (USDC has 7 decimals on Stellar: 1 USDC = 10_000_000).
- Rates are basis points as `u32` (100 bps = 1%). No floats anywhere.
- Weights are whole kilograms as `i128`.
- Rounding: always floor. Floors favor the pool on shares and favor the farmer on levy.
- Instance storage: config. Persistent storage: per-user records. Every call extends the
  instance TTL; every persistent read or write extends that key's TTL.
  - `INSTANCE_BUMP_THRESHOLD = 120_960` ledgers (~7 days), `INSTANCE_BUMP_TO = 518_400` (~30 days)
  - `PERSISTENT_BUMP_THRESHOLD = 120_960`, `PERSISTENT_BUMP_TO = 1_036_800` (~60 days)

## 5. `credit-pool`

### Storage

```rust
enum PoolKey { Admin, Token, Voucher, TotalShares, Outstanding, Shares(Address) }
```

`Admin`, `Token`, `Voucher`, `TotalShares`, `Outstanding` live in instance storage.
`Shares(Address)` lives in persistent storage.

### Errors (`PoolError`)

| Code | Name | When |
|---|---|---|
| 1 | `VoucherAlreadySet` | `set_voucher` called twice |
| 2 | `VoucherNotSet` | a voucher-only function runs before wiring |
| 3 | `InvalidAmount` | amount or shares ≤ 0 |
| 4 | `InsufficientShares` | withdraw more shares than owned |
| 5 | `InsufficientLiquidity` | not enough liquid USDC for a withdraw or disburse |
| 6 | `ZeroShares` | a deposit would mint 0 shares |
| 7 | `ExceedsOutstanding` | repayment or loss principal > outstanding |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin: Address, token: Address)` | — | stores config, zero shares/outstanding |
| `set_voucher(voucher: Address)` | admin | one-time wiring |
| `deposit(funder: Address, amount: i128) -> i128` | funder | moves USDC in, mints shares: `amount` if supply is 0, else `amount * total_shares / total_assets` |
| `withdraw(funder: Address, shares: i128) -> i128` | funder | burns shares, pays `shares * total_assets / total_shares`, limited by liquid USDC |
| `disburse(dealer: Address, amount: i128)` | voucher contract | pays dealer from liquid USDC, `outstanding += amount` |
| `record_repayment(principal: i128, interest: i128)` | voucher contract | `outstanding -= principal`. Tokens already arrived from settlement |
| `record_loss(principal: i128)` | voucher contract | `outstanding -= principal`. Share price falls |
| `total_assets() -> i128` | — | `liquid + outstanding` |
| `liquid() -> i128` | — | token balance of the pool |
| `outstanding() -> i128` | — | principal currently lent |
| `total_shares() -> i128` | — | |
| `shares_of(funder: Address) -> i128` | — | |
| `token() -> Address`, `admin() -> Address`, `voucher() -> Option<Address>` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `Deposited` | `funder` | `amount`, `shares` |
| `Withdrawn` | `funder` | `amount`, `shares` |
| `Disbursed` | `dealer` | `amount` |
| `Repaid` | — | `principal`, `interest` |
| `LossRecorded` | — | `principal` |

## 6. `input-voucher`

### Storage

```rust
struct CreditLine {
    limit: i128,          // max cumulative redeemable this season
    drawn: i128,          // cumulative redeemed this season
    principal: i128,      // unpaid principal
    interest: i128,       // unpaid interest
    interest_bps: u32,    // flat fee charged on each redemption
    expires_at: u64,      // unix seconds; redeem blocked after this
}
enum VoucherKey { Admin, Pool, Settlement, Dealer(Address), Credit(Address) }
```

`Admin`, `Pool`, `Settlement` in instance storage. `Dealer`, `Credit` in persistent storage.

### Errors (`VoucherError`)

| Code | Name | When |
|---|---|---|
| 1 | `SettlementAlreadySet` | |
| 2 | `SettlementNotSet` | `apply_repayment` before wiring |
| 3 | `InvalidAmount` | amount ≤ 0, or limit ≤ 0 |
| 4 | `DealerNotApproved` | redeem at a dealer not on the list |
| 5 | `NoCreditLine` | farmer has no line |
| 6 | `CreditExpired` | redeem after `expires_at` |
| 7 | `LimitExceeded` | `drawn + amount > limit` |
| 8 | `OutstandingDebt` | open a new line while debt > 0 |
| 9 | `RepaymentExceedsDebt` | |
| 10 | `RateTooHigh` | `interest_bps > 5_000` |
| 11 | `InvalidExpiry` | `expires_at` not in the future |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin: Address, pool: Address)` | — | |
| `set_settlement(settlement: Address)` | admin | one-time wiring |
| `approve_dealer(dealer: Address)` | admin | add to allowlist |
| `revoke_dealer(dealer: Address)` | admin | remove from allowlist |
| `is_dealer(dealer: Address) -> bool` | — | |
| `open_credit(farmer: Address, limit: i128, interest_bps: u32, expires_at: u64)` | admin | new season line, fails if farmer still owes |
| `redeem(farmer: Address, dealer: Address, amount: i128, invoice: BytesN<32>)` | farmer | checks dealer, expiry, limit; `pool.disburse(dealer, amount)`; `principal += amount`, `interest += amount * bps / 10_000`, `drawn += amount` |
| `apply_repayment(farmer: Address, amount: i128) -> i128` | settlement contract | pays interest first, then principal; calls `pool.record_repayment`; returns `amount` |
| `write_off(farmer: Address) -> i128` | admin | calls `pool.record_loss(principal)`, zeroes the debt, returns principal written off |
| `debt_of(farmer: Address) -> i128` | — | `principal + interest`, 0 if no line |
| `credit_line(farmer: Address) -> Option<CreditLine>` | — | |
| `admin() -> Address`, `pool() -> Address`, `settlement() -> Option<Address>` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `DealerApproved` | `dealer` | — |
| `DealerRevoked` | `dealer` | — |
| `CreditOpened` | `farmer` | `limit`, `interest_bps`, `expires_at` |
| `Redeemed` | `farmer`, `dealer` | `amount`, `fee`, `invoice` |
| `RepaymentApplied` | `farmer` | `principal`, `interest` |
| `WrittenOff` | `farmer` | `principal`, `interest` |

## 7. `harvest-settlement`

### Storage

```rust
enum LotStatus { Open, Paid, Settled, Cancelled }
struct Lot { id: u64, buyer: Address, crop: Symbol, price_per_kg: i128, total_kg: i128,
            status: LotStatus, cursor: u32, levy_total: i128 }
struct Delivery { farmer: Address, kg: i128 }
enum SettlementKey { Admin, Token, Voucher, Pool, Treasury, LevyBps, NextLotId, Lot(u64), Deliveries(u64) }
```

- `MAX_DELIVERIES_PER_LOT = 200` bounds the deliveries entry (about 60 bytes per farmer).
- `MAX_BATCH = 10` farmers per `distribute` call. Measured: a farmer with debt emits about
  1,108 bytes of events (two transfers, `RepaymentApplied`, `Repaid`, `FarmerPaid`). Soroban
  caps contract events at 16,384 bytes per transaction, so one transaction holds at most 14.
  This is why payment and distribution are separate steps: the buyer signs once, and the
  payout runs in as many batches as needed.

Lot lifecycle: `Open` → (`pay_lot`) → `Paid` → (`distribute` until cursor = deliveries) → `Settled`.
`Open` → (`cancel_lot`) → `Cancelled`.

### Errors (`SettlementError`)

| Code | Name |
|---|---|
| 1 | `InvalidAmount` |
| 2 | `LotNotFound` |
| 3 | `LotNotOpen` |
| 4 | `LotEmpty` |
| 5 | `TooManyDeliveries` |
| 6 | `LevyTooHigh` (`> 2_000` bps) |
| 7 | `LotNotPaid` |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin, token, voucher, pool, treasury: Address, levy_bps: u32)` | — | |
| `create_lot(buyer: Address, crop: Symbol, price_per_kg: i128) -> u64` | admin | new `Open` lot |
| `record_delivery(lot_id: u64, farmer: Address, kg: i128)` | admin | adds kg, merges same farmer |
| `cancel_lot(lot_id: u64)` | admin | `Open` → `Cancelled` |
| `pay_lot(lot_id: u64) -> i128` | buyer | pulls `total_kg * price_per_kg` from the buyer into the contract, `Open` → `Paid`, returns the amount |
| `distribute(lot_id: u64, max: u32) -> u32` | none (permissionless) | pays the next `min(max, 10)` deliveries: `gross = kg * price`, `levy = gross * levy_bps / 10_000`, `repaid = min(net, debt)` sent to pool then `voucher.apply_repayment`, remainder to farmer, batch levy to treasury. Returns farmers still unpaid. Last batch sets `Settled` |
| `set_levy(levy_bps: u32)` | admin | |
| `lot(lot_id: u64) -> Lot` | — | |
| `deliveries(lot_id: u64) -> Vec<Delivery>` | — | |
| `levy_bps() -> u32`, `treasury() -> Address`, `admin() -> Address` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `LotCreated` | `lot_id`, `buyer` | `crop`, `price_per_kg` |
| `DeliveryRecorded` | `lot_id`, `farmer` | `kg` |
| `FarmerPaid` | `lot_id`, `farmer` | `gross`, `levy`, `repaid`, `paid` |
| `LotPaid` | `lot_id` | `buyer`, `total` |
| `LotSettled` | `lot_id` | `levy_total` |
| `LotCancelled` | `lot_id` | — |

## 8. Worked example

Pool holds 10,000 USDC from one funder (10,000 shares). A farmer gets a 300 USDC line at
800 bps (8%). They redeem 250 USDC of fertilizer → debt = 250 + 20 = 270 USDC.
At harvest they deliver 900 kg of maize to a lot priced at 0.45 USDC/kg. Coop levy is 200 bps.

- gross = 900 × 0.45 = 405.00 USDC
- levy = 405 × 2% = 8.10 USDC → coop treasury
- net = 396.90 USDC
- repaid = min(396.90, 270) = 270 USDC → pool (20 interest, 250 principal)
- paid to farmer = 126.90 USDC

Pool total assets go from 10,000 to 10,020 USDC. Each share is now worth 1.002 USDC.

## 9. Trust assumptions (stated, not hidden)

- The coop operator (admin) records delivered weight. A dishonest operator can misreport kg.
  The contract makes every record public and attributable. It does not verify scales.
- The coop operator chooses dealers. A dealer colluding with a farmer could hand over cash
  instead of goods. The invoice hash on every redemption makes this auditable after the fact.
- The pool trusts the voucher contract's repayment numbers because only the settlement
  contract can call `apply_repayment`, and it transfers tokens before calling it.
- `distribute` is permissionless. That is safe because every destination (recorded farmer,
  pool, treasury) is fixed before `pay_lot`, and the cursor only moves forward.
- First-depositor share inflation: a first funder could donate tokens directly to the pool
  to skew share price for the second funder. The coop admin makes the first deposit at
  deployment to close this gap; see SECURITY.md.
