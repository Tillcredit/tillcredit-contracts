# Local setup

TillCredit is three repos. You can run any one of them against the live testnet contracts.

## Requirements

| Tool | Version | Needed for |
| --- | --- | --- |
| Rust | 1.99.1 (pinned) | contracts |
| stellar-cli | 30.x | building wasm, deploying |
| Node.js | 24+ | app |
| pnpm | 12 | app |
| Go | 1.26 | indexer |
| PostgreSQL | 15+ | indexer |

## Contracts

```bash
git clone https://github.com/Tillcredit/tillcredit-contracts
cd tillcredit-contracts
cargo test                      # 43 tests
stellar contract build          # target/wasm32v1-none/release/*.wasm
./scripts/deploy-testnet.sh     # optional: your own deployment
```

The deploy script creates `tc-*` identities funded by friendbot, issues a TUSDC test asset
and its Stellar Asset Contract, deploys and wires the three contracts, seeds the pool with
10,100 TUSDC, approves a demo dealer, and prints every id.

soroban-sdk 30 builds contract wasm only through `stellar contract build`. A plain
`cargo build --target wasm32v1-none` stops with an error that asks for the CLI.

## App

```bash
git clone https://github.com/Tillcredit/tillcredit-app
cd tillcredit-app
pnpm install
cp apps/web/.env.example apps/web/.env.local
pnpm dev                        # http://localhost:3000
pnpm typecheck && pnpm lint && pnpm test
```

## Indexer

```bash
git clone https://github.com/Tillcredit/tillcredit-indexer
cd tillcredit-indexer
cp .env.example .env
createdb tillcredit
set -a; source .env; set +a
go run ./cmd/indexer            # migrates, ingests, serves :8080
```

Run the tests against a throwaway database, because the schema is dropped on each run:

```bash
createdb tillcredit_test
TEST_DATABASE_URL=postgres://localhost/tillcredit_test go test ./...
```

To connect the app to your local indexer, set `NEXT_PUBLIC_INDEXER_URL=http://localhost:8080`
and include `http://localhost:3000` in the indexer's `CORS_ORIGINS`.
