// Ruko fee check (testnet).
//
// Measures what Ruko actions cost on Stellar testnet and prints a table:
//   a) 1 XLM payment from the Ruko demo wallet (Guard on)
//   b) the same from an identical wallet WITHOUT the Guard (to see what the Guard adds)
//   c) the blocked payment to a listed address (dry run only)
//   d) a Registry report
//   e) is_listed (read only)
//   f) a plain 1 XLM payment from a classic Stellar account
//
// Run:  cd scripts/demo && node fees.mjs
// Spends about 2 test XLM of payments plus small fees. Testnet only.

import { Address, Keypair, Operation, TransactionBuilder, rpc } from "@stellar/stellar-sdk";
import { execSync } from "node:child_process";
import { NETWORK, REGISTRY, XLM, friend, owner, pay, scammer, server, walletCall } from "./demo.mjs";

const NO_GUARD_WALLET = "CDSKRC6QSZD7PDGWTQY63WHYAYHL6J5STR2BB7X5QJW2GLZQEPUW36WY"; // same wallet code, no Guard
const EXPLORER = "https://stellar.expert/explorer/testnet";
const cli = (cmd) => execSync(`stellar ${cmd}`, { encoding: "utf8" }).trim();

/** Resource numbers from a dry run (simulation). */
function resources(sim) {
  if (!sim?.transactionData) return {};
  const data = sim.transactionData.build();
  const r = data.resources();
  const read = typeof r.diskReadBytes === "function" ? r.diskReadBytes() : r.readBytes();
  return {
    simFee: Number(sim.minResourceFee),
    cpu: r.instructions(),
    readBytes: read,
    writeBytes: r.writeBytes(),
    readEntries: r.footprint().readOnly().length + r.footprint().readWrite().length,
    writeEntries: r.footprint().readWrite().length,
  };
}

/** Simulate, sign and send a contract call from a normal account. */
async function sendFrom(kp, contract, fn, args) {
  const tx = new TransactionBuilder(await server.getAccount(kp.publicKey()), { fee: "100", networkPassphrase: NETWORK })
    .addOperation(Operation.invokeContractFunction({ contract, function: fn, args }))
    .setTimeout(120)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  const ready = rpc.assembleTransaction(tx, sim).build();
  ready.sign(kp);
  const sent = await server.sendTransaction(ready);
  const done = await server.pollTransaction(sent.hash, { attempts: 30 });
  if (done.status !== "SUCCESS") throw new Error(`${fn}: ${done.status}`);
  return { sim, done, txHash: sent.hash };
}

async function simulateOnly(contract, fn, args) {
  const tx = new TransactionBuilder(await server.getAccount(owner.publicKey()), { fee: "100", networkPassphrase: NETWORK })
    .addOperation(Operation.invokeContractFunction({ contract, function: fn, args }))
    .setTimeout(60)
    .build();
  return server.simulateTransaction(tx);
}

const charged = (done) => Number(done.resultXdr.feeCharged().toBigInt());
const rows = [];
const add = (what, { sim, done, txHash, note }) => rows.push({ what, ...resources(sim), fee: done ? charged(done) : null, txHash, note });

// a) Ruko wallet with the Guard
const a = await pay(friend);
if (!a.ok) throw new Error(`payment failed: ${a.reason}`);
add("1 XLM payment, Ruko wallet (Guard on)", a);

// b) same wallet code without the Guard
const b = await pay(friend, NO_GUARD_WALLET);
if (!b.ok) throw new Error(`no-guard payment failed: ${b.reason}`);
add("1 XLM payment, same wallet without Guard", b);

// c) blocked payment: stops at the dry run, never sent
const c = await pay(scammer);
add("1 XLM payment to a listed address (blocked)", { sim: c.sim, note: c.ok ? "NOT BLOCKED?!" : "blocked in dry run, not sent" });

// d) a Registry report (reporter-4 reports a fresh throwaway address, 1 of 3 reports, so nothing gets listed)
const reporter = Keypair.fromSecret(cli("keys show ruko-reporter-4"));
const throwaway = Keypair.random().publicKey();
const d = await sendFrom(reporter, REGISTRY, "report", [new Address(reporter.publicKey()).toScVal(), new Address(throwaway).toScVal()]);
add("Registry report (1 of 3)", d);

// e) is_listed, read only
const e = await simulateOnly(REGISTRY, "is_listed", [new Address(scammer).toScVal()]);
add("is_listed (read only)", { sim: e, note: "free to read; number shown is the fee if sent as a transaction" });

// f) classic payment from a normal account
const ftx = new TransactionBuilder(await server.getAccount(owner.publicKey()), { fee: "100", networkPassphrase: NETWORK })
  .addOperation(Operation.payment({ destination: friend, asset: (await import("@stellar/stellar-sdk")).Asset.native(), amount: "1" }))
  .setTimeout(120)
  .build();
ftx.sign(owner);
const fsent = await server.sendTransaction(ftx);
const fdone = await server.pollTransaction(fsent.hash, { attempts: 30 });
add("1 XLM classic payment (normal account)", { done: fdone, txHash: fsent.hash });

void XLM;
const xlm = (s) => (s == null ? "-" : `${s} (${(s / 1e7).toFixed(7)} XLM)`);
for (const r of rows) {
  console.log(`\n${r.what}`);
  console.log(`  fee charged:        ${xlm(r.fee)}`);
  console.log(`  dry-run resource fee: ${xlm(r.simFee)}`);
  console.log(`  CPU instructions:   ${r.cpu ?? "-"}`);
  console.log(`  read bytes / write bytes: ${r.readBytes ?? "-"} / ${r.writeBytes ?? "-"}`);
  console.log(`  ledger entries read / written: ${r.readEntries ?? "-"} / ${r.writeEntries ?? "-"}`);
  if (r.txHash) console.log(`  tx: ${EXPLORER}/tx/${r.txHash}`);
  if (r.note) console.log(`  note: ${r.note}`);
}
console.log("\nJSON:", JSON.stringify(rows));
