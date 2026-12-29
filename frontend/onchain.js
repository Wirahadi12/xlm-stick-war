// Real Soroban reads for the Battle Epoch card.
// Honest states only:
// - No contractId in config.js: keep "Pending · not settled".
// - RPC read succeeds with settled epochs: populate the epoch card and
//   winners strip from chain data and link Stellar Expert.
// - RPC read fails: show "RPC unavailable", never a fake checkmark.
// Reads are simulations of get_recent_epochs(8) and get_latest_epoch()
// against Soroban RPC: read-only, dummy source account, no signing,
// no funds.
(function () {
  var cfg = window.STICK_WAR_CONFIG || {};
  var state = document.getElementById('proofState');
  var note = document.getElementById('proofNote');
  var settled = document.getElementById('settledInfo');
  if (!state || !note) return;
  if (!cfg.contractId) return; // keep the honest pending label from HTML

  var explorer = 'https://stellar.expert/explorer/' + (cfg.network || 'testnet');
  var short = cfg.contractId.slice(0, 6) + '…' + cfg.contractId.slice(-4);
  var WINNERS = ['Bull', 'Bear', 'Draw'];

  function winnerName(w) {
    if (typeof w === 'number') return WINNERS[w] || 'Draw';
    if (w && typeof w === 'object') return w.tag || Object.keys(w)[0] || 'Draw';
    return String(w);
  }
  // Volume units and ref_price are scaled by 10^7 on-chain.
  function fmtUnits(units) {
    var xlm = Number(units) / 1e7;
    if (xlm >= 1e6) return (xlm / 1e6).toFixed(2) + 'M';
    if (xlm >= 1e3) return (xlm / 1e3).toFixed(1) + 'K';
    return xlm.toFixed(0);
  }
  function txLink(hash, label) {
    return '<a href="' + explorer + '/tx/' + hash +
      '" target="_blank" rel="noopener">' + label + ' ' +
      hash.slice(0, 10) + '… ↗</a>';
  }
  function contractLink() {
    return '<a href="' + explorer + '/contract/' + cfg.contractId +
      '" target="_blank" rel="noopener">Contract ' + short + ' ↗</a>';
  }

  function loadSdk() {
    return import('https://esm.sh/@stellar/stellar-sdk@17.5.0')
      .catch(function () {
        return import('https://cdn.jsdelivr.net/npm/@stellar/stellar-sdk@17.5.0/+esm');
      })
      .catch(function () {
        return new Promise(function (resolve, reject) {
          var el = document.createElement('script');
          el.src = 'https://unpkg.com/@stellar/stellar-sdk@17.5.0/dist/stellar-sdk.min.js';
          el.onload = function () {
            window.StellarSdk ? resolve(window.StellarSdk)
              : reject(new Error('Stellar SDK failed to load'));
          };
          el.onerror = function () { reject(new Error('Stellar SDK failed to load')); };
          document.head.appendChild(el);
        });
      });
  }

  loadSdk()
    .then(function (sdk) {
      var server = new sdk.rpc.Server(cfg.rpcUrl);
      var contract = new sdk.Contract(cfg.contractId);
      function simulate(fn, args) {
        var dummy = new sdk.Account(sdk.Keypair.random().publicKey(), '0');
        var tx = new sdk.TransactionBuilder(dummy, {
          fee: '100', networkPassphrase: cfg.networkPassphrase
        }).addOperation(contract.call(fn, ...args))
          .setTimeout(30).build();
        return server.simulateTransaction(tx).then(function (sim) {
          if (sdk.rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
          return sdk.scValToNative(sim.result.retval);
        });
      }
      return Promise.all([
        simulate('get_recent_epochs', [sdk.nativeToScVal(8, { type: 'u32' })]),
        simulate('get_latest_epoch', []).catch(function () { return null; })
      ]);
    })
    .then(function (results) {
      var epochs = (results[0] || []).slice(0, 8);
      var latest = results[1] || epochs[0] || null;
      if (!latest) {
        // Contract is real, but nothing settled yet. Stay pending.
        state.textContent = 'Pending settlement';
        if (settled) settled.textContent = 'No epoch settled yet';
        note.innerHTML = contractLink() +
          ' deployed on testnet, no epoch settled yet. ' +
          'Side picks are local only, no funds staked.';
        return;
      }
      // Real settled data fetched: now, and only now, drop the DEMO label.
      window.__onchainSettled = true;
      var latestId = Number(latest.epoch_id);
      var title = document.getElementById('epochTitle');
      if (title) {
        title.innerHTML = 'BATTLE EPOCH <span id="epochNo">#' +
          (latestId + 1) + '</span> · ON-CHAIN';
      }
      if (settled) {
        settled.textContent = '#' + latestId + ' ' + winnerName(latest.winner) +
          ' · buy ' + fmtUnits(latest.buy_vol_units) +
          ' / sell ' + fmtUnits(latest.sell_vol_units) + ' XLM · $' +
          (Number(latest.ref_price) / 1e7).toFixed(4);
      }
      var winners = document.getElementById('winners');
      if (winners && epochs.length) {
        winners.innerHTML = epochs.map(function (e) {
          return '<span title="buy ' + fmtUnits(e.buy_vol_units) +
            ' / sell ' + fmtUnits(e.sell_vol_units) + ' XLM">#' +
            e.epoch_id.toString() + ' ' + winnerName(e.winner) +
            ' · on-chain</span>';
        }).join('');
      }
      state.classList.remove('pending');
      state.classList.add('up');
      state.innerHTML = contractLink();
      var links = [];
      if (cfg.latestSettlementTx) links.push(txLink(cfg.latestSettlementTx, 'Settlement tx'));
      if (cfg.initializeTx) links.push(txLink(cfg.initializeTx, 'Initialize tx'));
      if (cfg.deployTx) links.push(txLink(cfg.deployTx, 'Deploy tx'));
      note.innerHTML = 'Latest settled epoch #' + latestId +
        ' read live from Soroban RPC.' +
        (links.length ? ' ' + links.join(' · ') + '.' : '') +
        ' Current epoch is pending settlement until the settler records it.' +
        ' Side picks are local only, no funds staked.';
    })
    .catch(function (err) {
      state.textContent = 'RPC unavailable';
      if (settled) settled.textContent = 'RPC unavailable';
      note.innerHTML = 'Could not read settled epochs from Soroban RPC (' +
        (err && err.message ? err.message : err) + '). ' + contractLink() +
        ' is configured, but nothing is shown as settled until the read succeeds.';
    });
})();
