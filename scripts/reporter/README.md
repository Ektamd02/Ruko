# Ruko reporter helper

A small script for Registry reporters. It reports scam addresses and checks
where an address stands, so nobody has to type long `stellar contract invoke`
commands. It needs Node.js 18+ and [stellar-cli](https://developers.stellar.org/docs/tools/cli). No `npm install`.

```sh
cd scripts/reporter

# Is it listed? How many reports so far? (free, sends nothing)
node report.mjs check GAXNXRSB3K76YPP2NOTESTELXKI4PWT7DRTVQNVX4JDFTOATP6RGJCJR

# Is my key one of the reporters?
node report.mjs whoami ruko-reporter-1

# Report one address, or many from a file (one per line, # for notes)
node report.mjs report ruko-reporter-1 G...SCAM
node report.mjs report ruko-reporter-1 --file scams.txt
```

Before it sends anything, it checks that each address is valid, that your key
is a reporter, and shows how many reports each address already has. Then it
asks you to type `yes` (add `--yes` to skip the question in automated runs).
Addresses your key already reported come back as "already reported" and the
rest still go through.

Settings: `RUKO_REGISTRY=C...` uses another Registry, `RUKO_NETWORK=mainnet`
another network. The default is the current testnet Registry in
[`DEPLOYMENTS.md`](../../DEPLOYMENTS.md).
