#!/usr/bin/env node
// Ruko reporter helper.
//
// For reporters: report scam addresses to the Ruko Registry and check where
// an address stands, without typing long `stellar contract invoke` commands.
// It needs only Node.js 18+ and stellar-cli (no npm install).
//
//   node report.mjs check   <address>...              is it listed? how many reports?
//   node report.mjs report  <reporter-key> <address>... report one or more addresses
//   node report.mjs report  <reporter-key> --file scams.txt   one address per line
//   node report.mjs whoami  <reporter-key>             is this key a reporter?
//
// <reporter-key> is the name of a key saved in stellar-cli (`stellar keys ls`),
// e.g. ruko-reporter-1. The secret never leaves stellar-cli.
//
// Before reporting, it checks: the address looks valid, the key is a reporter,
// and how many reports each address has already. It asks you to type "yes"
// before sending, unless you add --yes.
//
// Testnet by default. Use another Registry with RUKO_REGISTRY=C... .

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline/promises";

const REGISTRY = process.env.RUKO_REGISTRY ?? "CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR";
const NETWORK = process.env.RUKO_NETWORK ?? "testnet";
const EXPLORER = `https://stellar.expert/explorer/${NETWORK}`;

// A Stellar address: G... (account) or C... (contract), 56 characters.
const looksValid = (a) => /^[GC][A-Z2-7]{55}$/.test(a);

function stellar(args, { quiet = false } = {}) {
  try {
    return execFileSync("stellar", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  } catch (e) {
    if (quiet) throw e;
    const msg = (e.stderr || e.message || "").toString().trim();
    throw new Error(friendly(msg));
  }
}

/** Turns Registry error numbers into plain words. */
function friendly(msg) {
  if (/Error\(Contract, #2\)/.test(msg)) return "this key is not one of the Registry's reporters (error #2)";
  if (/Error\(Contract, #3\)/.test(msg)) return "this reporter already reported this address (error #3)";
  if (/ENOENT/.test(msg)) return "stellar-cli is not installed or not on your PATH";
  return msg.split("\n").slice(-3).join(" ");
}

/** Read-only call: costs nothing, sends nothing. Any saved key can pay for the dry run. */
function view(fn, args, source) {
  const out = stellar(["contract", "invoke", "--id", REGISTRY, "--source-account", source,
    "--network", NETWORK, "--send=no", "--", fn, ...args]);
  return JSON.parse(out);
}

const keyAddress = (key) => stellar(["keys", "address", key]);

async function confirm(question) {
  if (process.argv.includes("--yes")) return true;
  const rl = createInterface({ input: process.stdin, output: process.stdout });
  const answer = await rl.question(`${question} Type yes to send: `);
  rl.close();
  return answer.trim().toLowerCase() === "yes";
}

function readAddresses(rest) {
  const i = rest.indexOf("--file");
  let list = rest.filter((a, j) => !a.startsWith("--") && (i === -1 || j !== i + 1));
  if (i !== -1) {
    list = list.concat(readFileSync(rest[i + 1], "utf8").split(/\r?\n/)
      .map((l) => l.replace(/#.*/, "").trim()).filter(Boolean));
  }
  const bad = list.filter((a) => !looksValid(a));
  if (bad.length) throw new Error(`not a valid Stellar address: ${bad.join(", ")}`);
  return [...new Set(list)];
}

function anyKey() {
  // A key to pay for read-only dry runs (nothing is sent).
  const keys = stellar(["keys", "ls"]).split("\n").map((s) => s.trim()).filter(Boolean);
  if (!keys.length) throw new Error("no keys in stellar-cli yet: run `stellar keys generate <name> --network testnet --fund`");
  return keys.includes("ruko-dev") ? "ruko-dev" : keys[0];
}

async function check(addresses) {
  const source = anyKey();
  for (const a of addresses) {
    const listed = view("is_listed", ["--address", a], source);
    const count = view("report_count", ["--address", a], source);
    console.log(`${listed ? "LISTED " : "not listed"}  ${count} report(s)  ${a}`);
  }
}

async function whoami(key) {
  const me = keyAddress(key);
  const reporters = view("reporters", [], key);
  console.log(reporters.includes(me)
    ? `${key} (${me}) is a reporter on this Registry.`
    : `${key} (${me}) is NOT a reporter on this Registry.`);
  return reporters.includes(me);
}

async function report(key, addresses) {
  if (!addresses.length) throw new Error("give at least one address to report");
  if (!(await whoami(key))) process.exit(1);
  const me = keyAddress(key);

  // Show how many reports each address has before anything is sent.
  const todo = [];
  for (const a of addresses) {
    if (a === me) { console.log(`skip ${a}: that's your own address`); continue; }
    const count = view("report_count", ["--address", a], key);
    todo.push({ a, count });
  }
  if (!todo.length) return;

  console.log(`\nAbout to report ${todo.length} address(es) to Registry ${REGISTRY} on ${NETWORK}:`);
  for (const t of todo) console.log(`  ${t.a}  (${t.count} report(s) so far)`);
  if (!(await confirm("\nEach report is public and permanent."))) {
    console.log("Nothing sent.");
    return;
  }

  for (const { a } of todo) {
    try {
      const out = stellar(["contract", "invoke", "--id", REGISTRY, "--source-account", key,
        "--network", NETWORK, "--send=yes", "--", "report", "--reporter", me, "--address", a]);
      const listed = view("is_listed", ["--address", a], key);
      console.log(`reported ${a}: now ${out} report(s)${listed ? ", LISTED (payments to it are now blocked)" : ""}`);
    } catch (e) {
      console.log(`could not report ${a}: ${e.message}`);
    }
  }
  console.log(`\nSee the reports: ${EXPLORER}/contract/${REGISTRY}`);
}

const [cmd, ...rest] = process.argv.slice(2);
try {
  if (cmd === "check" && rest.length) await check(readAddresses(rest));
  else if (cmd === "whoami" && rest[0]) await whoami(rest[0]);
  else if (cmd === "report" && rest[0]) await report(rest[0], readAddresses(rest.slice(1)));
  else {
    console.log(readFileSync(new URL(import.meta.url), "utf8").split("\n").slice(1, 21)
      .map((l) => l.replace(/^\/\/ ?/, "")).join("\n"));
    process.exit(cmd ? 1 : 0);
  }
} catch (e) {
  console.error(`Error: ${e.message}`);
  process.exit(1);
}
