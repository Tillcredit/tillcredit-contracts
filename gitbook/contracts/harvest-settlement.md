# harvest-settlement

Runs harvest lots. It takes the buyer's payment and splits it across farmers: levy first,
then debt, then the farmer's share.

Testnet: [`CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD`](https://stellar.expert/explorer/testnet/contract/CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD)

## Write functions

| Function | Who signs | Triggered by | Returns | Can fail with |
| --- | --- | --- | --- | --- |
| `__constructor(admin, token, voucher, pool, treasury: Address, levy_bps: u32)` | deployer | deployment | — | `LevyTooHigh` |
| `create_lot(buyer: Address, crop: Symbol, price_per_kg: i128) -> u64` | admin | **Open lot** on `/coop` | new lot id | `InvalidAmount` |
| `record_delivery(lot_id: u64, farmer: Address, kg: i128)` | admin | **Record delivery** on `/lot` | — | `InvalidAmount`, `LotNotFound`, `LotNotOpen`, `TooManyDeliveries` |
| `cancel_lot(lot_id: u64)` | admin | **Cancel lot** on `/lot` | — | `LotNotFound`, `LotNotOpen` |
| `pay_lot(lot_id: u64) -> i128` | buyer | **Pay lot** on `/buyer` or `/lot` | amount paid | `LotNotFound`, `LotNotOpen`, `LotEmpty` |
| `distribute(lot_id: u64, max: u32) -> u32` | nobody (anyone can call) | **Pay next farmers** on `/lot` | farmers still unpaid | `InvalidAmount` (max = 0), `LotNotFound`, `LotNotPaid` |
| `set_levy(levy_bps: u32)` | admin | admin action | — | `LevyTooHigh` (over 2,000 bps) |

### What `distribute` does for each farmer

For each of the next `min(max, 10)` farmers:

```
gross  = kg × price_per_kg
levy   = gross × levy_bps / 10,000
net    = gross − levy
repaid = min(net, input_voucher.debt_of(farmer))
         → tokens sent to credit-pool, then input_voucher.apply_repayment(farmer, repaid)
paid   = net − repaid → tokens sent to the farmer
```

The levy for the batch goes to the treasury in one transfer. The call that pays the last
farmer sets the lot to `Settled`.

## Read functions

| Function | Returns |
| --- | --- |
| `lot(lot_id) -> Lot` | `{id, buyer, crop, price_per_kg, total_kg, status, cursor, levy_total}` |
| `deliveries(lot_id) -> Vec<Delivery>` | `[{farmer, kg}]` in recording order |
| `levy_bps()`, `treasury()`, `admin()` | config |
