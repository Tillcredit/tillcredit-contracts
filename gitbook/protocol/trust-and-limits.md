# Trust assumptions and limits

TillCredit makes each step public and attributable. It doesn't remove every trusted party.
These are the parts you still have to trust.

## Trusted parties

| Party | Trusted to | If they misbehave |
| --- | --- | --- |
| Co-op admin and operator | record true delivery weights, approve honest dealers, open sensible lines | Wrong weights move payout between farmers. Each farmer can sign for their own weight, so a disagreement is public before the buyer pays. |
| Agro-dealer | hand over real inputs for each redemption | A dealer and farmer could swap goods for cash. Every redemption stores a 32-byte receipt hash, so audits can match invoices. |
| Buyer | pay the agreed lot | Until `pay_lot`, nothing is paid out. A lot that is never paid can be cancelled. |

## Limits on the co-op admin

Added in v0.4.0. The [public testnet deployment](../deployments.md) still runs v0.3.0 and does not have them yet.
They are off until they are set, so check them before you fund a pool.

| Safeguard | What it stops |
| --- | --- |
| **Guardian**: an outsider confirms every new dealer and any looser cap. The admin can't remove them | the admin approving their own shop |
| **Caps** on one farmer's line and on what a dealer receives in 30 days | a large loss before anyone notices |
| **Reserve**: the co-op's own money pays for losses first, and can't leave while money is lent out | lending carelessly with other people's money |
| **Due dates**: a debt can't be written off early | quietly forgiving a friend's debt |

What they don't stop: an admin and a guardian working together, or a farmer who sells outside the co-op.

## What the contracts guarantee

* Only the voucher contract can make the pool pay out, and only to an approved dealer,
  within the farmer's limit, before the line expires.
* A farmer's debt goes down in three ways only: the settlement contract repays it from a harvest,
  someone repays it from a wallet, or the admin writes it off after its due date. For both kinds of
  repayment the pool checks that the tokens arrived.
* `distribute` is permissionless and safe: every recipient (farmer, pool, treasury) is
  fixed before the buyer pays, and the cursor only moves forward.
* Tokens sent straight to the pool don't move the share price, which closes the first-depositor
  inflation attack.
* The admin can pause new business and replace code after 3 days' notice. See
  [Admin controls](../contracts/governance.md).

## Network limits that shaped the design

| Limit | Value | Effect on TillCredit |
| --- | --- | --- |
| Contract events per transaction | 16,384 bytes | A farmer with debt emits about 1,108 bytes of events, so one transaction can pay at most 14. Settlement is therefore split into `pay_lot` plus `distribute` in batches of **10**, which leaves 30% free in the heaviest case. |
| Deliveries per lot | 200 (contract constant) | Keeps the deliveries entry small (about 60 bytes per farmer). |
| RPC event retention | about 7 days on public testnet RPC | The indexer must start within a week of deployment, or load the published event snapshot. |

## Not audited

The contracts haven't been audited. They run on testnet with TUSDC, a test asset with no
value. Don't use them with real money before an independent audit.
