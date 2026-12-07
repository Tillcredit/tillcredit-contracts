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

- The **admin** (coop operator) approves dealers, opens credit lines, creates lots and records
  delivery weights. A malicious admin can misreport kilograms. Weights are off-chain facts.
- The **buyer** must pay the full lot. TillCredit doesn't enforce sale contracts off-chain.
- **Interest** is a flat fee in basis points, capped at 50%.
- **First-depositor share inflation:** an early funder could donate tokens straight to the
  pool to skew the share price for the next funder. The deploy script closes this gap by
  having the admin make the first deposit (100 TUSDC) before the pool is shared.

Report app and indexer issues in their own repos.
