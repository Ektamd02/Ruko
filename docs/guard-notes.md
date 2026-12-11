# Guard v0: notes

The Guard is an OpenZeppelin smart-account **policy** (`stellar-accounts` 0.8.0).
Code: `contracts/guard`.

## What it does

When a smart account is about to act, it calls the Guard's `enforce`. The Guard
looks for a recipient in standard token calls and asks the Registry
`is_listed(recipient)`. If the answer is yes, it panics, which stops the whole
transaction.

| Token call | Who is checked |
|------------|----------------|
| `transfer(from, to, amount)` | `to` (muxed addresses are checked by their real address) |
| `transfer_from(spender, from, to, amount)` | `to` |
| `approve(from, spender, amount, expiry)` | `spender` |

Any other call is allowed. If the Registry can't be reached, the call fails, so
the payment is stopped (fail closed).

## Important setup rule

A policy only runs on the context rules it is attached to. **Install the Guard
on every context rule that can move money** (the Default rule and any
CallContract rule for a token), or a payment could go out through a rule
without it.

## Version note

OpenZeppelin `stellar-accounts` 0.8.0 needs `soroban-sdk` 28, so the whole
workspace moved from 29 to 28 on 2026-12-11. The Registry already on testnet
was built with 29; its functions are the same.

## Next

1. End-to-end test with a real OpenZeppelin smart account (signer + Guard
   installed on its rule) making a real token transfer.
2. Deploy the Guard to testnet, pointed at the live Registry.
3. Later: "hold" instead of only "block" (e.g. a delay before the payment).
