#!/usr/bin/env bash
# Shows the v0.3.0 features on testnet and checks the numbers:
#   operator lends → funder queues to leave → partly paid → new loan refused → harvest-time
#   repayment → funder paid in full with interest.
#
# It empties the pool, so run it on a throwaway deployment, never the public one:
#   PREFIX=tcstage ./scripts/deploy-testnet.sh && PREFIX=tcstage ./scripts/smoke-queue.sh
set -euo pipefail

NET="${NETWORK:-testnet}"
P="${PREFIX:?set PREFIX to a throwaway deployment}"
[ "$P" != tc ] || { echo "refusing to empty the public deployment" >&2; exit 1; }
UNIT=10000000
who() { stellar keys address "$P-$1"; }
id() { stellar contract alias show "$P-$1" --network "$NET"; }
send() { # send <contract> <role> <label> -- args...
  local c="$1" r="$2" label="$3" out; shift 3
  out=$(stellar contract invoke --id "$c" --source "$P-$r" --network "$NET" --send=yes "$@" 2>&1) \
    || { echo "FAILED $label: $out" >&2; exit 1; }
  printf '  %-26s %s\n' "$label" "$(grep -o 'https://[^ ]*tx/[0-9a-f]*' <<<"$out" | tail -1)"
}
view() { local c="$1"; shift; stellar contract invoke --id "$c" --source "$P-admin" --network "$NET" --send=no -- "$@" 2>/dev/null | tr -d '"'; }
expect() { [ "$2" = "$3" ] && echo "  ok   $1 = $2" || { echo "  BAD  $1: got $2, want $3"; exit 1; }; }
refused() { # refused <what> <contract> <role> args...
  local what="$1" c="$2" r="$3"; shift 3
  if stellar contract invoke --id "$c" --source "$P-$r" --network "$NET" --send=no -- "$@" >/dev/null 2>&1; then
    echo "  BAD  $what was accepted"; exit 1
  fi
  echo "  ok   $what is refused"
}

POOL=$(id credit-pool); VOUCHER=$(id input-voucher); TOKEN=$(id tusdc)
EXP=$(($(date +%s) + 120 * 86400)); INV=$(printf 'queue-smoke' | sha256sum | cut -d' ' -f1)
SHARES=$((10000 * UNIT))

# farmer3 plays the field officer here.
send "$VOUCHER" admin set_operator -- set_operator --operator "$(who farmer3)"
send "$VOUCHER" farmer3 "operator opens credit" -- open_credit --farmer "$(who farmer1)" \
  --limit $((400 * UNIT)) --interest_bps 1000 --expires_at "$EXP"
send "$VOUCHER" farmer1 redeem -- redeem --farmer "$(who farmer1)" --dealer "$(who dealer)" \
  --amount $((300 * UNIT)) --invoice "$INV"
BEFORE=$(view "$TOKEN" balance --id "$(who funder)")
send "$POOL" funder request_withdrawal -- request_withdrawal --funder "$(who funder)" --shares "$SHARES"
expect "free for new loans" "$(view "$POOL" available)" 0
refused "a new loan while a funder waits" "$VOUCHER" farmer1 redeem --farmer "$(who farmer1)" \
  --dealer "$(who dealer)" --amount $((10 * UNIT)) --invoice "$INV"
send "$POOL" dealer "process (part)" -- process_withdrawals --max 10
expect "liquid after part payment" "$(view "$POOL" liquid)" 0
send "$VOUCHER" dealer repay -- repay --payer "$(who dealer)" --farmer "$(who farmer1)" --amount $((300 * UNIT))
send "$POOL" dealer "process (rest)" -- process_withdrawals --max 10
send "$POOL" admin "admin queues too" -- request_withdrawal --funder "$(who admin)" --shares $((50 * UNIT))
expect "waiting shares" "$(view "$POOL" withdrawal_queue | grep -o 'shares:[0-9]*' | cut -d: -f2)" $((50 * UNIT))
AFTER=$(view "$TOKEN" balance --id "$(who funder)")
echo "  funder was paid $((AFTER - BEFORE)) base units for $SHARES shares"
[ $((AFTER - BEFORE)) -gt "$SHARES" ] && echo "  ok   the funder left with a gain" || { echo "  BAD  no gain"; exit 1; }
echo "PASSED"
