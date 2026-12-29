# TillCredit Contract Specification

Version 0.3.0 · soroban-sdk 30.0.0 · target `wasm32v1-none`

This document is the source of truth for the three TillCredit contracts. Every public
function below maps to a step in the user flow. If a function is not listed here, it does
not exist.

## 1. User flow

| Step | Actor | Contract call |
|---|---|---|
| 1 | Funder (NGO, lender, coop savings group) adds USDC to the pool | `credit_pool.deposit` |
| 2 | Admin approves an agro-dealer | `input_voucher.approve_dealer` |
| 2b | Guardian confirms the dealer, if a guardian is set | `input_voucher.confirm_dealer` |
| 3 | Coop operator opens a season credit line for a farmer | `input_voucher.open_credit` |
| 4 | Farmer buys seed or fertilizer at an approved dealer | `input_voucher.redeem` → `credit_pool.disburse` |
| 5 | Coop operator opens a harvest lot with a buyer at an agreed price | `harvest_settlement.create_lot` |
| 6 | Coop operator records each farmer's delivered weight | `harvest_settlement.record_delivery` |
| 6b | Farmer signs for their weight, or disputes it | `harvest_settlement.sign_delivery` |
| 7 | Buyer pays the lot once | `harvest_settlement.pay_lot` |
| 7b | Anyone pays out farmers, 10 per call | `harvest_settlement.distribute` → `input_voucher.apply_repayment` → `credit_pool.record_repayment` |
| 8 | Funder takes money out with earned interest | `credit_pool.withdraw` |
| 7c | Anyone delivers a payout that was held because the transfer failed | `harvest_settlement.claim` |
| 8b | Farmer, or someone helping them, repays before harvest | `input_voucher.repay` → `credit_pool.record_repayment` |
| 8c | Funder waits in line for money that is lent out | `credit_pool.request_withdrawal`, then anyone calls `credit_pool.process_withdrawals` |
| 9 | Admin writes off a defaulted line after its due date. The co-op's reserve pays first | `input_voucher.write_off` → `credit_pool.record_loss` |

### A farmer buys inputs

```mermaid
sequenceDiagram
    actor F as Farmer
    participant V as input-voucher
    participant P as credit-pool
    participant T as USDC token
    actor D as Dealer
    F->>V: redeem(farmer, dealer, amount, invoice)
    Note over V: farmer signed, dealer approved,<br/>line open and within limit
    V->>P: disburse(dealer, amount)
    Note over P: caller must be the voucher,<br/>amount within available()
    P->>T: transfer(pool, dealer, amount)
    T-->>D: USDC
    Note over V: debt grows by amount + fee
```

### A harvest is sold and settled

```mermaid
sequenceDiagram
    actor B as Buyer
    actor A as Anyone
    participant S as harvest-settlement
    participant V as input-voucher
    participant P as credit-pool
    participant T as USDC token
    B->>S: pay_lot(lot_id, expected_total)
    Note over S: buyer signed, total unchanged
    S->>T: transfer(buyer, settlement, total)
    loop until every farmer is paid, 10 per call
        A->>S: distribute(lot_id, max)
        loop each farmer in the batch
            S->>V: debt_of(farmer)
            opt farmer has debt
                S->>T: transfer(settlement, pool, repaid)
                S->>V: apply_repayment(farmer, repaid)
                Note over V: caller must be the settlement
                V->>P: record_repayment(principal, interest)
                Note over P: caller must be the voucher,<br/>tokens must have arrived
            end
            S->>T: transfer(settlement, farmer, rest)
            Note over S: if this fails, the money is held<br/>until claim(farmer)
        end
        S->>T: transfer(settlement, treasury, levy)
    end
```

## 2. Contracts and responsibilities

| Contract | Owns | Holds funds? |
|---|---|---|
| `credit-pool` | Funder shares, liquid USDC, outstanding principal, the co-op's reserve | Yes |
| `input-voucher` | Dealer allowlist, guardian, lending caps, farmer credit lines, debt and due dates | No |
| `harvest-settlement` | Harvest lots, deliveries, the repayment waterfall | Between `pay_lot` and the last `distribute` call, plus held payouts until claimed |

All three also export the shared admin controls in [section 8](#8-governance-all-contracts), from
`crates/governance`.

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
enum PoolKey { Token, Voucher, TotalShares, Outstanding, Liquid, Shares(Address),
               QueueHead, QueueTail, QueuedShares, Ticket(u64),   // queue keys: since v0.3.0
               Reserve, MinReserveBps }                             // since v0.4.0
struct Ticket { funder: Address, shares: i128 }
struct Queue { head: u64, tail: u64, shares: i128 }
```

`Token`, `Voucher`, `TotalShares`, `Outstanding`, `Liquid` live in instance storage.
`Liquid` is the pool's own count of its tokens. Tokens sent straight to the contract are not
added to it, so a donation cannot move the share price.
`Shares(Address)` and `Ticket(u64)` live in persistent storage; the queue totals in instance
storage. Missing queue keys read as an empty queue, so a v0.2.0 pool upgrades without a migration.
`Reserve` is held by the contract but is not part of `Liquid`, so it never belongs to funders' shares.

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
| 8 | `RepaymentNotReceived` | a repayment is reported but the tokens are not in the pool |
| 9 | `PoolDepleted` | deposit while shares exist but every asset was written off |
| 10 | `NothingToWithdraw` | queueing shares that are worth 0 |
| 11 | `TicketNotFound` | cancelling a withdrawal that was paid, cancelled or never existed |
| 12 | `ReserveTooSmall` | lending would exceed what the reserve covers |
| 13 | `MoneyIsLentOut` | lowering the reserve or its minimum while principal is outstanding |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin: Address, token: Address)` | — | stores config, zero shares/outstanding |
| `set_voucher(voucher: Address)` | admin | one-time wiring |
| `deposit(funder: Address, amount: i128) -> i128` | funder | moves USDC in, mints shares: `amount` if supply is 0, else `amount * total_shares / total_assets`. Blocked while paused |
| `withdraw(funder: Address, shares: i128) -> i128` | funder | burns shares, pays `shares * total_assets / total_shares`, limited by `available`. Never paused |
| `request_withdrawal(funder: Address, shares: i128) -> u64` | funder | locks shares at the end of the queue, returns a ticket id. Never paused |
| `cancel_withdrawal(id: u64) -> i128` | funder on the ticket | returns the unpaid shares. Never paused |
| `process_withdrawals(max: u32) -> i128` | none (permissionless) | pays up to `min(max, 10)` tickets, oldest first, from liquid funds. See below. Returns shares still waiting. Never paused |
| `disburse(dealer: Address, amount: i128)` | voucher contract | pays dealer, limited by `available`, `outstanding += amount`. Blocked while paused |
| `record_repayment(principal: i128, interest: i128)` | voucher contract | checks the tokens arrived, then `liquid += principal + interest`, `outstanding -= principal` |
| `record_loss(principal: i128)` | voucher contract | `outstanding -= principal`. The reserve moves up to `principal` into `liquid`; the share price falls only for the rest |
| `add_reserve(amount: i128) -> i128` | admin | moves the co-op's own tokens into the reserve |
| `remove_reserve(amount: i128) -> i128` | admin | back to the admin, only while `outstanding` is 0 |
| `set_min_reserve(bps: u32)` | admin | `disburse` needs `reserve >= bps` of everything lent. Raised at any time, lowered only while `outstanding` is 0 |
| `reserve() -> i128`, `min_reserve_bps() -> u32` | — | |
| `total_assets() -> i128` | — | `liquid + outstanding` |
| `liquid() -> i128` | — | booked tokens in the pool, including any owed to the queue |
| `available() -> i128` | — | `max(0, liquid - value of queued shares)`: what can be lent or withdrawn now |
| `withdrawal_queue() -> Queue`, `withdrawal_ticket(id: u64) -> Option<Ticket>` | — | |
| `outstanding() -> i128` | — | principal currently lent |
| `total_shares() -> i128` | — | |
| `shares_of(funder: Address) -> i128` | — | shares the funder can use, without queued ones |
| `token() -> Address`, `voucher() -> Option<Address>` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `Deposited` | `funder` | `amount`, `shares` |
| `Withdrawn` | `funder` | `amount`, `shares` |
| `Disbursed` | `dealer` | `amount` |
| `Repaid` | — | `principal`, `interest` |
| `LossRecorded` | — | `principal` |
| `WithdrawalQueued` | `id`, `funder` | `shares` |
| `WithdrawalFilled` | `id`, `funder` | `amount`, `shares`, `shares_left` |
| `WithdrawalReturned` | `id`, `funder` | `shares` |
| `ReserveAdded` | `from` | `amount` |
| `ReserveRemoved` | `to` | `amount` |
| `ReserveUsed` | — | `amount`. Follows `LossRecorded` |
| `MinReserveChanged` | — | `bps` |

### Withdrawal queue rules

- **First in, first out.** The oldest ticket is paid in part when there is not enough for all of it.
- **Waiting funders come first.** Their value is held back from new loans and from ordinary withdrawals.
- **Priced when paid.** Queued shares keep earning interest and keep taking losses. Leaving the queue
  early or late gives no advantage over the funders who stay.
- **One bad account cannot block it.** If the token refuses to pay a funder, their shares are returned
  and the queue moves on.
- **Not filled inside `record_repayment`.** That call runs up to 10 times in one `distribute`, which
  is already close to the 16 KB event limit. Filling is a separate call that anyone can make.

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
struct CreditRecord {     // lifetime history, survives new seasons
    lines_opened: u32,
    debts_cleared: u32,   // times debt was brought back to zero by repayment
    defaults: u32,        // lines written off
    borrowed: i128,
    repaid: i128,         // principal + interest
    written_off: i128,
}
struct Limits { max_line: i128, max_dealer_window: i128 }   // zero means no cap
struct DealerWindow { start: u64, spent: i128 }
enum VoucherKey { Pool, Settlement, Dealer(Address), Credit(Address), Record(Address),
                  // since v0.4.0
                  Guardian, PendingGuardian, Limits, PendingLimits, PendingDealer(Address),
                  DealerWindow(Address), Due(Address), Late(Address) }
```

`Pool`, `Settlement`, the guardian and the caps are in instance storage. Everything keyed by an address is
in persistent storage. Missing v0.4.0 keys read as no guardian, no caps and the default due date.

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
| 12 | `LineTooLarge` | `limit > max_line` |
| 13 | `DealerCapReached` | the dealer would pass `max_dealer_window` |
| 14 | `NothingToConfirm` | no matching proposal, or no guardian |
| 15 | `NotDueYet` | writing off before the due date |
| 16 | `InvalidDueDate` | the new due date is not later |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin: Address, pool: Address)` | — | |
| `set_settlement(settlement: Address)` | admin | one-time wiring |
| `approve_dealer(dealer: Address)` | admin | add to allowlist. With a guardian, only proposes it |
| `confirm_dealer(dealer: Address)` | guardian | allows a proposed dealer |
| `is_pending_dealer(dealer: Address) -> bool` | — | |
| `propose_guardian(guardian: Address)` | admin | names a guardian |
| `confirm_guardian(guardian: Address)` | current guardian, or the new one if there is none | `guardian` must be the proposed address |
| `guardian() -> Option<Address>` | — | |
| `set_limits(limits: Limits)` | admin | tighter caps apply at once. With a guardian, looser ones are only proposed |
| `confirm_limits(expected: Limits)` | guardian | `expected` must be the proposed caps |
| `limits() -> Limits`, `pending_limits() -> Option<Limits>` | — | |
| `dealer_window(dealer: Address) -> DealerWindow` | — | received in the current 30 days |
| `extend_due(farmer: Address, due_at: u64)` | operator | moves the due date later, never earlier |
| `due_at(farmer: Address) -> Option<u64>` | — | `expires_at` + 90 days, unless extended |
| `late_repayments(farmer: Address) -> u32` | — | debts cleared after their due date |
| `revoke_dealer(dealer: Address)` | admin | remove from allowlist |
| `is_dealer(dealer: Address) -> bool` | — | |
| `open_credit(farmer: Address, limit: i128, interest_bps: u32, expires_at: u64)` | operator | new season line, fails if farmer still owes. Blocked while paused |
| `redeem(farmer: Address, dealer: Address, amount: i128, invoice: BytesN<32>)` | farmer | checks dealer, expiry, limit; `pool.disburse(dealer, amount)`; `principal += amount`, `interest += amount * bps / 10_000`, `drawn += amount`. Blocked while paused |
| `apply_repayment(farmer: Address, amount: i128) -> i128` | settlement contract | pays interest first, then principal; calls `pool.record_repayment`; returns `amount` |
| `repay(payer: Address, farmer: Address, amount: i128) -> i128` | payer | moves tokens from `payer` to the pool, then books them like `apply_repayment`. Returns the debt left. Never paused |
| `write_off(farmer: Address) -> i128` | admin | fails until `due_at` has passed. Calls `pool.record_loss(principal)`, zeroes the debt, returns principal written off |
| `debt_of(farmer: Address) -> i128` | — | `principal + interest`, 0 if no line |
| `credit_line(farmer: Address) -> Option<CreditLine>` | — | |
| `credit_record(farmer: Address) -> CreditRecord` | — | lifetime history, zeros if unknown |
| `pool() -> Address`, `settlement() -> Option<Address>` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `DealerApproved` | `dealer` | — |
| `DealerRevoked` | `dealer` | — |
| `CreditOpened` | `farmer` | `limit`, `interest_bps`, `expires_at` |
| `Redeemed` | `farmer`, `dealer` | `amount`, `fee`, `invoice` |
| `RepaymentApplied` | `farmer` | `principal`, `interest` |
| `DirectRepayment` | `farmer`, `payer` | `amount` |
| `WrittenOff` | `farmer` | `principal`, `interest` |
| `DealerProposed` | `dealer` | — |
| `GuardianProposed`, `GuardianChanged` | `guardian` | — |
| `LimitsProposed`, `LimitsChanged` | — | `max_line`, `max_dealer_window` |
| `DueExtended` | `farmer` | `due_at` |
| `RepaidLate` | `farmer` | `due_at` |

### Safeguards against the co-op's own admin

Without them, one person could approve their own shop, open lines for made-up farmers and spend the
pool there. Three independent limits apply since v0.4.0:

1. **Guardian.** Someone outside the co-op, ideally chosen by the funders, confirms every new dealer and
   every looser cap. The admin cannot remove them. If the guardian loses their key, new dealers wait
   for a contract upgrade, which has its own 3-day notice.
2. **Caps** on one farmer's line and on what one dealer receives. The dealer window is a fixed 30 days that
   starts with a sale, so a dealer can receive up to twice the cap around the end of one window.
3. **Reserve.** The co-op's own money pays for losses before funders do, and lending can be tied to it.

All three are off until they are set, so check `guardian`, `limits` and `min_reserve_bps` before
funding a pool.

## 7. `harvest-settlement`

### Storage

```rust
enum LotStatus { Open, Paid, Settled, Cancelled }
struct Lot { id: u64, buyer: Address, crop: Symbol, levy_bps: u32, price_per_kg: i128, total_kg: i128,
            status: LotStatus, cursor: u32, levy_total: i128 }
struct Delivery { farmer: Address, kg: i128 }
enum SettlementKey { Token, Voucher, Pool, Treasury, LevyBps, NextLotId, Lot(u64), Deliveries(u64),
                     Held(Address), Signed(u64, Address) }        // Signed: since v0.4.0
```

- `MAX_DELIVERIES_PER_LOT = 200` bounds the deliveries entry (about 60 bytes per farmer).
- `MAX_BATCH = 10` farmers per `distribute` call. Measured: a farmer with debt emits about
  1,108 bytes of events (two transfers, `RepaymentApplied`, `Repaid`, `FarmerPaid`). Soroban
  caps contract events at 16,384 bytes per transaction, so one transaction holds at most 14.
  This is why payment and distribution are separate steps: the buyer signs once, and the
  payout runs in as many batches as needed.

Heaviest `distribute` calls, measured on the release wasm with a full 200-farmer lot. Every farmer
in the batch is in debt and still has money left over, and the batch of 10 also closes the lot
(`contracts/harvest-settlement/tests/limits.rs`; CI fails if less than 25% of the event limit is free):

| | 1 farmer | 5 farmers | 10 farmers | Testnet limit | Used by 10 |
|---|---|---|---|---|---|
| Event bytes | 1,344 | 5,776 | 11,452 | 16,384 | 70% |
| Instructions (million) | 5.8 | 21.6 | 41.6 | 400 | 10% |
| Footprint entries | 25 | 57 | 97 | 400 | 24% |
| Write entries | 8 | 20 | 35 | 200 | 18% |
| Write bytes | 2,452 | 6,052 | 10,556 | 132,096 | 8% |

Each figure is the higher of two runs: farmers who can receive the token, and farmers who can't, so
their payouts are held. Limits were read from testnet on 26 December 2026. The figures come from the
local Soroban host, so a real transaction can differ slightly.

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
| 8 | `TotalMismatch` (lot total is not the amount the buyer agreed to) |
| 9 | `NothingToClaim` |
| 10 | `NoDelivery` (this farmer is not in the lot) |

### Functions

| Function | Auth | Effect |
|---|---|---|
| `__constructor(admin, token, voucher, pool, treasury: Address, levy_bps: u32)` | — | |
| `create_lot(buyer: Address, crop: Symbol, price_per_kg: i128) -> u64` | operator | new `Open` lot with the current levy fixed into it. Blocked while paused |
| `record_delivery(lot_id: u64, farmer: Address, kg: i128)` | operator | adds kg, merges same farmer |
| `correct_delivery(lot_id: u64, farmer: Address, kg: i128)` | operator | replaces a weight in an `Open` lot; 0 removes it |
| `sign_delivery(lot_id: u64, farmer: Address, kg: i128) -> bool` | farmer | records the weight the farmer says they delivered; true if it matches. `Open` lots only |
| `signed_kg(lot_id: u64, farmer: Address) -> Option<i128>`, `signatures(lot_id: u64) -> Vec<Option<i128>>` | — | `signatures` is in the order of `deliveries` |
| `cancel_lot(lot_id: u64)` | operator | `Open` → `Cancelled` |
| `pay_lot(lot_id: u64, expected_total: i128) -> i128` | buyer | fails unless `expected_total` equals the lot total, pulls `total_kg * price_per_kg` from the buyer into the contract, `Open` → `Paid`, returns the amount. Blocked while paused |
| `distribute(lot_id: u64, max: u32) -> u32` | none (permissionless) | pays the next `min(max, 10)` deliveries: `gross = kg * price`, `levy = gross * levy_bps / 10_000`, `repaid = min(net, debt)` sent to pool then `voucher.apply_repayment`, remainder to farmer, batch levy to treasury. Returns farmers still unpaid. Last batch sets `Settled`. A transfer the token refuses is held for that account and the batch continues. Never paused |
| `claim(account: Address) -> i128` | none (permissionless) | sends held money to `account`. Never paused |
| `held(account: Address) -> i128` | — | money waiting for `account` |
| `set_levy(levy_bps: u32)` | admin | applies to lots opened afterwards |
| `lot(lot_id: u64) -> Lot` | — | |
| `deliveries(lot_id: u64) -> Vec<Delivery>` | — | |
| `levy_bps() -> u32`, `treasury() -> Address` | — | |

### Events

| Event | Topics | Data |
|---|---|---|
| `LotCreated` | `lot_id`, `buyer` | `crop`, `price_per_kg` |
| `DeliveryRecorded` | `lot_id`, `farmer` | `kg` |
| `FarmerPaid` | `lot_id`, `farmer` | `gross`, `levy`, `repaid`, `paid` |
| `LotPaid` | `lot_id` | `buyer`, `total` |
| `LotSettled` | `lot_id` | `levy_total` |
| `LotCancelled` | `lot_id` | — |
| `PayoutHeld` | `lot_id`, `account` | `amount` |
| `PayoutClaimed` | `account` | `amount` |
| `DeliveryCorrected` | `lot_id`, `farmer` | `old_kg`, `new_kg` |
| `DeliverySigned` | `lot_id`, `farmer` | `kg`, `recorded_kg` |

`FarmerPaid.paid` is what the farmer is owed from the sale. If the transfer failed, a
`PayoutHeld` event for the same amount comes before it in the same transaction.

## 8. Governance (all contracts)

| Function | Auth | Effect |
|---|---|---|
| `admin() -> Address`, `pending_admin() -> Option<Address>` | — | |
| `propose_admin(new_admin: Address)` | admin | step 1: name a successor |
| `accept_admin()` | proposed admin | step 2: the successor signs and takes over |
| `pause()`, `unpause()`, `paused() -> bool` | admin (views: none) | see below |
| `schedule_upgrade(wasm_hash: BytesN<32>) -> u64` | admin | announces new code, returns when it may run |
| `cancel_upgrade()` | admin | |
| `apply_upgrade()` | admin | switches code, at least 3 days after `schedule_upgrade` |
| `pending_upgrade() -> Option<PendingUpgrade>` | — | |

`input-voucher` and `harvest-settlement` also have an operator, the key that does daily work:

| Function | Auth | Effect |
|---|---|---|
| `operator() -> Address` | — | the admin, until another address is named |
| `set_operator(operator: Address)` | admin | replaces the operator at once |

| Operator | Admin only |
|---|---|
| `open_credit`, `extend_due`, `create_lot`, `record_delivery`, `correct_delivery`, `cancel_lot` | `approve_dealer`, `revoke_dealer`, `set_limits`, `write_off`, the reserve, `set_levy`, wiring, and everything in the table above |

Approving a dealer and lending to a farmer need different keys, so a stolen operator key cannot add
its own dealer and send pool money there. It is one address per contract, to keep signatures simple.
A team uses one Stellar account with several signers.

Pause stops new exposure and never traps money:

| Blocked while paused | Always allowed |
|---|---|
| `deposit`, `disburse`, `open_credit`, `redeem`, `create_lot`, `pay_lot` | `withdraw`, the withdrawal queue, `repay`, `apply_repayment`, `distribute`, `claim`, `write_off` |

Each contract is paused on its own. Pausing the pool alone is enough to stop lending.

Errors: 100 `Paused`, 101 `NoPendingAdmin`, 102 `NoPendingUpgrade`, 103 `UpgradeTooEarly`.
Events: `OperatorChanged`, `AdminProposed`, `AdminChanged`, `PauseChanged`, `UpgradeScheduled`, `UpgradeCancelled`,
`Upgraded`.

## 9. Worked example

Pool holds 10,000 USDC from one funder (10,000 shares). A farmer gets a 300 USDC line at
800 bps (8%). They redeem 250 USDC of fertilizer → debt = 250 + 20 = 270 USDC.
At harvest they deliver 900 kg of maize to a lot priced at 0.45 USDC/kg. Coop levy is 200 bps.

- gross = 900 × 0.45 = 405.00 USDC
- levy = 405 × 2% = 8.10 USDC → coop treasury
- net = 396.90 USDC
- repaid = min(396.90, 270) = 270 USDC → pool (20 interest, 250 principal)
- paid to farmer = 126.90 USDC

Pool total assets go from 10,000 to 10,020 USDC. Each share is now worth 1.002 USDC.

## 10. Trust assumptions (stated, not hidden)

- The coop operator records delivered weight. A dishonest operator can misreport kg.
  The contract makes every record public and attributable. It does not verify scales. Farmers can sign
  for their own weight, so a disagreement is public before the buyer pays, but it does not stop the sale.
- The admin can still collude with the guardian, and the operator can keep extending a due date to hide
  a default. Both leave public events.
- A farmer who sells outside the co-op skips the automatic repayment. The debt stays, and the default is
  recorded after the due date, but nothing forces them to pay.
- The admin chooses dealers. A dealer colluding with a farmer could hand over cash
  instead of goods. The invoice hash on every redemption makes this auditable after the fact.
- The pool does not take the voucher contract's word for a repayment: it checks its own token
  balance before booking one.
- The admin can replace contract code, but only 3 days after announcing the new hash on-chain.
  Funders can withdraw free funds in that window and queue for the rest. Money already lent to
  farmers still arrives only when it is repaid, so the delay reduces this trust and does not remove it.
- A funder who queues more than the pool's liquid money stops new loans until they are paid or
  cancel. That is intended: lending money to farmers while refusing it to its owner would be worse.
- `distribute` is permissionless. That is safe because every destination (recorded farmer,
  pool, treasury) is fixed before `pay_lot`, and the cursor only moves forward.
- Donations do not move the share price, which closes the first-depositor inflation attack.
  Tokens sent straight to a contract by mistake are not credited to anyone.
