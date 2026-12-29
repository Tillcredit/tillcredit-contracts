# SDK reference

`@tillcredit/sdk` lives in `tillcredit-app/packages/sdk`. Each call simulates first. Writes
then assemble the transaction, ask the `Signer` to sign, submit, and poll until the result
is final.

## Setup

```ts
import { TillCredit, TESTNET, type Signer } from "@tillcredit/sdk";
import { signTransaction } from "@stellar/freighter-api";

const tc = new TillCredit(TESTNET, "https://<indexer-host>"); // indexer URL is optional

// Any wallet works if it can sign a base64 transaction envelope.
const signer: Signer = {
  address: farmerAddress,
  async signTransaction(xdr, networkPassphrase) {
    const res = await signTransaction(xdr, { networkPassphrase, address: farmerAddress });
    if (res.error) throw new Error(res.error.message);
    return res.signedTxXdr;
  },
};
```

`NetworkConfig` holds `rpcUrl`, `networkPassphrase`, `readOnlySource`, `contracts` (`token`,
`creditPool`, `inputVoucher`, `harvestSettlement`), `tokenAsset` and the explorer URL.

## Amounts

Amounts are `bigint` base units with 7 decimals.

```ts
import { toUnits, fromUnits, applyBps } from "@tillcredit/sdk";
toUnits("250");             // 2_500_000_000n
fromUnits(1_269_000_000n);  // "126.90"
applyBps(toUnits("250"), 800); // 200_000_000n (the 8% fee)
```

## Methods

Each write returns `TxResult<T> = { hash, value }`.

| Client | Reads | Writes |
| --- | --- | --- |
| `tc.pool` | `totalAssets()`, `liquid()`, `available()`, `withdrawalQueue()`, `waiting(queue)`, `outstanding()`, `totalShares()`, `sharesOf(funder)`, `stats()`, `valueOf(shares)` | `deposit(signer, amount)`, `withdraw(signer, shares)`, `requestWithdrawal(signer, shares)`, `cancelWithdrawal(signer, id)`, `processWithdrawals(signer, max = 10)` |
| `tc.voucher` | `admin()`, `operator()`, `isDealer(dealer)`, `debtOf(farmer)`, `creditLine(farmer)` | `approveDealer(admin, dealer)`, `revokeDealer(admin, dealer)`, `openCredit(admin, farmer, limit, interestBps, expiresAt)`, `redeem(farmer, dealer, amount, invoice)`, `writeOff(admin, farmer)`, `setOperator(admin, operator)` |
| `tc.settlement` | `lot(id)`, `deliveries(id)`, `held(account)`, `levyBps()`, `admin()`, `operator()`, `lotsFromChain(max)` | `createLot(admin, buyer, crop, pricePerKg)`, `recordDelivery(admin, lotId, farmer, kg)`, `cancelLot(admin, lotId)`, `payLot(buyer, lotId, expectedTotal)`, `claim(signer, account)`, `distribute(signer, lotId, max = 10)`, `setOperator(admin, operator)` |
| `tc.indexer` | `health()`, `stats()`, `daily({from, to})`, `activity(limit)`, `farmer(a)`, `dealers()`, `dealerRedemptions(a)`, `funder(a)`, `lots({buyer, status})`, `lot(id)` | `onboard(address)` |

The queue and operator methods need contracts v0.3.0. On v0.2.0, `withdrawalQueue()` returns `null`,
`available()` equals `liquid()`, and `operator()` returns the admin.

Token helpers: `balanceOf(cfg, owner)`, `hasTrustline(cfg, account)`,
`addTrustline(cfg, signer)`, `accountExists(cfg, account)`.

## Example: a farmer buys fertilizer

```ts
import { invoiceHash, toUnits, fromUnits } from "@tillcredit/sdk";

const line = await tc.voucher.creditLine(signer.address);
if (!line) throw new Error("No credit line yet");

const { hash } = await tc.voucher.redeem(
  signer,
  dealerAddress,
  toUnits("250"),
  await invoiceHash("INV-0042"),
);
console.log("paid dealer", hash, "now owe", fromUnits(await tc.voucher.debtOf(signer.address)));
```

## Example: settle a paid lot

```ts
let left = 1;
while (left > 0) {
  const r = await tc.settlement.distribute(signer, lotId); // 10 farmers per call
  left = r.value ?? 0;
}
```

## Errors

```ts
import { ContractError } from "@tillcredit/sdk";
try {
  await tc.pool.withdraw(signer, shares);
} catch (e) {
  if (e instanceof ContractError && e.contract === "creditPool" && e.code === 5) {
    // "The pool does not have enough free funds right now. Some money is lent out until harvest."
  }
}
```
