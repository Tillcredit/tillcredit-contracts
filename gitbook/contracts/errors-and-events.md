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
| 5 | `InsufficientLiquidity` | not enough unlent tokens; some are lent out until harvest |
| 6 | `ZeroShares` | the deposit is too small to mint one share unit |
| 7 | `ExceedsOutstanding` | repayment or loss larger than the principal lent |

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

## Events

`topic[0]` is the event name. The fields marked as topics follow it. Data is a map.

| Contract | Event | Topics | Data |
| --- | --- | --- | --- |
| credit-pool | `deposited` | funder | amount, shares |
| credit-pool | `withdrawn` | funder | amount, shares |
| credit-pool | `disbursed` | dealer | amount |
| credit-pool | `repaid` | — | principal, interest |
| credit-pool | `loss_recorded` | — | principal |
| input-voucher | `dealer_approved` | dealer | — |
| input-voucher | `dealer_revoked` | dealer | — |
| input-voucher | `credit_opened` | farmer | limit, interest_bps, expires_at |
| input-voucher | `redeemed` | farmer, dealer | amount, fee, invoice |
| input-voucher | `repayment_applied` | farmer | principal, interest |
| input-voucher | `written_off` | farmer | principal, interest |
| harvest-settlement | `lot_created` | lot_id, buyer | crop, price_per_kg |
| harvest-settlement | `delivery_recorded` | lot_id, farmer | kg |
| harvest-settlement | `lot_paid` | lot_id | buyer, total |
| harvest-settlement | `farmer_paid` | lot_id, farmer | gross, levy, repaid, paid |
| harvest-settlement | `lot_settled` | lot_id | levy_total |
| harvest-settlement | `lot_cancelled` | lot_id | — |

The [indexer](../developers/indexer-api.md) decodes all 17 events.
