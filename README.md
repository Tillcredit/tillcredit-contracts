<p align="center"><img src=".github/assets/banner.svg" alt="TillCredit" width="100%"></p>

<p align="center">
  <a href="https://github.com/Tillcredit/tillcredit-contracts/actions/workflows/ci.yml"><img src="https://github.com/Tillcredit/tillcredit-contracts/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/soroban--sdk-30.0.0-7D00FF" alt="soroban-sdk 30">
  <img src="https://img.shields.io/badge/stellar-testnet-7D00FF?logo=stellar" alt="Stellar testnet">
  <img src="https://img.shields.io/badge/audit-unaudited-orange" alt="Unaudited">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License"></a>
</p>

# tillcredit-contracts

**TillCredit** gives smallholder farmers seed and fertilizer on credit, and the credit is
repaid automatically when they sell their harvest. These are its three Soroban smart
contracts on Stellar:

1. A funder puts stablecoin into a pool.
2. A cooperative opens a season credit line for each member farmer.
3. The farmer redeems inputs at an approved agro-dealer, and the dealer is paid from the pool.
4. At harvest, the buyer pays for the whole lot once.
5. The contract splits the money for every farmer: co-op levy, then the farmer's debt back to
   the pool, then the rest to the farmer's wallet.

| Repo | Role |
| --- | --- |
| **tillcredit-contracts** | Soroban contracts (this repo) |
| [tillcredit-app](https://github.com/Tillcredit/tillcredit-app) | Next.js app and TypeScript SDK · [live](https://tillcredit.github.io/tillcredit-app/) |
| [tillcredit-indexer](https://github.com/Tillcredit/tillcredit-indexer) | Go event indexer and REST API |

**Documentation:** [https://tillcredit.github.io/tillcredit-contracts/](https://tillcredit.github.io/tillcredit-contracts/)

## Contracts

| Contract | Does | Holds funds |
| --- | --- | --- |
| [`credit-pool`](contracts/credit-pool) | Funder deposits and withdrawals as shares. Pays dealers only when `input-voucher` asks. Tracks outstanding principal and losses. | Yes |
| [`input-voucher`](contracts/input-voucher) | Dealer allowlist. Per-farmer season credit lines (limit, flat interest in bps, expiry). Redemption, repayment (interest first), write-off. | No |
| [`harvest-settlement`](contracts/harvest-settlement) | Harvest lots with a buyer and a price per kg. Records deliveries. `pay_lot` once, then permissionless `distribute` in batches of 10: levy, then repayment, then payout. | Between `pay_lot` and the last `distribute` |

```
harvest-settlement ──► input-voucher ──► credit-pool ──► token (SAC)
        └────────────── transfers ───────────────────────────▲
```

Worked example from [the spec](docs/SPEC.md): a farmer delivers 900 kg at 0.45 per kg, so the
gross is 405.00. The 2% levy is 8.10. The farmer owes 270.00 (250 principal plus 8% interest),
which goes back to the pool. The farmer receives the remaining **126.90** in their wallet.

Settlement is split into `pay_lot` plus batched `distribute` calls because of a real network
limit. Each indebted farmer emits about 1.1 KB of events, and Soroban caps events at 16 KB per
transaction, so a 200-farmer lot can't settle in one call. Read
[docs/SPEC.md](docs/SPEC.md) for every function, error code, event and trust assumption.

## Quick start

Requirements: Rust 1.99.1 (pinned in `rust-toolchain.toml`) and
[stellar-cli](https://github.com/stellar/stellar-cli) v30.

```bash
git clone https://github.com/Tillcredit/tillcredit-contracts
cd tillcredit-contracts
cargo test                    # 43 unit and integration tests
stellar contract build        # wasm in target/wasm32v1-none/release/
./scripts/deploy-testnet.sh   # new identities, TUSDC test asset, deploy, wire, seed; prints ids
```

`deploy-testnet.sh` creates a test classic asset (`TUSDC`) and its Stellar Asset Contract, so
nothing is ever presented as real USDC.

## Testnet deployment (v0.1.0)

| Contract | ID |
| --- | --- |
| credit-pool | [`CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC`](https://stellar.expert/explorer/testnet/contract/CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC) |
| input-voucher | [`CBQLEXWSR7TIDWC223266VFYLCJZ5F2CN4DLYGZ6BPZ3N2XTHVZ36SMR`](https://stellar.expert/explorer/testnet/contract/CBQLEXWSR7TIDWC223266VFYLCJZ5F2CN4DLYGZ6BPZ3N2XTHVZ36SMR) |
| harvest-settlement | [`CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD`](https://stellar.expert/explorer/testnet/contract/CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD) |
| TUSDC (SAC) | [`CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2`](https://stellar.expert/explorer/testnet/contract/CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2) |

## Documentation

The docs live in [`gitbook/`](gitbook) and are published to
[https://tillcredit.github.io/tillcredit-contracts/](https://tillcredit.github.io/tillcredit-contracts/) on every push to `main`. To preview them locally:

```bash
pip install mkdocs==1.6.1 mkdocs-material==9.7.7
mkdocs serve
```

A copy is also hosted on Vercel at [https://tillcredit-docs.vercel.app/](https://tillcredit-docs.vercel.app/).
Redeploy it with `scripts/deploy-docs-vercel.sh`.

## Security

The contracts are **unaudited**. Use them on testnet only. See [SECURITY.md](SECURITY.md) for
responsible disclosure and the trust assumptions (the admin is the coop operator).

## Contributing

Pick an issue labelled `good first issue` or `help wanted`, and read
[CONTRIBUTING.md](CONTRIBUTING.md). Every new function needs a spec entry, an error code
where it fails, an event, and tests.

## Maintainers

| Name | GitHub | Contact |
| --- | --- | --- |
| oluwa1to9-web | [@oluwa1to9-web](https://github.com/oluwa1to9-web) | [Open an issue](https://github.com/Tillcredit/tillcredit-contracts/issues) |

## Contributors

<a href="https://github.com/Tillcredit/tillcredit-contracts/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=Tillcredit/tillcredit-contracts" alt="Contributors">
</a>

## License

[Apache-2.0](LICENSE)
