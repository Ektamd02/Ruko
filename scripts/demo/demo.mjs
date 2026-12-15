// Ruko testnet demo.
//
// Makes two REAL payments from the Ruko demo wallet on Stellar testnet:
//   1. 1 XLM to a normal address  -> goes through
//   2. 1 XLM to a listed scam address -> blocked by the Ruko Guard
//
// Run:  cd scripts/demo && npm install && node demo.mjs
//
// The 12-hour hold:
//   node demo.mjs hold     owner asks to pay the scam address anyway (starts 12h hold)
//   node demo.mjs status   shows when the hold ends and when the override expires
//   node demo.mjs cancel   owner cancels the override
//   node demo.mjs          run again after 12h: the scam payment then goes through
//
// It uses keys saved by stellar-cli on this machine (`ruko-dev` signs as the
// wallet owner and pays the network fee). No secret is stored in this file.

import {
  Address,
  Asset,
  Keypair,
  Networks,
  Operation,
  TransactionBuilder,
  hash,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from "@stellar/stellar-sdk";
import { execSync } from "node:child_process";
import { pathToFileURL } from "node:url";

// ---------- settings ----------
export const RPC_URL = "https://soroban-testnet.stellar.org";
export const NETWORK = Networks.TESTNET;
export const WALLET = "CCOGMRA53HIQ7ZZUFTF7XT37HSN77QIITSJZX7WMR3337JI3BAUDZBZP"; // Ruko demo wallet
export const REGISTRY = "CA3QNE6I76ZFDI4MHIKPLDULDDEQWF4HOEWXVJZXAXDUVSQU67YNKN4L"; // Ruko Registry
export const GUARD = "CD4W7VK2KFXG4EQTGYYQAA5VQMBFGGKCT6GUARIPM3GFHSCB7NJ4ABJF"; // Ruko Guard
const HOLDS = "CBK6UIVMTZEWTMSTF7OZ6WYJ4FTLWWR75MDHEAHUAUACEFDC33X56EQ5"; // Ruko Holds (12h hold requests)
export const XLM = Asset.native().contractId(NETWORK); // the XLM token contract
const AMOUNT = 10_000_000n; // 1 XLM (XLM has 7 decimals)
const EXPLORER = "https://stellar.expert/explorer/testnet";

const cli = (cmd) => execSync(`stellar ${cmd}`, { encoding: "utf8" }).trim();
export const owner = Keypair.fromSecret(cli("keys show ruko-dev"));
export const friend = cli("keys address ruko-test-friend");
export const scammer = cli("keys address ruko-test-scammer");
export const server = new rpc.Server(RPC_URL);

// ---------- helpers ----------

/** A contract `struct` is sent as a map with its field names in A-Z order. */
function struct(fields) {
  const entries = Object.keys(fields)
    .sort()
    .map((k) => new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol(k), val: fields[k] }));
  return xdr.ScVal.scvMap(entries);
}

/** The wallet's owner, as OpenZeppelin's `Signer::Delegated(address)`. */
const ownerSigner = xdr.ScVal.scvVec([
  xdr.ScVal.scvSymbol("Delegated"),
  new Address(owner.publicKey()).toScVal(),
]);
const ruleIds = xdr.ScVal.scvVec([xdr.ScVal.scvU32(0)]); // the wallet's rule 0 ("default")

async function view(contract, fn, args) {
  const account = await server.getAccount(owner.publicKey());
  const tx = new TransactionBuilder(account, { fee: "100", networkPassphrase: NETWORK })
    .addOperation(Operation.invokeContractFunction({ contract, function: fn, args }))
    .setTimeout(60)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  return scValToNative(sim.result.retval);
}

const xlmBalance = async (who) =>
  Number(await view(XLM, "balance", [new Address(who).toScVal()])) / 1e7;
const isListed = (who) => view(REGISTRY, "is_listed", [new Address(who).toScVal()]);

/** Asks the wallet to send `AMOUNT` XLM to `to`. */
export const pay = (to, wallet = WALLET) =>
  walletCall(XLM, "transfer", [
    new Address(wallet).toScVal(),
    new Address(to).toScVal(),
    nativeToScVal(AMOUNT, { type: "i128" }),
  ], wallet);

/**
 * Makes the wallet call `contract.fn(args)`, signed the way a smart wallet
 * signs. Returns { ok: true, txHash, retval } or { ok: false, reason, events }.
 */
export async function walletCall(contract, fn, args, wallet = WALLET) {
  const build = async (auth) =>
    new TransactionBuilder(await server.getAccount(owner.publicKey()), {
      fee: "1000000",
      networkPassphrase: NETWORK,
    })
      .addOperation(Operation.invokeContractFunction({ contract, function: fn, args, auth }))
      .setTimeout(120)
      .build();

  // Step 1: dry run, to learn what the wallet must approve.
  const draft = await server.simulateTransaction(await build([]));
  if (rpc.Api.isSimulationError(draft)) return { ok: false, reason: draft.error };
  const walletEntry = draft.result.auth[0];
  const creds = walletEntry.credentials().address();
  const expiration = draft.latestLedger + 100;
  creds.signatureExpirationLedger(expiration);

  // Step 2: the exact thing being approved, as a 32-byte fingerprint.
  const payload = hash(
    xdr.HashIdPreimage.envelopeTypeSorobanAuthorization(
      new xdr.HashIdPreimageSorobanAuthorization({
        networkId: hash(Buffer.from(NETWORK)),
        nonce: creds.nonce(),
        signatureExpirationLedger: expiration,
        invocation: walletEntry.rootInvocation(),
      }),
    ).toXDR(),
  );

  // Step 3: the wallet's "signature": rule 0, approved by the owner.
  creds.signature(
    struct({
      signers: xdr.ScVal.scvMap([new xdr.ScMapEntry({ key: ownerSigner, val: xdr.ScVal.scvBytes(Buffer.alloc(0)) })]),
      context_rule_ids: ruleIds,
    }),
  );

  // Step 4: the owner's own approval of exactly this request. The owner is
  // also the transaction's sender, so the transaction signature covers it.
  const ownerEntry = new xdr.SorobanAuthorizationEntry({
    credentials: xdr.SorobanCredentials.sorobanCredentialsSourceAccount(),
    rootInvocation: new xdr.SorobanAuthorizedInvocation({
      function: xdr.SorobanAuthorizedFunction.sorobanAuthorizedFunctionTypeContractFn(
        new xdr.InvokeContractArgs({
          contractAddress: new Address(wallet).toScAddress(),
          functionName: "__check_auth",
          args: [
            struct({
              account: new Address(wallet).toScVal(),
              signature_payload: xdr.ScVal.scvBytes(payload),
              context_rule_ids: ruleIds,
            }),
          ],
        }),
      ),
      subInvocations: [],
    }),
  });

  // Step 5: run it again with the real approvals. This runs the wallet's
  // checks, including the Ruko Guard. If the Guard says no, we stop here.
  const tx = await build([walletEntry, ownerEntry]);
  const sim = await server.simulateTransaction(tx, undefined, "enforce");
  if (rpc.Api.isSimulationError(sim)) return { ok: false, reason: sim.error, events: sim.events ?? [], sim };

  // Step 6: send it for real.
  const ready = rpc.assembleTransaction(tx, sim).build();
  ready.sign(owner);
  const sent = await server.sendTransaction(ready);
  if (sent.status === "ERROR") return { ok: false, reason: JSON.stringify(sent.errorResult) };
  const done = await server.pollTransaction(sent.hash, { attempts: 30 });
  if (done.status !== "SUCCESS") return { ok: false, reason: `transaction ${done.status}`, txHash: sent.hash };
  return { ok: true, txHash: sent.hash, retval: done.returnValue, sim, done };
}

/** Which Guard error (if any) stopped it? Reads the network's step-by-step trace. */
function guardError(events) {
  for (const e of events) {
    const ev = e.event();
    if (!ev.contractId() || Address.contract(ev.contractId()).toString() !== GUARD) continue;
    const topics = ev.body().v0().topics().map((t) => { try { return String(scValToNative(t)); } catch { return ""; } });
    let data;
    try { data = scValToNative(ev.body().v0().data()); } catch { continue; }
    if (topics.includes("error") && Array.isArray(data) && data[0] === "failing with contract error") return data[1];
  }
  return null;
}

function explain(result) {
  switch (guardError(result.events ?? [])) {
    case 1: // RecipientListed
      return "the Ruko Guard asked the Registry, got YES (listed), and refused the payment (Guard error #1).";
    case 4: // HoldNotOver
      return "the owner asked to pay anyway, but the 12-hour hold is not over yet (Guard error #4).";
    default:
      return String(result.reason).split("\n")[0];
  }
}

const when = (unix) => new Date(Number(unix) * 1000).toLocaleString();

async function overrideStatus() {
  return view(HOLDS, "status", [new Address(WALLET).toScVal(), new Address(scammer).toScVal()]);
}

// ---------- the demo ----------
async function main() {
  const mode = process.argv[2];
  const pair = [new Address(WALLET).toScVal(), new Address(scammer).toScVal()];
  if (mode === "hold") {
    console.log("Owner asks to pay the listed address anyway (starts the 12-hour hold)...");
    const r = await walletCall(HOLDS, "request", pair);
    if (!r.ok) return console.log(`Failed: ${explain(r)}`);
    const o = scValToNative(r.retval);
    console.log(`Done: ${EXPLORER}/tx/${r.txHash}`);
    console.log(`Payments to ${scammer} stay blocked until ${when(o.unlocks_at)},`);
    console.log(`then are allowed until ${when(o.expires_at)}. Cancel any time: node demo.mjs cancel`);
    return;
  }
  if (mode === "cancel") {
    const r = await walletCall(HOLDS, "cancel", pair);
    return console.log(r.ok ? `Override cancelled: ${EXPLORER}/tx/${r.txHash}` : `Failed: ${explain(r)}`);
  }
  if (mode === "status") {
    const o = await overrideStatus();
    return console.log(o ? `Override: held until ${when(o.unlocks_at)}, then allowed until ${when(o.expires_at)}.` : "No override. Payments to the listed address are blocked.");
  }

  console.log("\nRUKO TESTNET DEMO");
  console.log("=================");
  console.log(`Wallet:   ${EXPLORER}/contract/${WALLET}`);
  console.log(`Registry: ${EXPLORER}/contract/${REGISTRY}\n`);
  console.log(`Wallet balance: ${await xlmBalance(WALLET)} XLM\n`);

  for (const [label, to] of [
    ["a normal address", friend],
    ["a listed scam address", scammer],
  ]) {
    console.log(`--- Paying 1 XLM to ${label} ---`);
    console.log(`To: ${to}`);
    const listed = await isListed(to);
    console.log(`Listed in the Ruko Registry? ${listed ? "YES" : "no"}`);
    if (listed) {
      const o = await overrideStatus();
      if (o) console.log(`Owner asked to pay anyway: held until ${when(o.unlocks_at)}, then allowed until ${when(o.expires_at)}.`);
    }
    const result = await pay(to);
    if (result.ok) {
      console.log(`Result: SENT. See it: ${EXPLORER}/tx/${result.txHash}`);
    } else {
      console.log(`Result: BLOCKED. ${explain(result)}`);
      console.log(`Guard: ${EXPLORER}/contract/${GUARD}`);
      console.log("Nothing was sent, and no fee was spent.");
    }
    console.log(`Wallet balance now: ${await xlmBalance(WALLET)} XLM\n`);
  }
}

// Run the demo only when this file is started directly (fees.mjs imports it).
if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((e) => {
    console.error("Demo failed:", e.message ?? e);
    process.exit(1);
  });
}
