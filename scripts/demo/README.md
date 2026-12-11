# Ruko testnet demo

One command, two real payments from the Ruko demo wallet on Stellar testnet:

1. 1 XLM to a normal address: **sent** (prints the explorer link).
2. 1 XLM to an address listed in the Ruko Registry: **blocked** by the Ruko Guard. Nothing is sent and no fee is spent.

```bash
cd scripts/demo
npm install
node demo.mjs
```

Needs `stellar-cli` with these keys on the machine: `ruko-dev` (wallet owner, pays fees),
`ruko-test-friend` (normal recipient) and `ruko-test-scammer` (listed recipient).
The demo wallet must hold some test XLM.

How the signing works (smart wallets sign differently from normal accounts):
the script asks the network what the wallet must approve, builds the wallet's
OpenZeppelin `AuthPayload` (rule 0, owner `ruko-dev`) and the owner's approval of
that exact request, then re-runs the transaction with real checks. That run
includes the Guard. If the Guard says no, the script stops before sending.

Uses `@stellar/stellar-sdk` v16 (v17 changed its XDR API).
