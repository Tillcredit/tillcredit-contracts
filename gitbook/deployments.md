# Testnet deployment (v0.3.0)

Network: Stellar **testnet** (`Test SDF Network ; September 2015`). Deployed at ledger
6,418,828 on 24 December 2026 as v0.2.0, and upgraded in place to v0.3.0 at ledger 6,502,976 on
29 December 2026.

## Contracts

| Contract | ID | WASM SHA-256 |
| --- | --- | --- |
| credit-pool | [`CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2`](https://stellar.expert/explorer/testnet/contract/CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2) | `3364235d…bbc6a9` |
| input-voucher | [`CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX`](https://stellar.expert/explorer/testnet/contract/CDBV2FAZEBXJ3OCKW2VAO42NP3CBTYWIUI4P4OIHE2VUJCCX63IDCBCX) | `673ebfe0…1c9434` |
| harvest-settlement | [`CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU`](https://stellar.expert/explorer/testnet/contract/CBQXI6FE3WRO4IRSWWRPPNGCT3QOFQGBDX7G4QPA44FYTHCMCYOBNIOU) | `538a8e87…af15fa` |
| TUSDC (Stellar Asset Contract) | [`CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2`](https://stellar.expert/explorer/testnet/contract/CDRWWVKUDTJXYFRDQJLV7P5FRZXHZ2C73FJPG7RDRBCY5MBEIUK4BZZ2) | built-in |

To verify a deployment, fetch the deployed code and hash it. The hashes match a
`stellar contract build` of the `v0.3.0` tag:

```bash
stellar contract fetch --id CCG2N6DMY2VBSOHWXS3NBU7LGRVSR4GDZWD4O3DWMET3NYJYA4KV6XE2 --network testnet -o pool.wasm
sha256sum pool.wasm   # 3364235df7854cc0dead3d053f1dc23e867da242a70445768b28560a38bbc6a9
```

## A full season on v0.3.0

`scripts/smoke-testnet.sh` ran this right after the upgrade, as lot 3, and checked every number:

| Step | Transaction |
| --- | --- |
| Farmer A gets a 300 TUSDC line at 8% | [`5d2c4272…`](https://stellar.expert/explorer/testnet/tx/5d2c4272967db7b4be81b78dcc261cdbaf29f2c1805cef9cac519458025f64c6) |
| A spends 250 at the dealer and owes 270 | [`ef989842…`](https://stellar.expert/explorer/testnet/tx/ef989842cd23af89d6286f548d39153f74afb8929a97f83761f7d0da58413320) |
| 70 is repaid early from a wallet | [`142a0785…`](https://stellar.expert/explorer/testnet/tx/142a0785d1948da83ff279bd050740f6108ab66dc4646ef51a703bf131ad153d) |
| The buyer pays 450 for 1,000 kg | [`f4c8c4d2…`](https://stellar.expert/explorer/testnet/tx/f4c8c4d2a4071edb6bf13c64abba1d92a4dcda24a7ef4a76512789d8016f7b70) |
| `distribute`: pool gets 200, A gets 196.90, B's 44.10 is held | [`90367a84…`](https://stellar.expert/explorer/testnet/tx/90367a84a2f12cd98662acc6c29278f75786cb595f1be9aa17f77278ccf3a6ee) |
| B opens a trustline and the 44.10 is claimed | [`86f2ef26…`](https://stellar.expert/explorer/testnet/tx/86f2ef26e65ae60ac8e28bfe5d18f8847a48350248819c27572298d62de41cd9) |

## The same season on v0.2.0

The script first ran on 24 December, before the upgrade. Farmer
B had no trustline, which in v0.1.0 would have locked the whole lot.

| Step | Transaction |
| --- | --- |
| Farmer A gets a 300 TUSDC line at 8% | [`c840c213…`](https://stellar.expert/explorer/testnet/tx/c840c2131e986b44ae2a0bf965fe1e7d78b536311ea4d7c830ad425103763ac8) |
| A spends 250 at the dealer and owes 270 | [`5e87ce55…`](https://stellar.expert/explorer/testnet/tx/5e87ce55df34d2f6489681037639fbd3f2ff5878115506294eae376399bf4366) |
| 70 is repaid early from a wallet | [`794073c5…`](https://stellar.expert/explorer/testnet/tx/794073c569d7e874cc84c3da4a3585870d8305ed44bed3b1bc64d7056c653767) |
| The buyer pays 450 for 1,000 kg | [`aa8ebf74…`](https://stellar.expert/explorer/testnet/tx/aa8ebf7408badd7b2b85f584d8bd12834d6a758c95b82aa6f31da6bb8a1166bb) |
| `distribute`: pool gets 200, A gets 196.90, B's 44.10 is held | [`bc2e6445…`](https://stellar.expert/explorer/testnet/tx/bc2e6445a820a89134ff3ff7daef0294f272ca50abefde967a8741405d58efc1) |
| B opens a trustline and the 44.10 is claimed | [`8e261870…`](https://stellar.expert/explorer/testnet/tx/8e261870d27bb491c1e8bd9867b710b0f5f78f460d0a295d8b31a4719cd08f14) |

## Upgrade to v0.3.0

The upgrade was announced on-chain on 26 December 2026. The contracts would not run it before
29 December 2026, 09:36 UTC. It was applied that day at 10:02 UTC:

| Contract | Announced and now running WASM SHA-256 | Upgrade |
| --- | --- | --- |
| credit-pool | `3364235df7854cc0dead3d053f1dc23e867da242a70445768b28560a38bbc6a9` | [`1cb1c0b8…`](https://stellar.expert/explorer/testnet/tx/1cb1c0b835c148d301f3831e6f36af74e8e752101ee24273c578f5328e80e035) |
| input-voucher | `673ebfe0c101dad646d3f425da61c47d5cde8f058744b7b52670b3a9261c9434` | [`cb4efe9c…`](https://stellar.expert/explorer/testnet/tx/cb4efe9c68f62489babc35e250f6e10a94c4bb001c1baa4a67c1cb68f77eb332) |
| harvest-settlement | `538a8e87f1be73cdd0c9195135d5d85b4a34b013d950d9472d741702ccaf15fa` | [`4e88b865…`](https://stellar.expert/explorer/testnet/tx/4e88b86532799f2a6ac66258b8bb6ecd3c2506276dcb4df907e0468824e7eb2f) |

Pool balances, funder shares, roles, lots and deliveries were read from the contracts just before and
just after. They were identical.

Anyone can check it: `stellar contract build` gives the same hashes, and so does the `wasm` job in CI.
`stellar contract fetch` returns the running code.

v0.3.0 was first run on a separate throwaway deployment, where `scripts/smoke-queue.sh` checked every
number:

| Step | Transaction |
| --- | --- |
| The admin names a field operator | [`b367e884…`](https://stellar.expert/explorer/testnet/tx/b367e8845b97d405464e5300a3792858de9aba9a50b915311bb6a499766cd6ce) |
| The operator, not the admin, opens a 400 TUSDC line at 10% | [`92b813c9…`](https://stellar.expert/explorer/testnet/tx/92b813c954a428db9c1ce13de11aab17a4cb8da6869817753d50d67368dbb334) |
| The farmer spends 300 at the dealer | [`c979b76d…`](https://stellar.expert/explorer/testnet/tx/c979b76da76ab0b79388e375f9faae49208f53e9a6eb9c3033e665d2bd3ad120) |
| A funder with 10,000 shares joins the queue; new loans are now refused | [`12563b0b…`](https://stellar.expert/explorer/testnet/tx/12563b0b70734b5388735fcd1ec86d7379c308afca714fe7cd685af99434bbbb) |
| They are paid the 9,800 that is free | [`36a66373…`](https://stellar.expert/explorer/testnet/tx/36a6637390f1268c4bbd25dff7a1f8a8ff593129362246aa3344692eb1b83a82) |
| 300 is repaid: 30 interest and 270 principal | [`4fdacece…`](https://stellar.expert/explorer/testnet/tx/4fdacece9f44b53040ded67cb587b9cf9944c3e0d4c283ff2dd4f16403995e2d) |
| They are paid the rest, 10,020 in total | [`db4ed0a2…`](https://stellar.expert/explorer/testnet/tx/db4ed0a2da73612eb60a53d1834650f8c0c9da94a60592fb07f46e2b6cc48abd) |

Throwaway contracts: credit-pool [`CAFVRQKKVUGVG5F7UIKEN4LZLQPN3T5DR5Z7A32DCAV2VDB236363WQI`](https://stellar.expert/explorer/testnet/contract/CAFVRQKKVUGVG5F7UIKEN4LZLQPN3T5DR5Z7A32DCAV2VDB236363WQI), input-voucher
[`CBXWOYDXPJ66F3767A4E2RLOPHR2TZJK3EWZRHM4FRBRE4XJY2GUEVBN`](https://stellar.expert/explorer/testnet/contract/CBXWOYDXPJ66F3767A4E2RLOPHR2TZJK3EWZRHM4FRBRE4XJY2GUEVBN), harvest-settlement [`CBZA4GPD3JEZUK5GCDE7LEX33T53QJDMMMMYXE2L6UJPYIKJNYNZQXTS`](https://stellar.expert/explorer/testnet/contract/CBZA4GPD3JEZUK5GCDE7LEX33T53QJDMMMMYXE2L6UJPYIKJNYNZQXTS).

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

## v0.4.0 trial (not on the public deployment yet)

The public contracts above still run v0.3.0, so they have no guardian, caps or reserve. v0.4.0 was tried on a
throwaway deployment on 29 December 2026, with `scripts/smoke-safeguards.sh` playing a dishonest admin
([pool](https://stellar.expert/explorer/testnet/contract/CDYP3BFM6URAB7QIJZYPTMNFTZZ5Q3T3IQGRFSG4GJHUMIWSN222YXKF),
[voucher](https://stellar.expert/explorer/testnet/contract/CA55DWSJG7IGZ2GVQJ2D6ZURGL53ZCKNF4GZ44T4EYZCAARS5IDNS3YN),
[settlement](https://stellar.expert/explorer/testnet/contract/CDX7UVO4RETJE4H7HVQE2CFBNE5EZJHT7DQSVMQV5VA65I7AX73PRQ7C)).

| Step | Transaction |
| --- | --- |
| The guardian accepts the role | [`973ddc8a…`](https://stellar.expert/explorer/testnet/tx/973ddc8a881154c76ccb13399b0a5dd689feed035d04a23ee058c152c9a713ff) |
| The admin proposes their own shop, which stays blocked | [`9fa1f6bf…`](https://stellar.expert/explorer/testnet/tx/9fa1f6bfb92b5bd85b55de4120c394b2e4fcafd7622400d52f2d3cae24d03d2b) |
| The co-op puts its own money in reserve | [`834c7d9b…`](https://stellar.expert/explorer/testnet/tx/834c7d9b7f48aa11cc6ef4ab27c69854f72fc59a15d459ec8d36e3c247048331) |
| A farmer disputes a recorded weight of 800 kg | [`273e2ca7…`](https://stellar.expert/explorer/testnet/tx/273e2ca7658164984f4340718b325cbf71a4067665fcdcb884023e1cce66d024) |
| The co-op corrects it to 900 kg | [`3c451b4d…`](https://stellar.expert/explorer/testnet/tx/3c451b4d377d8b226a67c81e1fc2d412636289d1691222871e7c18d90bd62d69) |
| The lot settles on the corrected weight | [`dd7fc770…`](https://stellar.expert/explorer/testnet/tx/dd7fc7701be3173cc4fec7da2331dc971ecc8aae78d2d0931aba842c37c7e257) |

Six other attempts were refused in simulation, so they left no transaction: a line over the cap, spending at
the unconfirmed shop, lending without a reserve, passing the dealer cap, taking the reserve back while money
is lent, and writing off a debt before it is due.

## Upgrade to v0.4.0 (announced)

Announced on-chain on 29 December 2026. The contracts will not run it before 1 January 2027, 11:13 UTC. Until
then, anyone can build commit `346665a` and compare the hashes, and funders can withdraw free funds.

| Contract | Announced WASM SHA-256 | Announcement |
| --- | --- | --- |
| credit-pool | `ed6d2674e9e9e39607d18e16f7f63b92e28b81dbb41172b37b31c3cbbc4ad381` | [`fbf99cc5…`](https://stellar.expert/explorer/testnet/tx/fbf99cc52bf0d43b390392010efba1be52ef7621b8c4f80950be58dfe9fb5b14) |
| input-voucher | `cbc742578980f06d1b04dd9e72a1a0f75c52cfd910900f6503c08b3d5683acfd` | [`ec84c4e8…`](https://stellar.expert/explorer/testnet/tx/ec84c4e8b394fc12ee10fe890f7e38c4b5d51faad47ada70644dc20f8631d838) |
| harvest-settlement | `08ee5cf3e1da285478cbc6c732ae2130c1aae6ff257b1653f82ae2f8cf828302` | [`396abfae…`](https://stellar.expert/explorer/testnet/tx/396abfaeef9dd2f375d11d6bc21fc5820a6457e502842f81ac523d98815f25d4) |
