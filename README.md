# Ruko

**Stops your payment before it reaches a scammer.**

Ruko is built on Stellar (Soroban smart contracts). Before your smart wallet
sends money, Ruko checks the recipient against a shared, on-chain list of
known scam addresses. If the address is listed, the payment is **blocked**.
If you really mean it, you can ask to pay anyway: Ruko **holds** the payment
for 12 hours first, giving you time to stop it.

Status: working on Stellar **testnet**.

## The parts

| Part | What it does |
|------|--------------|
| [Registry](contracts/registry) | The scam list. **No admin**: an address is listed only when 3 of 5 independent reporters report it. Anyone can check `is_listed`. |
| [Guard](contracts/guard) | A smart-wallet policy (OpenZeppelin `stellar-accounts`). Before the wallet approves a payment, the Guard asks the Registry. Listed means blocked. |
| [Holds](contracts/holds) | "I still want to pay." Starts a 12-hour hold, then allows payments to that address for 48 hours. Can be cancelled any time. |
| [Wallet](contracts/wallet) | A Ruko smart wallet (OpenZeppelin smart account) with the Guard installed. |

## See it work

```bash
cd scripts/demo && npm install && node demo.mjs
```

```
--- Paying 1 XLM to a normal address ---
Listed in the Ruko Registry? no
Result: SENT.

--- Paying 1 XLM to a listed scam address ---
Listed in the Ruko Registry? YES
Result: BLOCKED. the Ruko Guard asked the Registry, got YES (listed), and refused the payment.
Nothing was sent, and no fee was spent.
```

## Docs

- [How it works](docs/how-it-works.md): each contract, the flows, error codes and design decisions
- [Running it](docs/running-it.md): build, test, deploy, and the demo
- [Deployments](DEPLOYMENTS.md): every testnet contract and key transaction
- [Security self-review](docs/security-review.md)
- [Fees: what Ruko costs to use](docs/fees.md)
- [Registry design](docs/registry-plan.md)

## Layout

```
contracts/registry   scam-address list (3 of N reporters, no admin)
contracts/guard      smart-wallet policy that blocks payments to listed addresses
contracts/holds      12-hour hold for "pay anyway" requests
contracts/wallet     Ruko smart wallet (OpenZeppelin smart account)
contracts/hello-world  practice contract
scripts/demo         testnet demo script
docs/                how it works, running it, plans
```

## Build and test

```bash
stellar contract build
cargo test
```

Needs Rust with the `wasm32v1-none` target and `stellar-cli`.
