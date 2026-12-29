#!/usr/bin/env bash
# Plays a dishonest co-op admin on testnet and checks that the v0.4.0 safeguards stop them, then
# runs a farmer's signed weight and the co-op reserve.
#
# It sets a guardian, which cannot be undone, so run it on a throwaway deployment:
#   PREFIX=tcstage ./scripts/deploy-testnet.sh && PREFIX=tcstage ./scripts/smoke-safeguards.sh
set -euo pipefail

NET="${NETWORK:-testnet}"
P="${PREFIX:?set PREFIX to a throwaway deployment}"
[ "$P" != tc ] || { echo "refusing to run on the public deployment" >&2; exit 1; }
UNIT=10000000
who() { stellar keys address "$P-$1"; }
id() { stellar contract alias show "$P-$1" --network "$NET" 2>/dev/null; }
send() { # send <contract> <role> <label> args...
  local c="$1" r="$2" label="$3" out; shift 3
  out=$(stellar contract invoke --id "$c" --source "$P-$r" --network "$NET" --send=yes -- "$@" 2>&1) \
    || { echo "FAILED $label: $out" >&2; exit 1; }
  printf '  %-30s %s\n' "$label" "$(grep -o 'https://[^ ]*tx/[0-9a-f]*' <<<"$out" | tail -1)"
}
view() { local c="$1"; shift; stellar contract invoke --id "$c" --source "$P-admin" --network "$NET" --send=no -- "$@" 2>/dev/null | tr -d '"'; }
expect() { [ "$2" = "$3" ] && echo "  ok   $1 = $2" || { echo "  BAD  $1: got $2, want $3"; exit 1; }; }
refused() { # refused <what> <error code> <contract> <role> args...
  local what="$1" code="$2" c="$3" r="$4" out; shift 4
  if out=$(stellar contract invoke --id "$c" --source "$P-$r" --network "$NET" --send=no -- "$@" 2>&1); then
    echo "  BAD  $what was accepted"; exit 1
  fi
  grep -q "Error(Contract, #$code)" <<<"$out" || { echo "  BAD  $what failed for another reason: $out"; exit 1; }
  echo "  ok   $what is refused (#$code)"
}

POOL=$(id credit-pool); VOUCHER=$(id input-voucher); SETTLEMENT=$(id harvest-settlement)
EXP=$(($(date +%s) + 120 * 86400)); INV=$(printf 'safeguards' | sha256sum | cut -d' ' -f1)
FARMER=$(who farmer1); SHOP=$(who farmer2) # farmer2 plays the admin's own shop

# The funder is the guardian.
send "$VOUCHER" admin propose_guardian propose_guardian --guardian "$(who funder)"
send "$VOUCHER" funder confirm_guardian confirm_guardian --guardian "$(who funder)"
send "$VOUCHER" admin set_limits set_limits --limits "{\"max_line\":\"$((300 * UNIT))\",\"max_dealer_window\":\"$((200 * UNIT))\"}"
send "$POOL" admin "set_min_reserve 10%" set_min_reserve --bps 1000

send "$VOUCHER" admin "admin proposes own shop" approve_dealer --dealer "$SHOP"
expect "shop is a dealer" "$(view "$VOUCHER" is_dealer --dealer "$SHOP")" false
refused "a line over the cap" 12 "$VOUCHER" admin open_credit --farmer "$FARMER" --limit $((301 * UNIT)) --interest_bps 800 --expires_at "$EXP"
send "$VOUCHER" admin open_credit open_credit --farmer "$FARMER" --limit $((300 * UNIT)) --interest_bps 800 --expires_at "$EXP"
refused "spending at the unconfirmed shop" 4 "$VOUCHER" farmer1 redeem --farmer "$FARMER" --dealer "$SHOP" --amount $((10 * UNIT)) --invoice "$INV"
refused "lending without a reserve" 12 "$VOUCHER" farmer1 redeem --farmer "$FARMER" --dealer "$(who dealer)" --amount $((10 * UNIT)) --invoice "$INV"
stellar contract invoke --id "$(id tusdc)" --source "$P-issuer" --network "$NET" --send=yes -- mint --to "$(who admin)" --amount $((50 * UNIT)) >/dev/null 2>&1
send "$POOL" admin add_reserve add_reserve --amount $((50 * UNIT))
send "$VOUCHER" farmer1 redeem redeem --farmer "$FARMER" --dealer "$(who dealer)" --amount $((200 * UNIT)) --invoice "$INV"
refused "more than the dealer cap" 13 "$VOUCHER" farmer1 redeem --farmer "$FARMER" --dealer "$(who dealer)" --amount "$UNIT" --invoice "$INV"
refused "taking the reserve back" 13 "$POOL" admin remove_reserve --amount "$UNIT"
refused "writing off before the due date" 15 "$VOUCHER" admin write_off --farmer "$FARMER"

LOT=$(stellar contract invoke --id "$SETTLEMENT" --source "$P-admin" --network "$NET" --send=yes -- \
  create_lot --buyer "$(who buyer)" --crop maize --price_per_kg 4500000 2>/dev/null | tr -d '"')
send "$SETTLEMENT" admin "record 800 kg by mistake" record_delivery --lot_id "$LOT" --farmer "$FARMER" --kg 800
send "$SETTLEMENT" farmer1 "farmer signs for 900 kg" sign_delivery --lot_id "$LOT" --farmer "$FARMER" --kg 900
send "$SETTLEMENT" admin "co-op corrects it" correct_delivery --lot_id "$LOT" --farmer "$FARMER" --kg 900
expect "signatures" "$(view "$SETTLEMENT" signatures --lot_id "$LOT")" "[900]"
send "$SETTLEMENT" buyer pay_lot pay_lot --lot_id "$LOT" --expected_total $((900 * 4500000))
send "$SETTLEMENT" dealer distribute distribute --lot_id "$LOT" --max 10
expect "debt after harvest" "$(view "$VOUCHER" debt_of --farmer "$FARMER")" 0
send "$POOL" admin "remove_reserve" remove_reserve --amount $((50 * UNIT))
expect "reserve" "$(view "$POOL" reserve)" 0
echo "PASSED"
