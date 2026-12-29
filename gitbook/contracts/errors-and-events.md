# Errors and events

## Error codes

A failed call returns `Error(Contract, #N)`. The SDK turns it into a `ContractError` with a
plain-language message.

### credit-pool

| # | Name | Meaning |
| --- | --- | --- |
| 1 | `VoucherAlreadySet` | the voucher contract is already connected |
| 2 | `VoucherNotSet` | the pool isn't connected to a voucher yet |
| 3 | `InvalidAmount` | amount or shares ≤ 0 |
| 4 | `InsufficientShares` | withdrawing more shares than you own |
| 5 | `InsufficientLiquidity` | not enough free tokens; the rest is lent out or owed to waiting funders |
| 6 | `ZeroShares` | the deposit is too small to mint one share unit |
| 7 | `ExceedsOutstanding` | repayment or loss larger than the principal lent |
| 8 | `RepaymentNotReceived` | the repayment tokens are not in the pool |
| 9 | `PoolDepleted` | every asset was written off, so new deposits would be diluted |
| 10 | `NothingToWithdraw` | the shares are worth nothing, so there is nothing to wait for |
| 11 | `TicketNotFound` | this withdrawal was already paid or cancelled |
| 12 | `ReserveTooSmall` | the co-op's reserve is too small for more lending |
| 13 | `MoneyIsLentOut` | the reserve and its minimum can't go down while money is lent out |

### input-voucher

| # | Name | Meaning |
| --- | --- | --- |
| 1 | `SettlementAlreadySet` | the settlement contract is already connected |
| 2 | `SettlementNotSet` | the settlement contract isn't connected yet |
| 3 | `InvalidAmount` | amount or limit ≤ 0, or nothing to write off |
| 4 | `DealerNotApproved` | the dealer isn't on the allowlist |
| 5 | `NoCreditLine` | the farmer has no credit line |
| 6 | `CreditExpired` | the season line has ended |
| 7 | `LimitExceeded` | the purchase is over the remaining credit |
| 8 | `OutstandingDebt` | a new line can't be opened while the farmer owes money |
| 9 | `RepaymentExceedsDebt` | repayment larger than the debt |
| 10 | `RateTooHigh` | the fee is over 5,000 bps (50%) |
| 11 | `InvalidExpiry` | the end date isn't in the future |
| 12 | `LineTooLarge` | over the cap for one farmer |
| 13 | `DealerCapReached` | the dealer has received the most allowed in 30 days |
| 14 | `NothingToConfirm` | nothing is waiting for the guardian |
| 15 | `NotDueYet` | the debt isn't due, so it can't be written off |
| 16 | `InvalidDueDate` | a due date can only move later |

### harvest-settlement

| # | Name | Meaning |
| --- | --- | --- |
| 1 | `InvalidAmount` | price, kg or batch size ≤ 0 |
| 2 | `LotNotFound` | no lot with this id |
| 3 | `LotNotOpen` | the lot is already paid, settled or cancelled |
| 4 | `LotEmpty` | no deliveries recorded |
| 5 | `TooManyDeliveries` | the lot already has 200 farmers |
| 6 | `LevyTooHigh` | the levy is over 2,000 bps (20%) |
| 7 | `LotNotPaid` | `distribute` called before `pay_lot` |
| 8 | `TotalMismatch` | the lot total is not what the buyer agreed to |
| 9 | `NothingToClaim` | no money is held for this account |
| 10 | `NoDelivery` | this farmer has no delivery in this lot |

### All contracts

| # | Name | Meaning |
| --- | --- | --- |
| 100 | `Paused` | the admin has paused this action |
| 101 | `NoPendingAdmin` | no admin transfer to accept |
| 102 | `NoPendingUpgrade` | no upgrade is scheduled |
| 103 | `UpgradeTooEarly` | the 3-day notice has not ended |

## Events

`topic[0]` is the event name. The fields marked as topics follow it. Data is a map.

| Contract | Event | Topics | Data |
| --- | --- | --- | --- |
| credit-pool | `deposited` | funder | amount, shares |
| credit-pool | `withdrawn` | funder | amount, shares |
| credit-pool | `disbursed` | dealer | amount |
| credit-pool | `repaid` | — | principal, interest |
| credit-pool | `withdrawal_queued` | id, funder | shares |
| credit-pool | `withdrawal_filled` | id, funder | amount, shares, shares_left |
| credit-pool | `withdrawal_returned` | id, funder | shares |
| input-voucher, harvest-settlement | `operator_changed` | operator | — |
| credit-pool | `loss_recorded` | — | principal |
| credit-pool | `reserve_added` | from | amount |
| credit-pool | `reserve_removed` | to | amount |
| credit-pool | `reserve_used` | — | amount |
| credit-pool | `min_reserve_changed` | — | bps |
| input-voucher | `dealer_approved` | dealer | — |
| input-voucher | `dealer_revoked` | dealer | — |
| input-voucher | `credit_opened` | farmer | limit, interest_bps, expires_at |
| input-voucher | `redeemed` | farmer, dealer | amount, fee, invoice |
| input-voucher | `repayment_applied` | farmer | principal, interest |
| input-voucher | `direct_repayment` | farmer, payer | amount |
| input-voucher | `written_off` | farmer | principal, interest |
| input-voucher | `dealer_proposed` | dealer | — |
| input-voucher | `guardian_proposed`, `guardian_changed` | guardian | — |
| input-voucher | `limits_proposed`, `limits_changed` | — | max_line, max_dealer_window |
| input-voucher | `due_extended`, `repaid_late` | farmer | due_at |
| harvest-settlement | `lot_created` | lot_id, buyer | crop, price_per_kg |
| harvest-settlement | `delivery_recorded` | lot_id, farmer | kg |
| harvest-settlement | `lot_paid` | lot_id | buyer, total |
| harvest-settlement | `farmer_paid` | lot_id, farmer | gross, levy, repaid, paid |
| harvest-settlement | `lot_settled` | lot_id | levy_total |
| harvest-settlement | `lot_cancelled` | lot_id | — |
| harvest-settlement | `payout_held` | lot_id, account | amount |
| harvest-settlement | `payout_claimed` | account | amount |
| harvest-settlement | `delivery_corrected` | lot_id, farmer | old_kg, new_kg |
| harvest-settlement | `delivery_signed` | lot_id, farmer | kg, recorded_kg |
| all | `admin_proposed`, `admin_changed` | new_admin | — |
| all | `pause_changed` | — | paused |
| all | `upgrade_scheduled` | — | wasm_hash, ready_at |
| all | `upgrade_cancelled`, `upgraded` | — | wasm_hash |

The [indexer](../developers/indexer-api.md) decodes all of them.
