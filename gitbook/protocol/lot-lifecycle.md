# Lot and credit-line lifecycle

## Harvest lot

```
            create_lot              pay_lot (buyer)          distribute … (anyone)
  (none) ─────────────► Open ──────────────────► Paid ──────────────────────► Settled
                         │                         │  cursor < deliveries: stays Paid
                         │ cancel_lot (admin)
                         ▼
                     Cancelled
```

| State | What can happen | Funds held by the settlement contract |
| --- | --- | --- |
| `Open` | `record_delivery` (adds kg; the same farmer merges), `cancel_lot`, `pay_lot` | none |
| `Paid` | `distribute` pays the next 10 farmers per call and moves `cursor` forward | the unpaid part of the lot |
| `Settled` | nothing; the lot is final | none |
| `Cancelled` | nothing | none |

Rules the contract enforces:

* A lot holds at most **200** farmers (`TooManyDeliveries`).
* `pay_lot` fails on an empty lot (`LotEmpty`) or if the total is not the one the buyer agreed to
  (`TotalMismatch`), and the buyer must sign it.
* A payout the token refuses is held for that farmer to `claim`. The lot still settles.
* The amount due is `total_kg × price_per_kg`, fixed when the buyer pays.
* `distribute` only moves forward. A farmer can't be paid twice, and the order of farmers
  is fixed by the order their deliveries were recorded.
* The call that pays the last farmer sets `Settled` and emits `lot_settled`.

## Credit line

```
 open_credit ──► Active ──redeem…──► Active (drawn ↑, debt ↑)
                   │
                   ├── apply_repayment until debt = 0 ──► Repaid ──open_credit──► new season
                   ├── expires_at passes ──► Expired (no new purchases; repayment still works)
                   └── write_off (admin) ──► Written off (debt = 0, pool records a loss)
```

| Field | Meaning |
| --- | --- |
| `limit` | the most the farmer can spend this season |
| `drawn` | total spent this season |
| `principal` | unpaid price of inputs |
| `interest` | unpaid fee (`amount × interest_bps / 10,000` on each purchase) |
| `interest_bps` | flat fee rate; at most 5,000 bps (50%) |
| `expires_at` | after this time, purchases fail with `CreditExpired` |

Repayments go to **interest first, then principal**. A new line can't be opened while the
farmer still owes anything (`OutstandingDebt`).
