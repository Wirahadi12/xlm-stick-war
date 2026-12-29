// Public on-chain config. Fill ONLY with real values returned by
// scripts/deploy-testnet.sh and scripts/settle-epoch.sh.
// Empty contractId = honest "Pending settlement" state in the UI.
// Never put a secret key (S...) in this file.
window.STICK_WAR_CONFIG = {
  network: "testnet",
  rpcUrl: "https://soroban-testnet.stellar.org",
  networkPassphrase: "Test SDF Network ; September 2015",
  contractId: "CBSPLGATSWQNIK7GOKV62BENHPY463MHVNZDNMCR5RAZ47HWBMZYGOIS",
  // All three hashes verified SUCCESS via Soroban RPC getTransaction
  // on 18 Dec 2026 (ledgers 6316331, 6316332, 6316333).
  deployTx: "54ffef83f2147118f87a341a795b1f779b6af683ed89078f97b1ba10356beb3a",
  initializeTx: "9a203d99dc78bd098651846a9f0f6e11c8b67f9a2149c7ee9be5c9de9d6febf8",
  latestSettlementTx: "144d59d779b8f2b887ede64bbe31e842f9497408708a5e993e63b5e49cfa44e2"
};
