# credit-pool

Holds funders' tokens. It pays agro-dealers, but only when `input-voucher` asks.

Testnet: [`CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC`](https://stellar.expert/explorer/testnet/contract/CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC)

## Write functions

| Function | Who signs | Triggered by | Returns | Can fail with |
| --- | --- | --- | --- | --- |
| `__constructor(admin: Address, token: Address)` | deployer | deployment | — | — |
| `set_voucher(voucher: Address)` | admin | deploy script, once | — | `VoucherAlreadySet` |
| `deposit(funder: Address, amount: i128)` | funder | **Deposit** on `/pool` | `i128` shares minted | `InvalidAmount`, `ZeroShares` |
| `withdraw(funder: Address, shares: i128)` | funder | **Withdraw** on `/pool` | `i128` tokens paid | `InvalidAmount`, `InsufficientShares`, `InsufficientLiquidity` |
| `disburse(dealer: Address, amount: i128)` | voucher contract | `input_voucher.redeem` | — | `VoucherNotSet`, `InvalidAmount`, `InsufficientLiquidity` |
| `record_repayment(principal: i128, interest: i128)` | voucher contract | `input_voucher.apply_repayment` | — | `InvalidAmount`, `ExceedsOutstanding` |
| `record_loss(principal: i128)` | voucher contract | `input_voucher.write_off` | — | `InvalidAmount`, `ExceedsOutstanding` |

## Read functions

| Function | Returns |
| --- | --- |
| `total_assets() -> i128` | `liquid + outstanding` |
| `liquid() -> i128` | the pool's token balance |
| `outstanding() -> i128` | principal currently lent to farmers |
| `total_shares() -> i128` | all shares in issue |
| `shares_of(funder: Address) -> i128` | one funder's shares |
| `token()`, `admin()`, `voucher() -> Option<Address>` | config |

## Share math

* First deposit: `shares = amount`.
* Later deposits: `shares = amount × total_shares / total_assets`, rounded down. If this
  rounds to 0, the call fails with `ZeroShares` and no tokens move.
* Withdraw: `amount = shares × total_assets / total_shares`, rounded down, and limited by
  `liquid`. Money that is lent out can't be withdrawn until it is repaid.

## Events

`deposited(funder) {amount, shares}`, `withdrawn(funder) {amount, shares}`,
`disbursed(dealer) {amount}`, `repaid {principal, interest}`, `loss_recorded {principal}`.
