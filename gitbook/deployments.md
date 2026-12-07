# Testnet deployment (v0.1.0)

Network: Stellar **testnet** (`Test SDF Network ; September 2015`). Deployed at ledger
6,128,699 on 7 December 2026.

## Contracts

| Contract | ID | WASM SHA-256 |
| --- | --- | --- |
| credit-pool | [`CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC`](https://stellar.expert/explorer/testnet/contract/CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC) | `41a7f969…866fdd` |
| input-voucher | [`CBQLEXWSR7TIDWC223266VFYLCJZ5F2CN4DLYGZ6BPZ3N2XTHVZ36SMR`](https://stellar.expert/explorer/testnet/contract/CBQLEXWSR7TIDWC223266VFYLCJZ5F2CN4DLYGZ6BPZ3N2XTHVZ36SMR) | `d743c5c6…ba6c35` |
| harvest-settlement | [`CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD`](https://stellar.expert/explorer/testnet/contract/CB4RRVJM5WMP5C2LYIZYPBDW6HV7UILMU4I2GGWMFBZJ6CJNXN26JTFD) | `5c8b31b0…84f589` |
| TUSDC (Stellar Asset Contract) | [`CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2`](https://stellar.expert/explorer/testnet/contract/CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2) | built-in |

To verify a deployment, fetch the deployed code and hash it. The hashes match a
`stellar contract build` of the `v0.1.0` tag:

```bash
stellar contract fetch --id CDVDQHT64F23WSYKJI5S5OAB23OF2N4DPMY4XR6ILZXZDNRLPETGXOLC --network testnet -o pool.wasm
sha256sum pool.wasm   # 41a7f969a506ecc28a9a55916635875fd48b4310edb213ccf5bcb00fd5866fdd
```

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

Testnet is reset from time to time. If that happens, the contracts are redeployed and this
page is updated.
