# Environment variables

## App (`apps/web/.env.local`)

These are all public build-time values. The app holds no secrets.

| Variable | Testnet value | Purpose |
| --- | --- | --- |
| `NEXT_PUBLIC_NETWORK` | `testnet` | label and safety checks |
| `NEXT_PUBLIC_RPC_URL` | `https://soroban-testnet.stellar.org` | Soroban RPC |
| `NEXT_PUBLIC_NETWORK_PASSPHRASE` | `Test SDF Network ; September 2015` | signing |
| `NEXT_PUBLIC_TOKEN_CONTRACT_ID` | `CDRWWVKU…BZZ2` | TUSDC Stellar Asset Contract |
| `NEXT_PUBLIC_TOKEN_ASSET` | `TUSDC:GD7ZCFI3…VGBV` | classic asset for trustlines |
| `NEXT_PUBLIC_CREDIT_POOL_ID` | `CDVDQHT6…GXOLC` | |
| `NEXT_PUBLIC_INPUT_VOUCHER_ID` | `CBQLEXWS…36SMR` | |
| `NEXT_PUBLIC_HARVEST_SETTLEMENT_ID` | `CB4RRVJM…6JTFD` | |
| `NEXT_PUBLIC_READONLY_SOURCE` | any funded `G…` | source account for read-only simulations |
| `NEXT_PUBLIC_INDEXER_URL` | empty or the indexer URL | history, stats and `/demo` onboarding |
| `NEXT_PUBLIC_EXPLORER_URL` | `https://stellar.expert/explorer/testnet` | transaction links |
| `NEXT_PUBLIC_DEMO_DEALER` | `GANPQ7OQ…VHUI` | pre-filled dealer for the walkthrough |
| `NEXT_PUBLIC_BASE_PATH` | `/tillcredit-app` on GitHub Pages | sub-path hosting |

Full values are in [`.env.example`](https://github.com/Tillcredit/tillcredit-app/blob/main/apps/web/.env.example).
`src/lib/env.ts` validates every value with zod at startup.

## Indexer (`.env`)

| Variable | Required | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | yes | Postgres connection string |
| `RPC_URL` | yes | Soroban RPC |
| `NETWORK_PASSPHRASE` | yes | network |
| `CREDIT_POOL_ID`, `INPUT_VOUCHER_ID`, `HARVEST_SETTLEMENT_ID` | yes | contracts to follow (`C…` only) |
| `CORS_ORIGINS` | yes | comma-separated allowed browser origins |
| `START_LEDGER` | first run | ledger to start from on an empty database; must be within RPC retention |
| `PORT` | no, default `8080` | HTTP port |
| `POLL_INTERVAL` | no, default `5s` | minimum `1s` |
| `DEMO_ENABLED` | no | `true` enables `POST /v1/demo/onboard`; refused on the public network |
| `DEMO_ISSUER_SECRET` | with demo | TUSDC issuer key (secret; set it in the host's dashboard) |
| `DEMO_ADMIN_SECRET` | with demo | contract admin key used for `open_credit` (secret) |
| `TOKEN_ASSET` | with demo | `CODE:ISSUER`; the issuer must match `DEMO_ISSUER_SECRET` |

Startup fails, listing every invalid value, before any work begins.
