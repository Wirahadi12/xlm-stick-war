# XLM Stick War

Live XLM market battle for Stellar Hacks: Full Orbit. Green Army (buy
aggressor volume) fights Red Army (sell aggressor volume) as stickmen,
driven by real trade data, with each finished epoch settled into a
Soroban contract on Stellar testnet so battle history is verifiable.

Candle colour is price only. Army strength is aggressor volume, processed
separately: Binance `aggTrade` field `m=true` means the buyer was maker,
so the aggressor was the seller. Kraken trade `side` is the taker side.
Stellar transfers are never treated as buys or sells.

## What is live, what is not

- Live: Binance WebSocket `aggTrade` + `kline` (no key), Kraken WebSocket
  fallback, Binance Vision REST fallback. Dominance is rolling 60s
  aggressor volume. Replay uses historical candles and taker-buy share.
- On-chain: `contracts/stick-war` records settled epochs and non-custodial
  Bull/Bear picks. No funds are staked, held, or moved by the contract.
- Honest UI: the proof panel reads `get_recent_epochs(8)` and
  `get_latest_epoch()` from Soroban RPC, populates the Battle Epoch card
  and winners strip from chain data, and links Stellar Expert. The DEMO
  label is only replaced after a successful read. With an empty contract
  ID it shows "Pending · not settled"; if the RPC read fails it shows
  "RPC unavailable". Wallet connect is not integrated yet, side picks in
  the UI are local only.

## Contract

`StickWar` (soroban-sdk 30.1.0):

- `initialize(admin, settler)` one-time, admin authorizes.
- `settle_epoch(epoch_id, buy_vol_units, sell_vol_units, ref_price, winner, closed_at)`
  settler-only (`require_auth`), rejects double-settlement and a winner
  that contradicts the volumes, emits `settled` event with the record.
- `join_side(user, epoch_id, side)` user authorizes, one pick per epoch,
  closed after settlement, emits `joined` event. No real funds staked.
- Getters: `get_epoch`, `get_latest_epoch`, `get_recent_epochs(limit)`
  (limit clamped to 20, backward scan bounded to 100 ids),
  `get_user_pick`, `get_side_counts`.
- Storage: admin/settler/latest in instance storage, epoch records, picks
  and counts in persistent storage, all with TTL extension (~30 days).
- Scaling: volume units are XLM x 10^7, `ref_price` is USD x 10^7.

## Run

Frontend (one command):

```bash
cd frontend && python3 -m http.server 8000
# open http://localhost:8000
```

Contract tests:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo test
```

Deploy to testnet (needs Stellar CLI, identities stay in its keystore):

```bash
cp .env.example .env   # placeholders only, never a secret key
./scripts/deploy-testnet.sh
# put the printed CONTRACT_ID into .env and frontend/config.js
./scripts/settle-epoch.sh 1 20000000 10000000 1145000 Bull
# copy the real tx hash into LATEST_SETTLEMENT_TX and config.js
```

## On-chain proof

- Contract ID: `CBSPLGATSWQNIK7GOKV62BENHPY463MHVNZDNMCR5RAZ47HWBMZYGOIS`
  https://stellar.expert/explorer/testnet/contract/CBSPLGATSWQNIK7GOKV62BENHPY463MHVNZDNMCR5RAZ47HWBMZYGOIS
- Deploy tx: `54ffef83f2147118f87a341a795b1f779b6af683ed89078f97b1ba10356beb3a`
  https://stellar.expert/explorer/testnet/tx/54ffef83f2147118f87a341a795b1f779b6af683ed89078f97b1ba10356beb3a
- Initialize tx: `9a203d99dc78bd098651846a9f0f6e11c8b67f9a2149c7ee9be5c9de9d6febf8`
  https://stellar.expert/explorer/testnet/tx/9a203d99dc78bd098651846a9f0f6e11c8b67f9a2149c7ee9be5c9de9d6febf8
- Epoch 1 settlement tx: `144d59d779b8f2b887ede64bbe31e842f9497408708a5e993e63b5e49cfa44e2`
  https://stellar.expert/explorer/testnet/tx/144d59d779b8f2b887ede64bbe31e842f9497408708a5e993e63b5e49cfa44e2
  Epoch 1 data: real Binance aggTrade aggressor volume, 5-minute window
  on 18 Dec 2026, buy 859,506 XLM vs sell 385,444 XLM, ref $0.1167, Bull.
- Explorer: https://stellar.expert/explorer/testnet
