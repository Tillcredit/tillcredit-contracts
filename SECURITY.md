# Security Policy

## Audit status

The TillCredit contracts are **unaudited** and deployed on **Stellar testnet only**. They use
a test asset (TUSDC) with no value. Do not deploy them with real funds before an independent
audit.

## Reporting a vulnerability

Please **do not open a public issue**. Report privately through
[GitHub Security Advisories](https://github.com/Tillcredit/tillcredit-contracts/security/advisories/new)
with the contract, function, a reproduction (ideally a failing test), and the impact. We aim to
acknowledge within 72 hours and to agree on a disclosure timeline with you.

## Scope

In scope: `credit-pool`, `input-voucher`, `harvest-settlement` and `scripts/`. This includes:

- theft or locking of pool or lot funds
- bypassing `require_auth`, the dealer allowlist or credit limits
- share accounting or rounding errors that move value between funders
- the repayment waterfall paying the wrong party or the wrong amount
- a lot that can never finish settling (resource-limit griefing)

## Trust assumptions

These are known and by design:

- The **admin** approves dealers, and the **operator** (the admin unless another key is named) opens
  credit lines, creates lots and records delivery weights. A malicious operator can misreport kilograms. Weights are off-chain facts.
- The **buyer** must pay the full lot. TillCredit doesn't enforce sale contracts off-chain.
- **Interest** is a flat fee in basis points, capped at 50%.
- **Upgrades** need 3 days' public notice. Funds already lent out cannot leave in that window.

## Fixed in v0.2.0

Found in our own review of v0.1.0. Each one has a regression test.

| Problem in v0.1.0 | Fix |
|---|---|
| One farmer who could not receive the token made `distribute` fail forever, locking the whole lot | Failed payouts are held for `claim` and the batch continues |
| `pay_lot` charged whatever the lot total was when it ran, so a late delivery could raise the bill | The buyer passes `expected_total` |
| `set_levy` changed the levy on lots the buyer had already paid | The levy is fixed when the lot opens |
| Tokens sent straight to the pool moved the share price | The pool counts only booked funds |
| The pool booked a repayment without checking that the tokens arrived | It checks its balance first |
| No pause, admin rotation or upgrade path | `crates/governance`, with a 3-day upgrade delay |

Report app and indexer issues in their own repos.
