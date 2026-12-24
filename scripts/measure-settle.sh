#!/usr/bin/env bash
# End-to-end smoke test and worst-case cost check on testnet.
# Creates N farmers who each borrow, delivers them into one lot, the buyer pays, and one
# `distribute` call pays all N. Prints the simulated resource cost of that call.
#
# Usage: ./scripts/measure-settle.sh [N]   (default 10 = MAX_BATCH)
set -euo pipefail

N="${1:-10}"
NET="${NETWORK:-testnet}"
P="${PREFIX:-tc}"
UNIT=10000000
addr() { stellar keys address "$P-$1"; }
inv() { local id="$1" src="$2"; shift 2; stellar contract invoke --id "$id" --source "$P-$src" --network "$NET" "$@"; }

TOKEN=$(stellar contract id asset --asset "TUSDC:$(addr issuer)" --network "$NET")
POOL=$(stellar contract alias show "$P-credit-pool" --network "$NET")
VOUCHER=$(stellar contract alias show "$P-input-voucher" --network "$NET")
SETTLEMENT=$(stellar contract alias show "$P-harvest-settlement" --network "$NET")
EXPIRES=$(( $(date +%s) + 120 * 86400 ))
INVOICE=$(printf 'tillcredit-demo-invoice' | sha256sum | cut -d' ' -f1)

LOT=$(inv "$SETTLEMENT" admin -- create_lot --buyer "$(addr buyer)" --crop maize \
  --price_per_kg 4500000 2>/dev/null | tr -d '"')
echo "lot $LOT" >&2

for i in $(seq 1 "$N"); do
  k="mfarmer$i"
  stellar keys ls | grep -qx "$P-$k" || stellar keys generate "$P-$k" --network "$NET" --fund >/dev/null
  stellar tx new change-trust --line "TUSDC:$(addr issuer)" --source "$P-$k" --network "$NET" >/dev/null 2>&1 || true
  if [ "$(inv "$VOUCHER" admin --send=no -- debt_of --farmer "$(addr "$k")" 2>/dev/null | tr -d '"')" = "0" ]; then
    inv "$VOUCHER" admin -- open_credit --farmer "$(addr "$k")" --limit $((300 * UNIT)) \
      --interest_bps 800 --expires_at "$EXPIRES" >/dev/null 2>&1
    inv "$VOUCHER" "$k" -- redeem --farmer "$(addr "$k")" --dealer "$(addr dealer)" \
      --amount $((50 * UNIT)) --invoice "$INVOICE" >/dev/null 2>&1
  fi
  inv "$SETTLEMENT" admin -- record_delivery --lot_id "$LOT" --farmer "$(addr "$k")" --kg 500 >/dev/null 2>&1
  echo "  farmer $i ready" >&2
done

inv "$SETTLEMENT" buyer -- pay_lot --lot_id "$LOT" --expected_total $((N * 500 * 4500000)) >/dev/null 2>&1
echo "lot paid; simulating distribute for $N farmers with debt:" >&2
inv "$SETTLEMENT" admin --cost --send=no -- distribute --lot_id "$LOT" --max "$N" 2>&1 | tail -25
inv "$SETTLEMENT" admin -- distribute --lot_id "$LOT" --max "$N" 2>&1 | grep -E "🔗|error" || true
echo "pool total_assets: $(inv "$POOL" admin --send=no -- total_assets 2>/dev/null)"
