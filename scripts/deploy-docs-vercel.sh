#!/usr/bin/env bash
# Builds the docs and deploys them to Vercel as a static site.
# Needs: mkdocs==1.6.1, mkdocs-material==9.7.7, Node (for npx vercel) and a logged-in Vercel CLI.
# Usage: VERCEL_SCOPE=<team> scripts/deploy-docs-vercel.sh
set -euo pipefail

PROJECT="${VERCEL_PROJECT:-tillcredit-docs}"
SITE_URL="${SITE_URL:-https://tillcredit-docs.vercel.app/}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT

SITE_URL="$SITE_URL" mkdocs build --strict -f "$ROOT/mkdocs.yml" -d "$OUT/public"
printf '{\n  "cleanUrls": true,\n  "trailingSlash": true\n}\n' > "$OUT/vercel.json"

cd "$OUT"
npx -y vercel@latest deploy --prod --yes --project "$PROJECT" --create-if-missing \
  ${VERCEL_SCOPE:+--scope "$VERCEL_SCOPE"}
