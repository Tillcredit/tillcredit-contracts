# TillCredit

TillCredit gives smallholder farmers seed and fertilizer on credit, and collects the
repayment automatically when the harvest is sold.

It runs on Stellar as three Soroban smart contracts:

* **credit-pool** holds the funders' stablecoin and pays agro-dealers.
* **input-voucher** keeps each farmer's season credit line and records every purchase.
* **harvest-settlement** takes the buyer's single payment for a lot. For each farmer it
  takes the co-op levy and the farmer's debt, then sends the rest to the farmer's wallet.

A farmer never handles cash for inputs. A funder never chases individual repayments. Every
purchase, repayment and payout is a public, signed record.

**Status:** the contracts are live on Stellar **testnet** with a test token (TUSDC). They are
unaudited. [Try the app](https://tillcredit.github.io/tillcredit-app/).

| | Link |
| --- | --- |
| Live app | https://tillcredit.github.io/tillcredit-app/ |
| Contracts | https://github.com/Tillcredit/tillcredit-contracts |
| App and SDK | https://github.com/Tillcredit/tillcredit-app |
| Indexer | https://github.com/Tillcredit/tillcredit-indexer |
