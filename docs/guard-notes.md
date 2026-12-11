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
| `execute(target, fn, args)` on a smart account | looks inside and checks the wrapped call |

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

## Ruko Wallet (`contracts/wallet`)

An OpenZeppelin smart account with one Default rule (signers + the Guard).
It has no `execute` function on purpose. End-to-end tests in
`contracts/wallet/src/test.rs` use real signatures (no shortcuts) and a real
token: paying a normal address works, paying a listed address is blocked and
no money moves, no owner signature means nothing moves, and the same wallet
without the Guard *can* pay the scammer (proving it is the Guard that blocks).

## Next

1. W4 testnet demo script: sign smart-account auth entries (pin
   smart-account-kit to the stellar-accounts 0.8.0 signing digest) and make a
   real payment from the demo wallet, once to a normal address and once to the
   listed address.
2. Stretch: 12h hold instead of only block.
3. Make sure the Guard is on every money-moving rule, including rules that
   change the Guard itself.
