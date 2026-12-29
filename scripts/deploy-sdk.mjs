// Deploy + initialize + optionally settle epoch 1 on Stellar testnet
// via the JS SDK. Use when the Stellar CLI cannot reach RPC (proxy).
// Secrets come from env or a secrets file OUTSIDE the repo; they are
// never printed. Public outputs (contract ID, tx hashes) are printed.
import fs from 'node:fs';
import crypto from 'node:crypto';
import * as sdk from '@stellar/stellar-sdk';

const RPC = process.env.STELLAR_RPC_URL || 'https://soroban-testnet.stellar.org';
const PASS = process.env.STELLAR_NETWORK_PASSPHRASE || sdk.Networks.TESTNET;
const WASM_PATH = process.env.WASM_PATH || 'target/wasm32v1-none/release/stick_war.wasm';
const SECRET_FILE = process.env.SECRET_FILE || ''; // outside repo, chmod 600

function loadOrCreateKeys() {
  if (process.env.ADMIN_SECRET && process.env.SETTLER_SECRET) {
    return { admin: sdk.Keypair.fromSecret(process.env.ADMIN_SECRET),
             settler: sdk.Keypair.fromSecret(process.env.SETTLER_SECRET) };
  }
  if (SECRET_FILE && fs.existsSync(SECRET_FILE)) {
    const d = JSON.parse(fs.readFileSync(SECRET_FILE, 'utf8'));
    return { admin: sdk.Keypair.fromSecret(d.admin), settler: sdk.Keypair.fromSecret(d.settler) };
  }
  const admin = sdk.Keypair.random(), settler = sdk.Keypair.random();
  if (SECRET_FILE) {
    fs.mkdirSync(new URL('.', `file://${SECRET_FILE}`).pathname, { recursive: true });
    fs.writeFileSync(SECRET_FILE, JSON.stringify({ admin: admin.secret(), settler: settler.secret() }), { mode: 0o600 });
    console.log('secrets saved outside repo:', SECRET_FILE);
  } else {
    console.log('WARNING: no SECRET_FILE, generated keys are ephemeral');
  }
  return { admin, settler };
}

const server = new sdk.rpc.Server(RPC);
async function fund(pub) {
  const r = await fetch(`https://friendbot.stellar.org/?addr=${pub}`);
  console.log('friendbot', pub.slice(0, 8), r.status);
}
async function submit(kp, op) {
  const account = await server.getAccount(kp.publicKey());
  let tx = new sdk.TransactionBuilder(account, { fee: '1000000', networkPassphrase: PASS })
    .addOperation(op).setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  if (sdk.rpc.Api.isSimulationError(sim)) throw new Error('simulate: ' + sim.error);
  tx = await server.prepareTransaction(tx);
  tx.sign(kp);
  const sent = await server.sendTransaction(tx);
  if (sent.status === 'ERROR') throw new Error('send: ' + JSON.stringify(sent.errorResult));
  let got;
  for (let i = 0; i < 30; i++) {
    got = await server.getTransaction(sent.hash);
    if (got.status !== 'NOT_FOUND') break;
    await new Promise(r => setTimeout(r, 2000));
  }
  if (got.status !== 'SUCCESS') throw new Error('tx ' + sent.hash + ' status ' + got.status);
  return { hash: sent.hash, retval: sim.result?.retval, got };
}

const { admin, settler } = loadOrCreateKeys();
console.log('admin', admin.publicKey());
console.log('settler', settler.publicKey());
await fund(admin.publicKey()); await fund(settler.publicKey());

const wasm = fs.readFileSync(WASM_PATH);
const up = await submit(admin, sdk.Operation.uploadContractWasm({ wasm }));
const wasmHash = sdk.scValToNative(up.retval);
console.log('wasm uploaded, tx', up.hash);

const salt = crypto.randomBytes(32);
const create = await submit(admin, sdk.Operation.createCustomContract({
  address: new sdk.Address(admin.publicKey()), wasmHash, salt }));
const contractId = sdk.Address.fromScVal(create.retval).toString();
console.log('CONTRACT_ID=' + contractId);
console.log('deploy tx', create.hash);

const contract = new sdk.Contract(contractId);
const init = await submit(admin, contract.call('initialize',
  new sdk.Address(admin.publicKey()).toScVal(),
  new sdk.Address(settler.publicKey()).toScVal()));
console.log('initialize tx', init.hash);

if (process.env.SETTLE_JSON) {
  const s = JSON.parse(process.env.SETTLE_JSON);
  const winner = { Bull: 0, Bear: 1, Draw: 2 }[s.winner];
  const settle = await submit(settler, contract.call('settle_epoch',
    sdk.nativeToScVal(BigInt(s.epoch_id), { type: 'u64' }),
    sdk.nativeToScVal(BigInt(s.buy_vol_units), { type: 'i128' }),
    sdk.nativeToScVal(BigInt(s.sell_vol_units), { type: 'i128' }),
    sdk.nativeToScVal(BigInt(s.ref_price), { type: 'i128' }),
    sdk.nativeToScVal(winner, { type: 'u32' }),
    sdk.nativeToScVal(BigInt(s.closed_at), { type: 'u64' })));
  console.log('SETTLEMENT_TX=' + settle.hash);
}
console.log('explorer https://stellar.expert/explorer/testnet/contract/' + contractId);
