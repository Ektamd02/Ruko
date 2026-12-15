# Running Ruko

## You need

- Rust (with `rustup`), plus the Soroban target: `rustup target add wasm32v1-none`
- `stellar-cli` (built with 30.0.1)
- Node.js 20 or newer (for the demo script)

## Build and test the contracts

```bash
stellar contract build   # turns each contract into a .wasm file
cargo test               # runs all tests on a pretend blockchain
```

Tests per contract:

| Contract | Tests | What they cover |
|----------|-------|-----------------|
| registry | 12 + 2 fuzz | listing at 3 of 5, counts once per reporter, outsiders refused, bad setup refused (threshold, duplicates, too many), stays alive (TTL) |
| guard | 19 + 2 fuzz | blocks transfer/transfer_from/approve/execute to a listed address and calls to a listed contract, allows normal ones and revoking approvals, install rules, only the wallet can run it, the 12h hold and 48h window, cancel |
| holds | 3 | hold times, cancel, only the wallet can ask |
| wallet | 6 | end to end with real signatures and a real token: normal payment works, listed blocked, no signature fails, without the Guard the scammer *can* be paid, the full 12h hold flow, and no wallet without signers |
| hello-world | 1 | practice contract |

The **fuzz tests** (`fuzz_test.rs` in registry and guard) don't follow one
hand-written story. They make up hundreds of random ones each run, using
[proptest](https://docs.rs/proptest): random reporter lists and thresholds,
random orders of reports from reporters and strangers, random payments
(transfer, transfer_from, approve, other calls, any amount, wrapped 0 to 3
times in `execute`), and random moments around the 12h hold. After every step
they check the rules still hold. If one breaks, proptest shrinks it to the
smallest failing example and prints it. Run only these with
`cargo test fuzz`. For a longer run: `PROPTEST_CASES=5000 cargo test fuzz`.

## Run the testnet demo

```bash
cd scripts/demo
npm install
node demo.mjs          # 1 XLM to a normal address (sent), 1 XLM to the listed address (blocked)
node demo.mjs hold     # owner asks to pay the listed address anyway: starts the 12h hold
node demo.mjs status   # when the hold ends and when the override expires
node demo.mjs cancel   # cancel the override
node fees.mjs          # measure what each action costs (see docs/fees.md)
```

The script uses keys saved by `stellar-cli` on the machine (`ruko-dev`,
`ruko-test-friend`, `ruko-test-scammer`). Contract addresses are at the top of
`scripts/demo/demo.mjs` and in [`DEPLOYMENTS.md`](../DEPLOYMENTS.md).

## Deploy your own copy (testnet)

```bash
# 1. Registry: reporters and how many reports it takes
stellar contract deploy --wasm target/wasm32v1-none/release/registry.wasm \
  --source-account <key> --network testnet --alias registry \
  -- --reporters '["G...","G...","G...","G...","G..."]' --threshold 3

# 2. Holds (no settings)
stellar contract deploy --wasm target/wasm32v1-none/release/holds.wasm \
  --source-account <key> --network testnet --alias holds

# 3. Guard: which Registry and Holds to use
stellar contract deploy --wasm target/wasm32v1-none/release/guard.wasm \
  --source-account <key> --network testnet --alias guard \
  -- --registry <REGISTRY_ID> --holds <HOLDS_ID>

# 4. A wallet with the Guard on its Default rule
stellar contract deploy --wasm target/wasm32v1-none/release/wallet.wasm \
  --source-account <key> --network testnet --alias my_wallet \
  -- --signers '[{"Delegated":"G...owner"}]' --policies '{"<GUARD_ID>":{"void":null}}'
```

Report an address (each of 3 reporters). The easier way is the reporter
helper in [`scripts/reporter`](../scripts/reporter/README.md):
`node report.mjs report <reporter-key> G...scam`. By hand:

```bash
stellar contract invoke --id registry --source-account <reporter-key> --network testnet --send=yes \
  -- report --reporter <reporter-key> --address G...scam
```

## How the demo script signs

Smart wallets don't sign like normal accounts, and plain
`stellar contract invoke` can't do it. For each wallet action, the script:

1. Does a dry run to learn exactly what the wallet must approve.
2. Builds the wallet's OpenZeppelin `AuthPayload`: rule 0, approved by the owner.
3. Adds the owner's approval of that exact request (`AuthDigestPreimage`).
4. Runs it again with real checks. This runs the Guard. If the Guard says no,
   it stops here and nothing is sent.
5. Sends it.

It uses `@stellar/stellar-sdk` v16, because v17 changed its XDR API.
