# How it works

Five roles take part. Each has a page in the app.

| Role | Who in real life | App page |
| --- | --- | --- |
| Funder | NGO, impact lender, co-op savings group | `/pool` |
| Co-op operator | The farmer cooperative's staff | `/coop` |
| Farmer | Co-op member | `/farmer` |
| Agro-dealer | Shop selling seed and fertilizer | `/dealer` |
| Buyer | Grain trader or processor buying the harvest | `/buyer` |

## The season, step by step

1. **A funder deposits stablecoin** into the credit pool and receives pool shares.
2. **The co-op approves agro-dealers** it trusts to sell genuine inputs.
3. **The co-op opens a credit line** for each farmer: a limit, a flat fee (for example 8%),
   and an end date.
4. **The farmer buys inputs** at an approved dealer. The farmer signs, and the pool pays the
   dealer directly. The farmer's debt becomes the price plus the fee.
5. **The co-op opens a harvest lot** with a buyer and an agreed price per kilogram.
6. **The co-op records each farmer's delivery** in kilograms.
7. **The buyer pays the whole lot** in one transaction.
8. **Anyone presses "Pay next farmers"** until every farmer is paid. Each farmer's share
   goes in this order:
   1. co-op levy → co-op treasury
   2. debt → back to the pool
   3. the rest → the farmer's wallet
9. **Funders withdraw** their shares, which now include the fees farmers paid.

If a farmer can't repay by the end of the season, the co-op can **write off** the line, and
the loss is shared by all funders through the share price.

## Diagram

```
 Funder ──deposit──► credit-pool ──pays──► Agro-dealer
                         ▲                     ▲
                         │ repayment           │ farmer redeems credit
                         │                     │
 Buyer ──pay_lot──► harvest-settlement ──► input-voucher (debt)
                         │
                         ├── levy ──► Co-op treasury
                         └── rest ──► Farmer
```
