# Economic model

All amounts use the token's 7 decimals on-chain (1 TUSDC = 10,000,000 units). They are shown
here in whole tokens. Every division rounds down.

## One farmer, one season

The worked example from the contract spec:

| Step | Calculation | Amount |
| --- | --- | --- |
| Credit line | limit 300, fee 800 bps (8%) | — |
| Fertilizer bought | — | 250.00 |
| Fee | 250 × 8% | 20.00 |
| Debt | 250 + 20 | **270.00** |
| Delivery | 900 kg at 0.45 per kg | gross **405.00** |
| Co-op levy | 405 × 2% (200 bps) | 8.10 → treasury |
| Net | 405 − 8.10 | 396.90 |
| Repaid to the pool | min(396.90, 270) | 270.00 (20 fee + 250 principal) |
| **Paid to the farmer** | 396.90 − 270 | **126.90** |

If the net is less than the debt, all of the net goes to the pool and the rest of the debt
stays on the line.

## Funder returns: pool shares

* The first deposit mints shares 1:1.
* After that, `shares = amount × total_shares / total_assets`.
* A withdrawal pays `shares × total_assets / total_shares`.
* `total_assets = liquid balance + principal lent out`.

Fees raise `total_assets` without minting shares, so each share is worth more. In the
example, a pool of 10,000 shares and 10,000 TUSDC gets 20 TUSDC of fee income, so each
share is worth **1.002 TUSDC**.

A write-off removes the unpaid principal from `total_assets`, so each share is worth less.
All funders share the loss in proportion to their shares.

## Break-even default rate

Say a pool lends 10,000 TUSDC at an 8% fee to 40 farmers (250 each).

| Farmers who default | Fees earned | Principal lost | Pool after the season | Share value |
| --- | --- | --- | --- | --- |
| 0 | 800 | 0 | 10,800 | 1.080 |
| 2 | 760 | 500 | 10,260 | 1.026 |
| 3 | 740 | 750 | 9,990 | 0.999 |
| 4 | 720 | 1,000 | 9,720 | 0.972 |

A defaulting farmer pays nothing in this table. In practice, partial repayment from a
small harvest reduces the loss.

The pool breaks even when the default share is `fee / (1 + fee)`. At 8% that's
**0.08 / 1.08 = 7.4%** of borrowers. The co-op sets the fee to cover its expected default
rate.

## Co-op income

The levy (default 200 bps, capped at 2,000 bps) is taken from each farmer's gross before
repayment, and goes to the co-op treasury. A 200-farmer lot of 900 kg each at 0.45 per kg
is worth 81,000 TUSDC and pays the co-op **1,620 TUSDC**.

## Settlement cost

`distribute` pays up to 10 farmers per transaction, so a full 200-farmer lot needs **20
calls**. Anyone can make them, so the co-op, the buyer or a funder can pay the network fees.
