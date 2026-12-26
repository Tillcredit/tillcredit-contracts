# Admin controls

All three contracts export the same controls, from the shared crate `crates/governance`.

| Function | Who signs | Effect |
| --- | --- | --- |
| `admin()`, `pending_admin()` | — | who is in charge, and who was named next |
| `propose_admin(new_admin)` | admin | step 1: name a successor |
| `accept_admin()` | the successor | step 2: take over |
| `pause()`, `unpause()`, `paused()` | admin | stop or resume new business |
| `schedule_upgrade(wasm_hash)` | admin | announce new code; returns when it may run |
| `cancel_upgrade()` | admin | withdraw the announcement |
| `apply_upgrade()` | admin | switch to the announced code, at least 3 days later |
| `pending_upgrade()` | — | the announced hash and its date |

## A separate key for daily work

Since v0.3.0, `input-voucher` and `harvest-settlement` have an operator. `set_operator(address)`,
signed by the admin, names it; `operator()` shows it. Until one is named, the admin does this work.

| Operator | Admin only |
| --- | --- |
| open credit lines | approve and revoke dealers |
| open and cancel lots, record deliveries | set the levy, write off debt |
| | pause, upgrade, name an operator or a new admin |

A field officer's phone is easier to lose than a key in a safe. With a stolen operator key, a thief
can't add their own shop as a dealer and send pool money to it.

## What a pause does

A pause stops new exposure. It never traps money.

| Blocked | Always works |
| --- | --- |
| funder deposits | funder withdrawals, up to the free funds, and the withdrawal queue |
| new credit lines and purchases | repayments |
| new lots and buyer payments | farmer payouts and claims |

## Why upgrades wait 3 days

An admin who can swap code instantly can take everything. With notice, anyone can compare the
announced hash with the published source, and funders can withdraw free funds first. Money already
lent to farmers can't be withdrawn until it is repaid, so the delay reduces the trust you place in
the admin but doesn't remove it.
