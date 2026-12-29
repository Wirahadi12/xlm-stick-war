#!/usr/bin/env bash
# Settle one epoch on-chain with the settler identity and print the
# real transaction hash for the README / frontend proof link.
# Usage: ./scripts/settle-epoch.sh <epoch_id> <buy_units> <sell_units> <ref_price> <Bull|Bear|Draw> [closed_at_unix]
# Units: volume XLM*10^7, ref_price USD*10^7 (see contract docs).
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f .env ] && set -a && . ./.env && set +a

: "${CONTRACT_ID:?set CONTRACT_ID in .env after deploying}"
NETWORK="${STELLAR_NETWORK:-testnet}"
SETTLER_IDENTITY="${SETTLER_IDENTITY:-stick-war-settler}"
EPOCH_ID="${1:?epoch_id}"; BUY="${2:?buy_units}"; SELL="${3:?sell_units}"
PRICE="${4:?ref_price}"; WINNER="${5:?Bull|Bear|Draw}"; CLOSED_AT="${6:-$(date +%s)}"

stellar contract invoke \
  --id "$CONTRACT_ID" \
  --source-account "$SETTLER_IDENTITY" \
  --network "$NETWORK" \
  -- settle_epoch \
  --epoch_id "$EPOCH_ID" \
  --buy_vol_units "$BUY" \
  --sell_vol_units "$SELL" \
  --ref_price "$PRICE" \
  --winner "$WINNER" \
  --closed_at "$CLOSED_AT"

echo "Verify: https://stellar.expert/explorer/$NETWORK/contract/$CONTRACT_ID"
echo "Copy the transaction hash printed above into LATEST_SETTLEMENT_TX (.env)"
echo "and latestSettlementTx (frontend/config.js). Never invent a hash."
