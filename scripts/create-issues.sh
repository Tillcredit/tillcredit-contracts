#!/usr/bin/env bash
# Creates every planned tillcredit-contracts issue, with labels, in one run.
# Usage: scripts/create-issues.sh            (needs `gh auth login` with repo scope)
#        DRY_RUN=1 scripts/create-issues.sh  (print issues without creating them)
#        REPO=you/fork scripts/create-issues.sh
# Safe to re-run: labels are upserted and issues with an existing title are skipped.
DEFAULT_REPO="Tillcredit/tillcredit-contracts"
# --- shared helpers (same in all three TillCredit repos) ---------------------------
set -euo pipefail
REPO="${REPO:-$DEFAULT_REPO}"
DRY_RUN="${DRY_RUN:-0}"
command -v gh >/dev/null || { echo "gh CLI is required" >&2; exit 1; }

label() { # name color description
  if [ "$DRY_RUN" = 1 ]; then echo "label: $1"; return; fi
  gh label create "$1" --repo "$REPO" --color "$2" --description "$3" --force >/dev/null
}

common_labels() {
  label "type: feature"       "1d76db" "New functionality"
  label "type: bug"           "d73a4a" "Something is wrong"
  label "type: test"          "0e8a16" "Tests and verification"
  label "type: docs"          "0075ca" "Documentation"
  label "type: chore"         "cfd3d7" "Tooling, CI, maintenance"
  label "complexity: low"     "c2e0c6" "A few hours; good for newcomers"
  label "complexity: medium"  "fbca04" "One to three days"
  label "complexity: high"    "b60205" "Multi-day; needs design discussion first"
  label "good first issue"    "7057ff" "Good for newcomers"
  label "help wanted"         "008672" "Extra attention is needed"
}

EXISTING=""
load_existing() {
  [ "$DRY_RUN" = 1 ] && return
  EXISTING="$(gh issue list --repo "$REPO" --state all --limit 500 --json title --jq '.[].title')"
}

# issue "title" "label,label" "summary" "criterion|criterion|…" "tech stack"
issue() {
  local title="$1" labels="$2" summary="$3" criteria="$4" stack="$5" body
  if grep -Fxq -- "$title" <<<"$EXISTING"; then echo "skip (exists): $title"; return; fi
  body="## Summary
$summary

## Acceptance Criteria
$(tr '|' '\n' <<<"$criteria" | sed 's/^/- [ ] /')

## Tech Stack
$stack"
  if [ "$DRY_RUN" = 1 ]; then printf '\n=== %s [%s]\n%s\n' "$title" "$labels" "$body"; return; fi
  gh issue create --repo "$REPO" --title "$title" --label "$labels" --body "$body" >/dev/null
  echo "created: $title"
}
# ----------------------------------------------------------------------------------

common_labels
label "credit-pool"         "5319e7" "contracts/credit-pool"
label "input-voucher"       "5319e7" "contracts/input-voucher"
label "harvest-settlement"  "5319e7" "contracts/harvest-settlement"
load_existing

RS="Rust 1.99, soroban-sdk 30.0.0, stellar-cli 30"

issue "feat(credit-pool): queue withdrawals when liquidity is lent out" \
  "type: feature,complexity: high,credit-pool,help wanted" \
  "\`withdraw\` fails with \`InsufficientLiquidity\` while principal is out with farmers. Funders should be able to queue a withdrawal that is filled first-in-first-out as repayments arrive in \`record_repayment\`." \
  "Spec section added to docs/SPEC.md before code|\`request_withdrawal(funder, shares)\` locks shares and emits \`withdrawal_queued\`|repayments fill the queue in order, bounded per call to stay under resource limits|queued shares cannot be transferred or withdrawn twice|tests for partial fills, cancellation and a queue longer than one batch" \
  "$RS"

issue "feat(credit-pool): add admin pause for deposits and disbursements" \
  "type: feature,complexity: medium,credit-pool" \
  "An emergency switch so the coop can stop new deposits and voucher disbursements while an incident is investigated. Withdrawals and repayments must keep working so that funds are never trapped." \
  "\`pause\`/\`unpause\` admin-only, emit \`paused\`/\`unpaused\`|\`deposit\` and \`disburse\` return a new \`Paused\` error code (appended, not renumbered)|\`withdraw\` and \`record_repayment\` unaffected|tests for every path and for non-admin callers" \
  "$RS"

issue "test(credit-pool): fuzz share and withdrawal math" \
  "type: test,complexity: high,credit-pool,help wanted" \
  "Share pricing floors in favour of the pool. Fuzz sequences of deposit, withdraw, disburse, repayment and loss to prove that no funder can extract more than their share and that the pool's totals always reconcile." \
  "cargo-fuzz or proptest harness under contracts/credit-pool|invariant: sum of withdrawable value ≤ liquid + outstanding|invariant: no deposit followed by an immediate withdraw returns more than was deposited|harness runs in CI for a bounded number of iterations" \
  "$RS, proptest or cargo-fuzz"

issue "feat(input-voucher): allow mid-season credit line top-up" \
  "type: feature,complexity: medium,input-voucher" \
  "Today \`open_credit\` refuses while a farmer still owes money (\`OutstandingDebt\`). Coops need to raise a limit mid-season after a good first harvest without closing the line." \
  "\`increase_limit(farmer, new_limit)\` admin-only and only upward|keeps drawn, interest and expiry unchanged|emits \`credit_increased\`|spec, tests and an indexer issue for the new event" \
  "$RS"

issue "feat(input-voucher): separate coop operator role from admin" \
  "type: feature,complexity: high,input-voucher,help wanted" \
  "One admin key currently approves dealers, opens lines and creates lots. Split it into an \`admin\` (who manages roles and wiring) and one or more \`operators\` (who run day-to-day credit), so a field officer's key cannot rewire contracts." \
  "design note in docs/SPEC.md covering both voucher and settlement|\`add_operator\`/\`remove_operator\` admin-only with events|day-to-day functions accept any operator|migration notes for the existing testnet deployment|tests for role checks" \
  "$RS"

issue "feat: two-step admin transfer on all contracts" \
  "type: feature,complexity: medium,credit-pool,input-voucher,harvest-settlement" \
  "There is no way to rotate the admin key today. Add propose/accept, so that a typo can't hand control to an address nobody holds." \
  "\`propose_admin(new)\` by the current admin and \`accept_admin()\` by the new one|pending proposal can be replaced or cancelled|events \`admin_proposed\` and \`admin_changed\`|same API and tests in all three contracts" \
  "$RS"

issue "feat: admin-gated contract upgrade" \
  "type: feature,complexity: medium,credit-pool,input-voucher,harvest-settlement" \
  "Add \`upgrade(wasm_hash)\` using \`update_current_contract_wasm\`, so that fixes can ship without migrating funds to new contract ids." \
  "admin-only \`upgrade\` in all three contracts, with an \`upgraded\` event|test that upgrades to a v2 test wasm and keeps storage|docs/SPEC.md documents the upgrade trust assumption" \
  "$RS"

issue "feat(harvest-settlement): accept partial lot payments" \
  "type: feature,complexity: high,harvest-settlement" \
  "Buyers often pay in tranches. Let \`pay_lot\` accept less than the full amount, and let \`distribute\` pay farmers pro rata on what has arrived, keeping the remainder claimable." \
  "design and worked example in docs/SPEC.md|lot tracks paid-so-far, with status changing to Paid only when complete|per-farmer payouts stay correct to the base unit across tranches|tests including rounding with 3 tranches and 200 farmers" \
  "$RS"

issue "feat(harvest-settlement): per-lot levy override" \
  "type: feature,complexity: low,harvest-settlement,good first issue" \
  "The levy is global (\`set_levy\`). Some buyers' contracts carry a different coop levy. Allow an optional levy at \`create_lot\`, capped like the global one (≤ 2000 bps)." \
  "\`create_lot\` takes an optional levy|validated against the existing cap and error code|lot stores its levy, and \`distribute\` uses it|tests for both default and override" \
  "$RS"

issue "chore(scripts): report worst-case distribute(10) resource use" \
  "type: chore,complexity: medium,harvest-settlement,help wanted" \
  "scripts/measure-settle.sh builds a lot where every farmer is in debt and simulates \`distribute\` with \`--cost\`. Finish it and record the CPU, memory and event bytes for a batch of 10 against testnet limits in docs/SPEC.md, so that MAX_BATCH is backed by measurements." \
  "script runs end to end on a fresh testnet deploy|table of instructions, memory, read/write bytes and event bytes for batches of 1, 5 and 10|MAX_BATCH adjusted if headroom is under 30%|results committed to docs/SPEC.md" \
  "$RS, bash"

issue "docs(spec): add sequence diagrams for redeem and settlement" \
  "type: docs,complexity: low,good first issue" \
  "Add Mermaid sequence diagrams to docs/SPEC.md for (1) redeem → disburse and (2) pay_lot → distribute → apply_repayment → record_repayment, showing auth and token transfers." \
  "two Mermaid diagrams that render on GitHub|every call matches a function in the spec tables|reviewed by a maintainer" \
  "Markdown, Mermaid"

echo "done: $REPO"
