# Contributing to tillcredit-contracts

TillCredit has three repos: the contracts (this one),
[app](https://github.com/Tillcredit/tillcredit-app) and
[indexer](https://github.com/Tillcredit/tillcredit-indexer). [`docs/SPEC.md`](docs/SPEC.md) is the
source of truth. If code and spec disagree, fix one in the same PR.

## Finding work

- Open issues are labelled by contract (`credit-pool`, `input-voucher`, `harvest-settlement`)
  and by complexity (`complexity: low`, `complexity: medium` or `complexity: high`).
- Comment on the issue before you start. For a design change, open an issue first.

## Setup

```bash
rustup show                 # installs the toolchain pinned in rust-toolchain.toml
cargo test
stellar contract build      # stellar-cli v30+
```

## Rules

- **Before pushing:** run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test`. CI runs the same checks plus the wasm build.
- **Commits:** use [Conventional Commits](https://www.conventionalcommits.org/), with one logical
  change per commit, for example `feat(input-voucher): add credit line top-up`.
- **Errors:** every failure path returns a `#[contracterror]` code. No `panic!` or `unwrap`. The
  only `expect` allowed is on config the constructor always sets. Never renumber existing error codes, only append new ones.
- **Auth:** call `require_auth` before reading any state the call depends on, and test the
  unauthorised path.
- **Math:** use `i128` base units and bps `u32`, round down, and use checked arithmetic.
- **Events:** every state change emits a `#[contractevent]`. If you add or change an event,
  open a matching issue in the indexer repo.
- **Storage:** config goes in instance storage and per-user records in persistent storage.
  Extend the TTL on every touch.
- **Tests:** cover the happy path, every error code, auth, and the emitted events.

## Pull requests

Describe what changed and why, update `docs/SPEC.md`, and link the issue. `main` is
protected, so a PR needs green CI and one approval.
