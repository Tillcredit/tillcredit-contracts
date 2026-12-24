#!/usr/bin/env bash
# One full season on testnet, checked against the expected numbers:
#   borrow → early repayment → deliver → buyer pays → distribute → claim a held payout.
# One of the two farmers has no trustline, which must not block the other.
#
# Usage: ./scripts/smoke-testnet.sh   (after deploy-testnet.sh; under two minutes, most of it waiting for ledgers)
set -euo pipefail

NET="${NETWORK:-testnet}"
P="${PREFIX:-tc}"
UNIT=10000000
RUN="$(date +%s)"
ASSET="TUSDC:$(stellar keys address "$P-issuer")"
id() { stellar contract alias show "$P-$1" --network "$NET"; }
send() { # send <contract> <identity> <label> -- args...   prints the tx link
  local c="$1" who="$2" label="$3" out; shift 3
  out=$(stellar contract invoke --id "$c" --source "$who" --network "$NET" --send=yes "$@" 2>&1) \
    || { echo "FAILED $label: $out" >&2; exit 1; }
  printf '  %-22s %s\n' "$label" "$(grep -o 'https://[^ ]*tx/[0-9a-f]*' <<<"$out" | tail -1)"
}
view() { local c="$1"; shift; stellar contract invoke --id "$c" --source "$P-admin" --network "$NET" --send=no -- "$@" 2>/dev/null; }
expect() { [ "$2" = "$3" ] && echo "  ok   $1 = $2" || { echo "  BAD  $1: got $2, want $3"; exit 1; }; }

VOUCHER=$(id input-voucher); SETTLEMENT=$(id harvest-settlement)
F1="$P-s$RUN-a"; F2="$P-s$RUN-b"
stellar keys generate "$F1" --network "$NET" --fund >/dev/null 2>&1 &
stellar keys generate "$F2" --network "$NET" --fund >/dev/null 2>&1 &
wait
A1=$(stellar keys address "$F1"); A2=$(stellar keys address "$F2")
stellar tx new change-trust --line "$ASSET" --source "$F1" --network "$NET" >/dev/null 2>&1
echo "farmer A $A1"; echo "farmer B $A2 (no trustline)"

send "$VOUCHER" "$P-admin" open_credit -- open_credit --farmer "$A1" --limit $((300 * UNIT)) \
  --interest_bps 800 --expires_at $((RUN + 120 * 86400))
# The farmer borrows and repays while the coop fills the lot: different signers, no shared state.
borrow_and_repay() {
  send "$VOUCHER" "$F1" redeem -- redeem --farmer "$A1" --dealer "$(stellar keys address "$P-dealer")" \
    --amount $((250 * UNIT)) --invoice "$(printf 'smoke-%s' "$RUN" | sha256sum | cut -d' ' -f1)"
  send "$VOUCHER" "$P-dealer" repay -- repay --payer "$(stellar keys address "$P-dealer")" \
    --farmer "$A1" --amount $((70 * UNIT))
  expect "debt after early repayment" "$(view "$VOUCHER" debt_of --farmer "$A1" | tr -d '"')" $((200 * UNIT))
}
borrow_and_repay & BORROW=$!

LOT=$(stellar contract invoke --id "$SETTLEMENT" --source "$P-admin" --network "$NET" --send=yes -- \
  create_lot --buyer "$(stellar keys address "$P-buyer")" --crop maize --price_per_kg 4500000 2>/dev/null | tr -d '"')
echo "lot $LOT"
send "$SETTLEMENT" "$P-admin" "delivery A" -- record_delivery --lot_id "$LOT" --farmer "$A1" --kg 900
send "$SETTLEMENT" "$P-admin" "delivery B" -- record_delivery --lot_id "$LOT" --farmer "$A2" --kg 100
wait "$BORROW"
if stellar contract invoke --id "$SETTLEMENT" --source "$P-buyer" --network "$NET" --send=no -- \
  pay_lot --lot_id "$LOT" --expected_total $((900 * 4500000)) >/dev/null 2>&1; then
  echo "  BAD  a wrong total was accepted"; exit 1
fi
echo "  ok   a wrong total is refused"
send "$SETTLEMENT" "$P-buyer" pay_lot -- pay_lot --lot_id "$LOT" --expected_total $((1000 * 4500000))
send "$SETTLEMENT" "$P-dealer" distribute -- distribute --lot_id "$LOT" --max 10
expect "debt after harvest" "$(view "$VOUCHER" debt_of --farmer "$A1" | tr -d '"')" 0
expect "held for farmer B" "$(view "$SETTLEMENT" held --account "$A2" | tr -d '"')" 441000000

stellar tx new change-trust --line "$ASSET" --source "$F2" --network "$NET" >/dev/null 2>&1
send "$SETTLEMENT" "$P-dealer" claim -- claim --account "$A2"
expect "held after claim" "$(view "$SETTLEMENT" held --account "$A2" | tr -d '"')" 0
echo "credit record A: $(view "$VOUCHER" credit_record --farmer "$A1")"
echo "PASSED"
