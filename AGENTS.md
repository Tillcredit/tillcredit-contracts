# Notes for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first; its rules apply to everyone. [`docs/SPEC.md`](docs/SPEC.md)
is the source of truth for behaviour.

- Layout: `contracts/{credit-pool,input-voucher,harvest-settlement}`, shared admin controls in
  `crates/governance`, docs in `gitbook/` (keep `mkdocs.yml` and `gitbook/SUMMARY.md` in step).
- Contracts are upgraded in place. Never change the fields of a stored struct or reorder storage keys. Add
  new keys whose absence means "off", and extend `tests/upgrade.rs`.
- `distribute` runs close to the 16 KB event limit. Run `tests/limits.rs` after touching anything it calls.
- `stellar contract build` must run before the `--ignored` tests.
- Every event change needs a matching change in tillcredit-indexer, deployed first.
- The person who opens the pull request must understand and have tested every line in it.
