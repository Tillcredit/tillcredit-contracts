# credit-pool

Holds funders' tokens. It pays agro-dealers, but only when `input-voucher` asks.

Testnet: [`CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2`](https://stellar.expert/explorer/testnet/contract/CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2)

## Write functions

| Function | Who signs | Triggered by | Returns | Can fail with |
| --- | --- | --- | --- | --- |
| `__constructor(admin: Address, token: Address)` | deployer | deployment | — | — |
| `set_voucher(voucher: Address)` | admin | deploy script, once | — | `VoucherAlreadySet` |
| `deposit(funder: Address, amount: i128)` | funder | **Deposit** on `/pool` | `i128` shares minted | `InvalidAmount`, `ZeroShares`, `PoolDepleted`, `Paused` |
| `withdraw(funder: Address, shares: i128)` | funder | **Withdraw** on `/pool` | `i128` tokens paid | `InvalidAmount`, `InsufficientShares`, `InsufficientLiquidity` |
| `disburse(dealer: Address, amount: i128)` | voucher contract | `input_voucher.redeem` | — | `VoucherNotSet`, `InvalidAmount`, `InsufficientLiquidity`, `Paused` |
| `record_repayment(principal: i128, interest: i128)` | voucher contract | `input_voucher.apply_repayment` or `repay` | — | `InvalidAmount`, `ExceedsOutstanding`, `RepaymentNotReceived` |
| `record_loss(principal: i128)` | voucher contract | `input_voucher.write_off` | — | `InvalidAmount`, `ExceedsOutstanding` |

## Read functions

| Function | Returns |
| --- | --- |
| `total_assets() -> i128` | `liquid + outstanding` |
| `liquid() -> i128` | funds free to lend or withdraw, as booked by the pool |
| `outstanding() -> i128` | principal currently lent to farmers |
| `total_shares() -> i128` | all shares in issue |
| `shares_of(funder: Address) -> i128` | one funder's shares |
| `token()`, `voucher() -> Option<Address>` | config |

The [admin controls](governance.md) (`admin`, `propose_admin`, `pause`, `schedule_upgrade` and the
others) are exported too.

## Share math

* First deposit: `shares = amount`.
* Later deposits: `shares = amount × total_shares / total_assets`, rounded down. If this
  rounds to 0, the call fails with `ZeroShares` and no tokens move.
* Withdraw: `amount = shares × total_assets / total_shares`, rounded down, and limited by
  `liquid`. Money that is lent out can't be withdrawn until it is repaid.

* Only booked deposits and repayments count. Tokens sent straight to the contract change nothing,
  so nobody can inflate the share price to cheat the next funder.

## Events

`deposited(funder) {amount, shares}`, `withdrawn(funder) {amount, shares}`,
`disbursed(dealer) {amount}`, `repaid {principal, interest}`, `loss_recorded {principal}`.
