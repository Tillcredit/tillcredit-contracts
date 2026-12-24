# Changelog

## v0.2.0 (2026-12-24)

Security review of v0.1.0, and the features a real season needs. New testnet deployment.

### Fixed

- **A lot could lock forever.** One farmer who could not receive the token (for example, no
  trustline) made `distribute` fail every time, so nobody in the lot was paid and the pool was not
  repaid. Failed payouts are now held for `claim`, and the batch continues.
- **The buyer could be charged more than agreed.** `pay_lot` now takes `expected_total`.
- **The levy could change after the buyer paid.** It is now fixed when the lot opens.
- **Direct transfers moved the pool's share price**, which allows first-depositor inflation. The
  pool now counts only booked funds.
- **The pool booked repayments on trust.** It now checks that the tokens arrived.
- Deposits into a pool whose assets were all written off are refused instead of being diluted.

### Added

- `crates/governance`: pause, two-step admin transfer, and upgrades with 3 days' notice, on all
  three contracts. A pause never blocks withdrawals, repayments or payouts.
- `input_voucher.repay`: a farmer, or someone helping them, can repay before harvest.
- `input_voucher.credit_record`: lifetime borrowing and repayment history per farmer.
- Randomised whole-protocol tests, and a scripted live season on testnet.
- 20 more tests (63 in total).

### Breaking

- `pay_lot(lot_id)` is now `pay_lot(lot_id, expected_total)`.
- `Lot` has a new `levy_bps` field.

## v0.1.0 (2026-12-07)

First release: `credit-pool`, `input-voucher` and `harvest-settlement`.
