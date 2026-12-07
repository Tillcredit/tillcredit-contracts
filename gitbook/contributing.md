# Contributing

TillCredit welcomes contributors. Work is tracked as GitHub issues in each repo. Each issue
has a Summary, Acceptance Criteria and a Tech Stack.

| Repo | Good starting points |
| --- | --- |
| [tillcredit-contracts](https://github.com/Tillcredit/tillcredit-contracts/issues) | per-lot levy override, sequence diagrams for the spec |
| [tillcredit-app](https://github.com/Tillcredit/tillcredit-app/issues) | settlement progress bar, Freighter network check, CSV export, accessibility audit |
| [tillcredit-indexer](https://github.com/Tillcredit/tillcredit-indexer/issues) | rate limit on demo onboarding, OpenAPI spec, golangci-lint |

Filter by `good first issue`, or by `complexity: low`, `complexity: medium` or `complexity: high`.

## How to contribute

1. Comment on the issue so that others know you're on it.
2. Fork the repo, then branch from `main` as `feat/…`, `fix/…` or `docs/…`.
3. Follow the repo's `CONTRIBUTING.md`. Each repo has rules for its stack: error codes in
   contracts, the SDK-only rule in the app, and migrations in the indexer.
4. Use [Conventional Commits](https://www.conventionalcommits.org/), with one logical change
   per commit.
5. Open a PR that links the issue. CI must pass, and a maintainer reviews.

## Changes that span repos

A new contract function or event affects all three repos. Open the contract issue first,
then link app and indexer issues to it with "Depends on". Ship in that order: contract, then
indexer, then app.

## Security

Report vulnerabilities privately through GitHub Security Advisories in the affected repo,
not in public issues.
