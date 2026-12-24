# Testnet deployment (v0.2.0)

Network: Stellar **testnet** (`Test SDF Network ; September 2015`). Deployed at ledger
6,418,828 on 24 December 2026.

## Contracts

| Contract | ID | WASM SHA-256 |
| --- | --- | --- |
| credit-pool | [`CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2`](https://stellar.expert/explorer/testnet/contract/CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2) | `2b4f9298…f604f5` |
| input-voucher | [`CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX`](https://stellar.expert/explorer/testnet/contract/CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX) | `a644b6bb…5dcc3` |
| harvest-settlement | [`CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU`](https://stellar.expert/explorer/testnet/contract/CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU) | `7b00f026…8b5b96` |
| TUSDC (Stellar Asset Contract) | [`CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2`](https://stellar.expert/explorer/testnet/contract/CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2) | built-in |

To verify a deployment, fetch the deployed code and hash it. The hashes match a
`stellar contract build` of the `v0.2.0` tag:

```bash
stellar contract fetch --id CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2 --network testnet -o pool.wasm
sha256sum pool.wasm   # 2b4f9298f6a21f01073d69c7d1306388fc75736b8698df475849da233ef604f5
```

## A full season on testnet

`scripts/smoke-testnet.sh` ran this against the contracts above and checked every number. Farmer
B had no trustline, which in v0.1.0 would have locked the whole lot.

| Step | Transaction |
| --- | --- |
| Farmer A gets a 300 TUSDC line at 8% | [`c840c213…`](https://stellar.expert/explorer/testnet/tx/c840c2131e986b44ae2a0bf965fe1e7d78b536311ea4d7c830ad425103763ac8) |
| A spends 250 at the dealer and owes 270 | [`5e87ce55…`](https://stellar.expert/explorer/testnet/tx/5e87ce55df34d2f6489681037639fbd3f2ff5878115506294eae376399bf4366) |
| 70 is repaid early from a wallet | [`794073c5…`](https://stellar.expert/explorer/testnet/tx/794073c569d7e874cc84c3da4a3585870d8305ed44bed3b1bc64d7056c653767) |
| The buyer pays 450 for 1,000 kg | [`aa8ebf74…`](https://stellar.expert/explorer/testnet/tx/aa8ebf7408badd7b2b85f584d8bd12834d6a758c95b82aa6f31da6bb8a1166bb) |
| `distribute`: pool gets 200, A gets 196.90, B's 44.10 is held | [`bc2e6445…`](https://stellar.expert/explorer/testnet/tx/bc2e6445a820a89134ff3ff7daef0294f272ca50abefde967a8741405d58efc1) |
| B opens a trustline and the 44.10 is claimed | [`8e261870…`](https://stellar.expert/explorer/testnet/tx/8e261870d27bb491c1e8bd9867b710b0f5f78f460d0a295d8b31a4719cd08f14) |

## Hosted services

| Service | URL |
| --- | --- |
| Web app (GitHub Pages) | [https://tillcredit.github.io/tillcredit-app/](https://tillcredit.github.io/tillcredit-app/) |
| Indexer API (Render, free plan) | [https://tillcredit-indexer.onrender.com/v1/health](https://tillcredit-indexer.onrender.com/v1/health) |
| Docs (GitHub Pages) | [https://tillcredit.github.io/tillcredit-contracts/](https://tillcredit.github.io/tillcredit-contracts/) |
| Docs (Vercel) | [https://tillcredit-docs.vercel.app/](https://tillcredit-docs.vercel.app/) |

## Accounts

| Role | Address |
| --- | --- |
| Admin (coop operator) | [`GDG5MYHEHIRESWTR7L2QOL2ZH3KA2CB2PWAZGA3ZNN67SLN2JIRUKRSR`](https://stellar.expert/explorer/testnet/account/GDG5MYHEHIRESWTR7L2QOL2ZH3KA2CB2PWAZGA3ZNN67SLN2JIRUKRSR) |
| Co-op treasury | [`GDHBZVVCP2PVH5VKLNWZRXTRNVDMQEYGOEZZVRIV3DBR373U3G6RGDBN`](https://stellar.expert/explorer/testnet/account/GDHBZVVCP2PVH5VKLNWZRXTRNVDMQEYGOEZZVRIV3DBR373U3G6RGDBN) |
| Demo agro-dealer | [`GANPQ7OQI7GSE7R4BVXZU5O76ZBHMRKWXHKYCTP26ITTI75ABSRJVHUI`](https://stellar.expert/explorer/testnet/account/GANPQ7OQI7GSE7R4BVXZU5O76ZBHMRKWXHKYCTP26ITTI75ABSRJVHUI) |
| TUSDC issuer | [`GD7ZCFI3RSQMW7UNFK7SZ25QGGJ2JXTOA3DPBSOSV5AHVHYAMZO5VGBV`](https://stellar.expert/explorer/testnet/account/GD7ZCFI3RSQMW7UNFK7SZ25QGGJ2JXTOA3DPBSOSV5AHVHYAMZO5VGBV) |

## Configuration

* Co-op levy: 200 bps (2%)
* Seed liquidity: 100 TUSDC from the admin (first deposit) plus 10,000 TUSDC from the demo funder
* Demo credit lines: 300 TUSDC limit, 800 bps fee, 120 days

## Previous deployment (v0.1.0, replaced)

v0.1.0 had no upgrade path, so v0.2.0 is a new deployment. The old contracts still exist but
the app and indexer no longer use them.

| Contract | ID |
| --- | --- |
| credit-pool | `CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC` |
| input-voucher | `CBQLEXWSR7TIDWC223266VFYLCJZ5F2CN4DLYGZ6BPZ3N2XTHVZ36SMR` |
| harvest-settlement | `CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD` |

Testnet is reset from time to time. If that happens, the contracts are redeployed and this
page is updated.
