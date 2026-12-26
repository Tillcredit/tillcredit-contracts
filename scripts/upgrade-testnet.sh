#!/usr/bin/env bash
# Upgrades the live testnet contracts in place, through their own 3-day notice period.
# Addresses, balances, credit lines and lots stay as they are.
#
# Usage: ./scripts/upgrade-testnet.sh schedule   upload this build and announce it on-chain
#        ./scripts/upgrade-testnet.sh status     show the announced code and when it may run
#        ./scripts/upgrade-testnet.sh apply      switch, once the notice has passed
# Needs: contracts built with `stellar contract build`, and the admin identity ($PREFIX-admin).
set -euo pipefail

NET="${NETWORK:-testnet}"
P="${PREFIX:-tc}"
WASM_DIR="target/wasm32v1-none/release"
CONTRACTS="credit-pool input-voucher harvest-settlement"
id() { stellar contract alias show "$P-$1" --network "$NET"; }
hash_of() { sha256sum "$WASM_DIR/${1//-/_}.wasm" | cut -d' ' -f1; }
call() { local c="$1"; shift; stellar contract invoke --id "$(id "$c")" --source "$P-admin" --network "$NET" "$@" 2>/dev/null; }

case "${1:-}" in
  schedule)
    for c in $CONTRACTS; do
      stellar contract upload --wasm "$WASM_DIR/${c//-/_}.wasm" --source "$P-admin" --network "$NET" >/dev/null 2>&1
      ready=$(call "$c" --send=yes -- schedule_upgrade --wasm_hash "$(hash_of "$c")" | tr -d '"')
      echo "$c  $(hash_of "$c")  ready $(date -u -d "@$ready" '+%Y-%m-%d %H:%M UTC')"
    done ;;
  status)
    for c in $CONTRACTS; do echo "$c  $(call "$c" --send=no -- pending_upgrade)"; done ;;
  apply)
    # Refuse to run code that is not this checkout's build.
    for c in $CONTRACTS; do
      call "$c" --send=no -- pending_upgrade | grep -q "$(hash_of "$c")" \
        || { echo "$c: the announced code is not this build (or nothing is announced)" >&2; exit 1; }
    done
    for c in $CONTRACTS; do
      call "$c" --send=yes -- apply_upgrade >/dev/null || { echo "$c: refused. Is the notice period over?" >&2; exit 1; }
      echo "$c upgraded"
    done ;;
  *) sed -n '5,8p' "$0"; exit 2 ;;
esac
