# Changelog

## v0.4.0 (unreleased)

Limits on what the co-op itself can do. Storage-compatible with v0.2.0 and v0.3.0. New safeguards are
off until they are set.

### Added

- **Guardian**: an outsider confirms new dealers and looser caps, and the admin cannot remove them.
- **Caps** on one farmer's line and on what one dealer receives in 30 days.
- **Co-op reserve** that pays for losses before funders do, with an optional minimum for new lending.
- **Due dates**: `due_at`, `extend_due`, and `late_repayments` in the farmer's history. No penalty fee.
- **Signed weights**: farmers confirm or dispute their own delivery with `sign_delivery`.
- `correct_delivery`, so a typing mistake no longer means cancelling the lot.
- An upgrade test from the exact v0.3.0 code on testnet, and `scripts/smoke-safeguards.sh`.

### Changed

- `write_off` is refused until the debt is due.

### Removed

- `docs/DOCS-PROMPT.md`, and the outdated build plan in `AGENTS.md`.

## v0.3.0 (2026-12-29)

Storage-compatible with v0.2.0. The testnet contracts moved to it on 29 December through their own 3-day upgrade
notice, keeping their addresses, balances and history.

### Added

- **Withdrawal queue.** Funders could only leave with money that happened to be free. They can now
  wait in line and are paid first as farmers repay: `request_withdrawal`, `cancel_withdrawal`,
  `process_withdrawals`, `available`, `withdrawal_queue`, `withdrawal_ticket`.
- **Operator role.** Daily work (credit lines, lots, deliveries) can run on a separate key that cannot
  approve dealers, change fees, write off debt, pause, upgrade or change the admin.
- An upgrade test that starts a season on the exact v0.2.0 code from testnet, upgrades mid-season and
  finishes it.
- The heaviest payout batches are measured against testnet limits in CI, and a batch of 10 leaves 30% of
  the tightest one free. Sequence diagrams in the spec.
- Property tests on the share maths: random sequences must keep the books balanced, and only a
  recorded loss may lower the share price.
- `scripts/upgrade-testnet.sh` and `scripts/smoke-queue.sh`. 80 tests in total.

### Changed

- `disburse` and `withdraw` are limited by `available`, not `liquid`. The two are equal while nobody
  is waiting.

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
