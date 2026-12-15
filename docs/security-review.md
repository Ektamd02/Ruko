# Security self-review (2026-12-11)

A self-review of the Ruko contracts by the builder, **not an external audit**.
Get a professional audit before anything holds real money (mainnet).

Scope: `contracts/registry`, `contracts/guard`, `contracts/holds`,
`contracts/wallet`, at commit after "Security self-review". 41 tests pass.

## What was checked

For each contract: who can call each function, what happens with bad input,
storage lifetime (TTL), re-entry, ways around the check, and what happens when
a dependency fails.

## Found and fixed

| # | Contract | Finding | Risk | Fix | Test |
|---|----------|---------|------|-----|------|
| 1 | Registry | The same reporter could appear twice in the deploy list. With threshold 3, `[A, A, B]` could never list anything, and in general the real "N" would be smaller than it looks. | Medium | Constructor refuses duplicates (error #4). | `duplicate_reporters_are_rejected` |
| 2 | Registry | No limit on the number of reporters, so instance storage and the cost of each `report` could grow without bound. | Low | Max 20 reporters (error #5). | `too_many_reporters_are_rejected`, `max_reporters_is_allowed` |
| 3 | Registry, Guard, Holds | Contract instance TTL was only extended on some writes. If the Registry or Guard instance expired, the Guard (which fails closed) would stop **every** payment from every Ruko wallet. | Medium (availability) | `is_listed`, `enforce` and `request` now extend their contract's instance TTL. | `is_listed_keeps_registry_alive` |
| 4 | Guard | `approve(spender = scammer, amount = 0)`, which *removes* a scammer's spending rights, was blocked. Users must always be able to revoke. | Medium | Approvals of 0 are not checked. | `revoking_approval_from_listed_spender_is_allowed` |
| 5 | Guard | Only token recipients were checked. Calling a contract that is itself listed (a known drainer, a fake "claim airdrop") went through. | Medium | The called contract is checked too, including inside `execute`. | `calling_a_listed_contract_is_blocked`, `execute_into_a_listed_contract_is_blocked` |
| 6 | Wallet | A wallet could be deployed with **no signers** and only the Guard. OpenZeppelin allows a rule with only policies, which would let anyone act as that wallet as long as the Guard agrees. | High | Constructor refuses an empty signer list (error #1). | `wallet_without_signers_is_rejected` |
| 7 | Holds / Guard | The first "pay anyway" design put the request inside the Guard. It could never work, because the wallet's approval runs the Guard and Soroban forbids re-entry. Unit tests with mocked auth missed it. Found on testnet. | High (feature broken) | Moved into a separate Holds contract. End-to-end test with real signatures. | `wallet_override_after_12_hour_hold` |

## Checked and OK

- **Only the wallet can run its own Guard check.** `enforce` requires the
  smart account's own authorization, which it has only when the wallet itself
  calls the Guard. Test: `enforce_needs_the_wallets_own_approval`.
- **Only a reporter can report, once per address.** `require_auth` plus a
  membership check. Tests: `outsider_cannot_report`, `same_reporter_counts_once`.
- **Only the wallet can request or cancel an override.** Test: `only_the_wallet_can_request`.
- **Overrides are per wallet and per recipient.** Test: `override_is_per_wallet_and_recipient`.
- **Fail closed.** If the Registry or Holds can't be reached, the Guard's call
  fails and so does the payment.
- **Nested payments.** A token transfer triggered inside another contract still
  needs the wallet's authorization, so it appears in the wallet's auth contexts
  and is checked by the Guard.
- **Muxed recipients** are checked by their underlying address.
- **Malformed calls** (missing arguments) don't panic in a way that lets money
  out. Test: `malformed_transfer_args_do_not_panic`.
- **No admin keys or upgrade functions** anywhere, so there's no key that can
  change the rules later.
- **Integer overflow:** `overflow-checks = true` in the release profile.
  Timestamps are `u64`.

## Known limitations (by design for now, or planned later)

| Limitation | Why it matters | Plan |
|------------|----------------|------|
| **A stolen wallet key can remove the Guard** from the wallet's rule (OpenZeppelin rule management is approved through the same Default rule), with no delay. | The hold protects against pressure scams, not against a fully stolen key. | A time lock on rule changes (planned, in the grant scope). The Guard must also sit on any rule that can change the Guard. |
| **A stolen key can request an override and wait 12 hours.** | The hold buys time, but only helps if someone notices. | Notifications and a watcher service (later). |
| **Listing is permanent.** There is no un-listing yet. | A wrongly listed address stays listed. The owner can still pay it after the 12-hour hold. | Disputes and un-listing by reporter vote (planned, in the grant scope). |
| **Reporters are fixed at deploy.** | No way to add, remove or rotate a compromised reporter. | Reporter changes by vote, plus stake and slashing (planned). |
| **Fail closed means availability matters.** If Stellar RPC or the Registry is unreachable, payments stop. | Safer than failing open, but users can get stuck. | Monitoring and TTL upkeep (see below). |
| **Only standard token functions are understood** (`transfer`, `transfer_from`, `approve`, `execute`). A custom contract that moves the wallet's funds without needing the wallet's auth isn't covered (and can't move them anyway). A DEX swap with a separate `to` argument isn't checked yet. | Coverage gaps for non-standard flows. | Add known DEX/router patterns later. |
| **Timestamps come from ledger close time.** | Validators agree on it within seconds; fine for a 12-hour hold. | None needed. |

## Operational notes

- **TTL upkeep:** contract instances and records are kept alive by normal use.
  A quiet contract can still expire after about 30 days without activity. Anyone
  can restore it and extend its TTL with `stellar contract extend` /
  `stellar contract restore`. Add a monthly check before mainnet.
- **Testnet contracts redeployed on 2026-12-15 from this fixed code.** The
  2026-12-11 contracts (which predated these fixes) are retired. See
  [`DEPLOYMENTS.md`](../DEPLOYMENTS.md).

## Before mainnet

1. Professional audit (OpenZeppelin `stellar-accounts` is already audited by
   its authors. Ruko's own contracts are not).
2. Time lock on rule changes, disputes, reporter rotation (grant scope).
3. Redeploy from audited code, and record the wasm hashes in `DEPLOYMENTS.md`.
