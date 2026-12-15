# Ruko testnet demo

Real payments from the Ruko demo wallet on Stellar testnet.

```bash
cd scripts/demo
npm install
node demo.mjs          # 1 XLM to a normal address: SENT. 1 XLM to the listed address: BLOCKED.
node demo.mjs hold     # owner asks to pay the listed address anyway (starts the 12-hour hold)
node demo.mjs status   # when the hold ends and when the override expires
node demo.mjs cancel   # cancel the override
node fees.mjs          # measure fees (results in docs/fees.md)
```

After `hold`, running `node demo.mjs` again during the 12 hours still shows
BLOCKED (Guard error #4). After 12 hours, the payment to that address goes
through, for 48 hours.

Needs `stellar-cli` with these keys on the machine: `ruko-dev` (wallet owner,
pays fees), `ruko-test-friend` (normal recipient) and `ruko-test-scammer`
(listed recipient). The demo wallet must hold some test XLM.

How the signing works: see [docs/running-it.md](../../docs/running-it.md#how-the-demo-script-signs).
