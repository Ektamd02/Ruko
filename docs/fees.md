# What Ruko costs to use (testnet fees)

Measured on Stellar **testnet** on 2026-12-15, with the contracts in
[`DEPLOYMENTS.md`](../DEPLOYMENTS.md). Re-run any time:

```bash
cd scripts/demo && node fees.mjs
```

## In plain English

- **The Guard adds about 0.0002 XLM to each payment.** A 1 XLM payment from a
  Ruko wallet cost **0.0012767 XLM** in fees. The same wallet without the Guard
  cost **0.0010969 XLM**.
- **A blocked payment costs nothing.** The wallet does a dry run first. When the
  Guard says no, the payment is never sent, so no fee is paid.
- **Checking an address (`is_listed`) is free.** Apps read it with a dry run, the
  same way a website looks something up. It is never sent as a transaction.
- **A report costs about 0.028 XLM.** Most of that is rent: each report saves a
  new record on the blockchain and pays for about 30 days of storage up front.
  Reporters pay this, not wallet owners.
- **A smart wallet costs more than a normal account.** A plain Stellar payment
  from a normal account costs 0.00001 XLM. Any smart wallet (Ruko or not) costs
  about 100 times that, because it runs code to check the signature. This is the
  price of smart wallets in general, not of Ruko.
- **The Guard roughly doubles the computing work** (about 1.6 million extra CPU
  instructions), but it is still far below Soroban's per-transaction limit, and
  the fee stays tiny.

## The numbers

1 XLM = 10,000,000 stroops. "Fee charged" is what the network actually took.
"Dry-run fee" is the most it could have cost, worked out before sending (the
unused part is refunded).

| Action | Fee charged | Dry-run fee | CPU instructions | Read / write bytes | Ledger entries read / written |
|--------|-------------|-------------|------------------|--------------------|-------------------------------|
| (a) 1 XLM payment, Ruko wallet (Guard on) | 12,767 stroops (0.0012767 XLM) | 17,743 | 3,008,220 | 144 / 440 | 16 / 3 |
| Same payment, identical wallet **without** Guard | 10,969 stroops (0.0010969 XLM) | 15,945 | 1,403,514 | 144 / 440 | 8 / 3 |
| **What the Guard adds** | **+1,798 stroops (+0.00018 XLM)** | +1,798 | +1,604,706 | 0 / 0 | +8 / 0 |
| (b) 1 XLM payment to a listed address | **0 (blocked in the dry run, never sent)** | - | - | - | - |
| (c) Registry report (1 of 3) | 277,854 stroops (0.0277854 XLM) | 323,676 | 613,215 | 0 / 184 | 3 / 1 |
| (c) The 3rd report (the one that lists the address) | 273,895 stroops (0.0273895 XLM) | - | - | - | - |
| (d) `is_listed` | **free** (read with a dry run). If sent as a transaction: 6,683 stroops | 6,683 | 509,444 | 0 / 0 | 3 / 0 |
| Plain 1 XLM payment, normal account | 100 stroops (0.00001 XLM) | - | - | - | - |

The Guard's 8 extra ledger reads are the Guard contract, the Registry, the Holds
contract and their code, plus the "is this address listed?" and "is there an
override?" records.

Transactions: [Guard payment](https://stellar.expert/explorer/testnet/tx/30f6fba9ff41210259ed14729888eca0f45000c7d1c34ba73093026baa5c4512),
[no-Guard payment](https://stellar.expert/explorer/testnet/tx/771151094ec258bb798177fc49764257f6af315c5460b6be02c6400b7156f01f),
[report](https://stellar.expert/explorer/testnet/tx/5d49252992a0c9e5a82f9801eeb4469ee4ecc30e823621ba92ad22960a86a500),
[3rd report](https://stellar.expert/explorer/testnet/tx/7d16e7bd49f0a33692d010977cad10691b4c59ac36350d7eae5880725a0676c0),
[classic payment](https://stellar.expert/explorer/testnet/tx/447f52447f4c560cb76b5cb1e17fa1c42df6d4b71ebd3713ec425077efa8d89f).
Each was measured twice and gave the same numbers.

## One thing to know: the first call pays the rent

Contracts on Stellar pay "rent" to stay stored. Ruko's contracts top up their
own rent to about 30 days whenever it drops below about 7 days. Whoever makes
the call at that moment pays the top-up. Right after deployment, the first calls
paid it:

- First report on the new Registry: 4.36 XLM ([tx](https://stellar.expert/explorer/testnet/tx/cec6d3ff73906b83444166d41ef992558cb0befd7d371cbad91cd0a2d4060b32))
- First payment from the new demo wallet (also topped up the Guard, Holds and Registry): 8.29 XLM ([tx](https://stellar.expert/explorer/testnet/tx/19fb137ce9119a314aa444e1d51bc0029ff113cdba191557513f7eb79f2a70a8))

After that, payments went back to about 0.0013 XLM. On mainnet these top-ups
will happen about once every 3 weeks per contract. Before mainnet:

1. Check the mainnet rent price, which is not the same as testnet.
2. Have the Ruko team pay the top-ups on a schedule (`stellar contract extend`),
   so a random user's payment never carries the cost.

## Caveats

- Testnet fees can differ from mainnet. The CPU and byte numbers are the same
  on both.
- Fees go up when the network is busy (a higher "inclusion fee"). These were
  measured on a quiet network, at the 100-stroop minimum.
