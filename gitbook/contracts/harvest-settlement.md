# harvest-settlement

Runs harvest lots. It takes the buyer's payment and splits it across farmers: levy first,
then debt, then the farmer's share.

Testnet: [`CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU`](https://stellar.expert/explorer/testnet/contract/CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU)

## Write functions

| Function | Who signs | Triggered by | Returns | Can fail with |
| --- | --- | --- | --- | --- |
| `__constructor(admin, token, voucher, pool, treasury: Address, levy_bps: u32)` | deployer | deployment | — | `LevyTooHigh` |
| `create_lot(buyer: Address, crop: Symbol, price_per_kg: i128) -> u64` | admin | **Open lot** on `/coop` | new lot id | `InvalidAmount`, `Paused` |
| `record_delivery(lot_id: u64, farmer: Address, kg: i128)` | admin | **Record delivery** on `/lot` | — | `InvalidAmount`, `LotNotFound`, `LotNotOpen`, `TooManyDeliveries` |
| `cancel_lot(lot_id: u64)` | admin | **Cancel lot** on `/lot` | — | `LotNotFound`, `LotNotOpen` |
| `pay_lot(lot_id: u64, expected_total: i128) -> i128` | buyer | **Pay lot** on `/buyer` or `/lot` | amount paid | `LotNotFound`, `LotNotOpen`, `LotEmpty`, `TotalMismatch`, `Paused` |
| `distribute(lot_id: u64, max: u32) -> u32` | nobody (anyone can call) | **Pay next farmers** on `/lot` | farmers still unpaid | `InvalidAmount` (max = 0), `LotNotFound`, `LotNotPaid` |
| `claim(account: Address) -> i128` | nobody (anyone can call) | **Collect my money** on `/farmer` | amount sent | `NothingToClaim`, plus token errors |
| `set_levy(levy_bps: u32)` | admin | admin action, affects new lots only | — | `LevyTooHigh` (over 2,000 bps) |

### What `distribute` does for each farmer

For each of the next `min(max, 10)` farmers:

```
gross  = kg × price_per_kg
levy   = gross × lot.levy_bps / 10,000      (fixed when the lot was opened)
net    = gross − levy
repaid = min(net, input_voucher.debt_of(farmer))
         → tokens sent to credit-pool, then input_voucher.apply_repayment(farmer, repaid)
paid   = net − repaid → tokens sent to the farmer
```

The levy for the batch goes to the treasury in one transfer. The call that pays the last
farmer sets the lot to `Settled`.

### When a payout can't be delivered

A classic Stellar account needs a trustline before it can receive a token. If the token refuses a
transfer, the contract keeps that farmer's money, emits `payout_held`, and moves on to the next
farmer. Once the farmer is ready, anyone can call `claim(account)`, and the money can only go to
that account. The farmer's debt to the pool is still repaid either way.

### Why the buyer states the total

`pay_lot` takes the total the buyer agreed to. If the co-op records another delivery after the
buyer looked, the call fails with `TotalMismatch` and nothing is charged.

## Read functions

| Function | Returns |
| --- | --- |
| `lot(lot_id) -> Lot` | `{id, buyer, crop, levy_bps, price_per_kg, total_kg, status, cursor, levy_total}` |
| `deliveries(lot_id) -> Vec<Delivery>` | `[{farmer, kg}]` in recording order |
| `held(account) -> i128` | money waiting for that account |
| `levy_bps()`, `treasury()` | config |

The [admin controls](governance.md) (`admin`, `propose_admin`, `pause`, `schedule_upgrade` and the
others) are exported too.

