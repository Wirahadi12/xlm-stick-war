#!/usr/bin/env bash
# Deploy XLM Stick War to Stellar testnet and initialize it.
# Secrets never touch this script: identities stay in the Stellar CLI
# local keystore. Requires: stellar CLI, cargo with wasm32v1-none target.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f .env ] && set -a && . ./.env && set +a

NETWORK="${STELLAR_NETWORK:-testnet}"
ADMIN_IDENTITY="${ADMIN_IDENTITY:-stick-war-admin}"
SETTLER_IDENTITY="${SETTLER_IDENTITY:-stick-war-settler}"

command -v stellar >/dev/null || { echo "stellar CLI not found: https://developers.stellar.org/docs/tools/cli/install-cli"; exit 1; }
stellar --version

# 1. Identities (funded by friendbot on testnet). Safe to re-run:
#    existing identities are kept.
for id in "$ADMIN_IDENTITY" "$SETTLER_IDENTITY"; do
  if ! stellar keys address "$id" >/dev/null 2>&1; then
    stellar keys generate "$id" --network "$NETWORK" --fund
  fi
done
ADMIN_ADDR="$(stellar keys address "$ADMIN_IDENTITY")"
SETTLER_ADDR="$(stellar keys address "$SETTLER_IDENTITY")"
echo "admin:   $ADMIN_ADDR"
echo "settler: $SETTLER_ADDR"

# 2. Build the contract WASM.
stellar contract build
WASM="target/wasm32v1-none/release/stick_war.wasm"
[ -f "$WASM" ] || WASM="$(find target -name 'stick_war.wasm' | head -1)"
echo "wasm: $WASM"

# 3. Deploy.
CONTRACT_ID="$(stellar contract deploy \
  --wasm "$WASM" \
  --source-account "$ADMIN_IDENTITY" \
  --network "$NETWORK")"
echo "CONTRACT_ID=$CONTRACT_ID"

# 4. Initialize (admin authorizes, settler settles epochs).
stellar contract invoke \
  --id "$CONTRACT_ID" \
  --source-account "$ADMIN_IDENTITY" \
  --network "$NETWORK" \
  -- initialize --admin "$ADMIN_ADDR" --settler "$SETTLER_ADDR"

echo
echo "Deployed and initialized on $NETWORK."
echo "Contract: https://stellar.expert/explorer/$NETWORK/contract/$CONTRACT_ID"
echo "Put CONTRACT_ID=$CONTRACT_ID in .env and frontend/config.js"
echo "Next: ./scripts/settle-epoch.sh 1 <buy_units> <sell_units> <ref_price> <Bull|Bear|Draw>"
