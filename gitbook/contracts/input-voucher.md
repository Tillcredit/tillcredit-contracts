# input-voucher

Keeps the dealer allowlist and each farmer's season credit line. It holds no funds.

Testnet: [`CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX`](https://stellar.expert/explorer/testnet/contract/CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX)

## Write functions

| Function | Who signs | Triggered by | Returns | Can fail with |
| --- | --- | --- | --- | --- |
| `__constructor(admin: Address, pool: Address)` | deployer | deployment | — | — |
| `set_settlement(settlement: Address)` | admin | deploy script, once | — | `SettlementAlreadySet` |
| `approve_dealer(dealer: Address)` | admin | **Approve** on `/coop` | — | — |
| `revoke_dealer(dealer: Address)` | admin | **Revoke** on `/coop` | — | — |
| `open_credit(farmer: Address, limit: i128, interest_bps: u32, expires_at: u64)` | admin | **Open credit line** on `/coop`, or the indexer's `/v1/demo/onboard` | — | `InvalidAmount`, `RateTooHigh`, `InvalidExpiry`, `OutstandingDebt`, `Paused` |
| `redeem(farmer: Address, dealer: Address, amount: i128, invoice: BytesN<32>)` | farmer | **Pay dealer from my credit** on `/farmer` | — | `InvalidAmount`, `DealerNotApproved`, `NoCreditLine`, `CreditExpired`, `LimitExceeded`, `Paused`, plus pool errors |
| `apply_repayment(farmer: Address, amount: i128) -> i128` | settlement contract | `harvest_settlement.distribute` | amount applied | `SettlementNotSet`, `InvalidAmount`, `NoCreditLine`, `RepaymentExceedsDebt` |
| `repay(payer: Address, farmer: Address, amount: i128) -> i128` | payer (the farmer or a helper) | **Repay from my wallet** on `/farmer` | debt left | `InvalidAmount`, `RepaymentExceedsDebt`, plus token errors |
| `write_off(farmer: Address) -> i128` | admin | **Write off** on `/coop` | principal written off | `NoCreditLine`, `InvalidAmount` (nothing owed) |

### What `redeem` does

1. Checks that the farmer signed, the dealer is approved, the line exists and hasn't
   expired, and `drawn + amount ≤ limit`.
2. Calls `credit_pool.disburse(dealer, amount)`, so the dealer receives the tokens.
3. Adds `amount` to principal and `amount × interest_bps / 10,000` to interest.
4. Emits `redeemed(farmer, dealer) {amount, fee, invoice}`.

`invoice` is a SHA-256 hash of the shop receipt. The app computes it from the receipt text,
so the receipt itself never goes on-chain.

## Read functions

| Function | Returns |
| --- | --- |
| `debt_of(farmer) -> i128` | `principal + interest`, or 0 if the farmer has no line |
| `credit_line(farmer) -> Option<CreditLine>` | `{limit, drawn, principal, interest, interest_bps, expires_at}` |
| `credit_record(farmer) -> CreditRecord` | lifetime history: `{lines_opened, debts_cleared, defaults, borrowed, repaid, written_off}` |
| `is_dealer(dealer) -> bool` | allowlist membership |
| `pool()`, `settlement() -> Option<Address>` | config |

The [admin controls](governance.md) (`admin`, `propose_admin`, `pause`, `schedule_upgrade` and the
others) are exported too.

## Credit history

`credit_line` covers the current season and is replaced by the next one. `credit_record` is never
reset. It gives a farmer something most have never had: a repayment history that any lender can
check. The app shows it at `/record?address=G…` without a wallet.
