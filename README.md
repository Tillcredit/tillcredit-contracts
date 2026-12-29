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
| [`governance`](crates/governance) | Library, not a contract. Pause, two-step admin transfer, 3-day timelocked upgrades, and a separate operator key for daily work. | No |
| [`credit-pool`](contracts/credit-pool) | Funder deposits and withdrawals as shares, with a first-in-first-out queue for money that is lent out. Pays dealers only when `input-voucher` asks. Tracks outstanding principal and losses. | Yes |
| [`input-voucher`](contracts/input-voucher) | Dealer allowlist. Per-farmer season credit lines (limit, flat interest in bps, expiry). Redemption, repayment from harvest or wallet (interest first), write-off, and a lifetime credit history per farmer. | No |
| [`harvest-settlement`](contracts/harvest-settlement) | Harvest lots with a buyer and a price per kg. Records deliveries. `pay_lot` once, then permissionless `distribute` in batches of 10: levy, then repayment, then payout. A payout that can't be delivered is held for that farmer. | Between `pay_lot` and the last `distribute`, plus held payouts |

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
cargo test                    # 77 tests, including randomised whole-protocol runs
stellar contract build        # wasm in target/wasm32v1-none/release/
cargo test -p harvest-settlement --test upgrade -- --ignored   # upgrades older testnet code to this build
./scripts/deploy-testnet.sh   # new identities, TUSDC test asset, deploy, wire, seed; prints ids
./scripts/smoke-testnet.sh    # one full season on testnet, checked to the last unit
```

`deploy-testnet.sh` creates a test classic asset (`TUSDC`) and its Stellar Asset Contract, so
nothing is ever presented as real USDC.

## How it is tested

- **Unit tests** cover every function, error code and authorisation check.
- **Randomised runs** (`contracts/harvest-settlement/src/test/invariants.rs`) play 1,440 random
  steps across all three contracts. After each step the books must equal the tokens: pool balance,
  total debt, funder shares, and money owed from paid lots.
- **Property tests** (`contracts/credit-pool/src/test/properties.rs`) try random deposits, loans,
  losses and queued withdrawals. No call except a recorded loss may lower the share price.
- **Upgrade tests** (`contracts/harvest-settlement/tests/upgrade.rs`) start a season on the exact
  v0.2.0 and v0.3.0 code that ran on testnet, upgrade it, and finish the season with every balance intact.
- **A live season** (`scripts/smoke-testnet.sh`) runs on testnet. The transactions are listed in
  [Testnet deployment](gitbook/deployments.md).

What changed in each version is in [CHANGELOG.md](CHANGELOG.md).

## Testnet deployment (v0.3.0)

These contracts were upgraded in place from v0.2.0 on 29 December 2026, after a 3-day public notice.
Every balance stayed the same. See [Testnet deployment](gitbook/deployments.md#upgrade-to-v030).

| Contract | ID |
| --- | --- |
| credit-pool | [`CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2`](https://stellar.expert/explorer/testnet/contract/CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2) |
| input-voucher | [`CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX`](https://stellar.expert/explorer/testnet/contract/CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX) |
| harvest-settlement | [`CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU`](https://stellar.expert/explorer/testnet/contract/CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU) |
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
