#!/usr/bin/env bash
# Deploys and wires the three TillCredit contracts on Stellar testnet, creates a TUSDC test
# asset, and seeds demo accounts. Safe to re-run: existing identities are reused.
#
# Usage: ./scripts/deploy-testnet.sh
# Needs: stellar CLI >= 30, contracts built with `stellar contract build`.
set -euo pipefail

NET="${NETWORK:-testnet}"
P="${PREFIX:-tc}"
WASM_DIR="target/wasm32v1-none/release"
LEVY_BPS="${LEVY_BPS:-200}"
UNIT=10000000 # 7 decimals

log() { printf '\n▶ %s\n' "$*" >&2; }
addr() { stellar keys address "$P-$1"; }
invoke() { # invoke <contract> <source> -- args...
  local id="$1" src="$2"; shift 2
  stellar contract invoke --id "$id" --source "$P-$src" --network "$NET" "$@"
}

log "Identities"
ROLES="admin issuer funder dealer farmer1 farmer2 farmer3 buyer treasury"
KNOWN=$(stellar keys ls)
for k in $ROLES; do # new accounts are funded side by side
  grep -qx "$P-$k" <<<"$KNOWN" || stellar keys generate "$P-$k" --network "$NET" --fund >/dev/null &
done
wait
for k in $ROLES; do
  printf '  %-9s %s\n' "$k" "$(addr "$k")" >&2
done

log "Test stablecoin TUSDC"
ASSET="TUSDC:$(addr issuer)"
TOKEN=$(stellar contract id asset --asset "$ASSET" --network "$NET")
stellar contract asset deploy --asset "$ASSET" --source "$P-issuer" --network "$NET" \
  --alias "$P-tusdc" >/dev/null 2>&1 || true
echo "  token $TOKEN" >&2

log "Trustlines and minting"
mint() { invoke "$TOKEN" issuer -- mint --to "$(addr "$1")" --amount "$2" >/dev/null; }
for k in admin funder dealer farmer1 farmer2 farmer3 buyer treasury; do
  stellar tx new change-trust --line "$ASSET" --source "$P-$k" --network "$NET" >/dev/null 2>&1 || true &
done # each account signs its own, so they do not wait for each other
wait
mint funder $((20000 * UNIT))
mint buyer $((50000 * UNIT))
mint admin $((100 * UNIT))

log "Deploy credit-pool"
POOL=$(stellar contract deploy --wasm "$WASM_DIR/credit_pool.wasm" --source "$P-admin" \
  --network "$NET" --alias "$P-credit-pool" -- \
  --admin "$(addr admin)" --token "$TOKEN")

log "Deploy input-voucher"
VOUCHER=$(stellar contract deploy --wasm "$WASM_DIR/input_voucher.wasm" --source "$P-admin" \
  --network "$NET" --alias "$P-input-voucher" -- \
  --admin "$(addr admin)" --pool "$POOL")

log "Deploy harvest-settlement"
SETTLEMENT=$(stellar contract deploy --wasm "$WASM_DIR/harvest_settlement.wasm" \
  --source "$P-admin" --network "$NET" --alias "$P-harvest-settlement" -- \
  --admin "$(addr admin)" --token "$TOKEN" --voucher "$VOUCHER" --pool "$POOL" \
  --treasury "$(addr treasury)" --levy_bps "$LEVY_BPS")

log "Wire contracts"
invoke "$POOL" admin -- set_voucher --voucher "$VOUCHER" >/dev/null
invoke "$VOUCHER" admin -- set_settlement --settlement "$SETTLEMENT" >/dev/null

log "Seed: admin first deposit, funder deposit, dealer"
invoke "$POOL" admin -- deposit --funder "$(addr admin)" --amount $((100 * UNIT)) >/dev/null
invoke "$POOL" funder -- deposit --funder "$(addr funder)" --amount $((10000 * UNIT)) >/dev/null
invoke "$VOUCHER" admin -- approve_dealer --dealer "$(addr dealer)" >/dev/null

cat <<EOF

================ TillCredit testnet deployment ================
NETWORK=$NET
TOKEN_CONTRACT_ID=$TOKEN
TOKEN_ASSET=$ASSET
CREDIT_POOL_ID=$POOL
INPUT_VOUCHER_ID=$VOUCHER
HARVEST_SETTLEMENT_ID=$SETTLEMENT
ADMIN_ADDRESS=$(addr admin)
TREASURY_ADDRESS=$(addr treasury)
DEMO_DEALER_ADDRESS=$(addr dealer)
EXPLORER_POOL=https://stellar.expert/explorer/testnet/contract/$POOL
EXPLORER_VOUCHER=https://stellar.expert/explorer/testnet/contract/$VOUCHER
EXPLORER_SETTLEMENT=https://stellar.expert/explorer/testnet/contract/$SETTLEMENT
================================================================
EOF
