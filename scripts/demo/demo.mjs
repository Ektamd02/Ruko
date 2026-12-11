// Ruko testnet demo.
//
// Makes two REAL payments from the Ruko demo wallet on Stellar testnet:
//   1. 1 XLM to a normal address  -> goes through
//   2. 1 XLM to a listed scam address -> blocked by the Ruko Guard
//
// Run:  cd scripts/demo && npm install && node demo.mjs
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

// ---------- settings ----------
const RPC_URL = "https://soroban-testnet.stellar.org";
const NETWORK = Networks.TESTNET;
const WALLET = "CBFG6JFQRPMN7T472GEXXPHX7ZHMAXILSCSWPJ57LFBFXPT2YEDZ7VOU"; // Ruko demo wallet
const REGISTRY = "CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR"; // Ruko Registry
const GUARD = "CBHUOGEUUTPJ23CRFBJDEGZJVGJVJ7IWPI7BEN53CLEYSHJR5C4HIYT3"; // Ruko Guard
const XLM = Asset.native().contractId(NETWORK); // the XLM token contract
const AMOUNT = 10_000_000n; // 1 XLM (XLM has 7 decimals)
const EXPLORER = "https://stellar.expert/explorer/testnet";

const cli = (cmd) => execSync(`stellar ${cmd}`, { encoding: "utf8" }).trim();
const owner = Keypair.fromSecret(cli("keys show ruko-dev"));
const friend = cli("keys address ruko-test-friend");
const scammer = cli("keys address ruko-test-scammer");
const server = new rpc.Server(RPC_URL);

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

/**
 * Asks the wallet to send `AMOUNT` XLM to `to`, signed the way a smart wallet
 * signs. Returns { ok: true, txHash } or { ok: false, reason }.
 */
async function pay(to) {
  const args = [
    new Address(WALLET).toScVal(),
    new Address(to).toScVal(),
    nativeToScVal(AMOUNT, { type: "i128" }),
  ];
  const build = async (auth) =>
    new TransactionBuilder(await server.getAccount(owner.publicKey()), {
      fee: "1000000",
      networkPassphrase: NETWORK,
    })
      .addOperation(Operation.invokeContractFunction({ contract: XLM, function: "transfer", args, auth }))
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
          contractAddress: new Address(WALLET).toScAddress(),
          functionName: "__check_auth",
          args: [
            struct({
              account: new Address(WALLET).toScVal(),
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
  if (rpc.Api.isSimulationError(sim)) return { ok: false, reason: sim.error, events: sim.events ?? [] };

  // Step 6: send it for real.
  const ready = rpc.assembleTransaction(tx, sim).build();
  ready.sign(owner);
  const sent = await server.sendTransaction(ready);
  if (sent.status === "ERROR") return { ok: false, reason: JSON.stringify(sent.errorResult) };
  const done = await server.pollTransaction(sent.hash, { attempts: 30 });
  if (done.status !== "SUCCESS") return { ok: false, reason: `transaction ${done.status}`, txHash: sent.hash };
  return { ok: true, txHash: sent.hash };
}

/** Was it the Ruko Guard that said no? Reads the network's step-by-step trace. */
function blockedByGuard(events) {
  return events.some((e) => {
    const ev = e.event();
    if (!ev.contractId() || Address.contract(ev.contractId()).toString() !== GUARD) return false;
    const topics = ev.body().v0().topics().map((t) => { try { return String(scValToNative(t)); } catch { return ""; } });
    let data;
    try { data = scValToNative(ev.body().v0().data()); } catch { return false; }
    // The Guard's error #1 is "RecipientListed".
    return topics.includes("error") && Array.isArray(data) && data[0] === "failing with contract error" && data[1] === 1;
  });
}

function explain(result) {
  if (blockedByGuard(result.events ?? [])) {
    return "the Ruko Guard asked the Registry, got YES (listed), and refused the payment (Guard error #1, RecipientListed).";
  }
  return String(result.reason).split("\n")[0];
}

// ---------- the demo ----------
async function main() {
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
    console.log(`Listed in the Ruko Registry? ${(await isListed(to)) ? "YES" : "no"}`);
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

main().catch((e) => {
  console.error("Demo failed:", e.message ?? e);
  process.exit(1);
});
