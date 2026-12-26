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
| `request_withdrawal(funder: Address, shares: i128)` | funder | **Wait in line** on `/pool` | `u64` ticket id | `InvalidAmount`, `InsufficientShares`, `NothingToWithdraw` |
| `cancel_withdrawal(id: u64)` | the funder on the ticket | **Cancel** on `/pool` | `i128` shares returned | `TicketNotFound` |
| `process_withdrawals(max: u32)` | anyone | **Pay waiting funders** on `/pool` | `i128` shares still waiting | `InvalidAmount` |
| `disburse(dealer: Address, amount: i128)` | voucher contract | `input_voucher.redeem` | — | `VoucherNotSet`, `InvalidAmount`, `InsufficientLiquidity`, `Paused` |
| `record_repayment(principal: i128, interest: i128)` | voucher contract | `input_voucher.apply_repayment` or `repay` | — | `InvalidAmount`, `ExceedsOutstanding`, `RepaymentNotReceived` |
| `record_loss(principal: i128)` | voucher contract | `input_voucher.write_off` | — | `InvalidAmount`, `ExceedsOutstanding` |

## Read functions

| Function | Returns |
| --- | --- |
| `total_assets() -> i128` | `liquid + outstanding` |
| `liquid() -> i128` | tokens booked by the pool, including any owed to waiting funders |
| `available() -> i128` | what can be lent or withdrawn right now |
| `withdrawal_queue() -> Queue` | `head`, `tail` and total `shares` waiting |
| `withdrawal_ticket(id: u64) -> Option<Ticket>` | who is waiting, and for how many shares |
| `outstanding() -> i128` | principal currently lent to farmers |
| `total_shares() -> i128` | all shares in issue |
| `shares_of(funder: Address) -> i128` | one funder's shares, without the ones waiting in the queue |
| `token()`, `voucher() -> Option<Address>` | config |

The [admin controls](governance.md) (`admin`, `propose_admin`, `pause`, `schedule_upgrade` and the
others) are exported too.

## Share math

* First deposit: `shares = amount`.
* Later deposits: `shares = amount × total_shares / total_assets`, rounded down. If this
  rounds to 0, the call fails with `ZeroShares` and no tokens move.
* Withdraw: `amount = shares × total_assets / total_shares`, rounded down, and limited by
  `available`. For money that is lent out, join the queue.

* Only booked deposits and repayments count. Tokens sent straight to the contract change nothing,
  so nobody can inflate the share price to cheat the next funder.

## Withdrawal queue

Since v0.3.0. When the money is with farmers, a funder can lock shares in a first-in-first-out queue.

* Anyone can call `process_withdrawals` when repayments arrive. It pays up to 10 tickets per call,
  and pays the oldest one in part if there isn't enough.
* Money owed to the queue can't be lent again or taken by another withdrawal.
* Shares are priced when they are paid. Until then they earn interest and take losses like any other.
* If a funder's account can't receive the token, their shares are returned and the queue moves on.

## Events

`deposited(funder) {amount, shares}`, `withdrawn(funder) {amount, shares}`,
`disbursed(dealer) {amount}`, `repaid {principal, interest}`, `loss_recorded {principal}`,
`withdrawal_queued(id, funder) {shares}`, `withdrawal_filled(id, funder) {amount, shares, shares_left}`,
`withdrawal_returned(id, funder) {shares}`.
