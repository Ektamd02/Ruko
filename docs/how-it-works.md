# How Ruko works

Ruko stops a payment before it reaches a known scam address. It has four
Soroban contracts on Stellar. Everything here is on **testnet** for now.

```
  You (wallet owner)
        │ sign a payment
        ▼
  ┌──────────────┐   "can I approve this?"   ┌─────────┐  "is this address listed?"  ┌──────────┐
  │ Ruko Wallet  │ ────────────────────────▶ │  Guard  │ ──────────────────────────▶ │ Registry │
  │ (smart       │ ◀──────────────────────── │ (policy)│ ◀────────────────────────── │ (no      │
  │  account)    │    yes / NO (blocked)     └─────────┘          yes / no           │  admin)  │
  └──────────────┘                                │                                  └──────────┘
                                                  │ "did the owner ask to pay anyway,
                                                  │  and is the 12h hold over?"
                                                  ▼
                                             ┌─────────┐
                                             │  Holds  │
                                             └─────────┘
```

## 1. Registry: the scam list (`contracts/registry`)

- **Nobody owns the list. There is no admin key.**
- It starts with a fixed group of **reporters** (5 test keys for now), set once
  at deploy.
- `report(reporter, address)`: a reporter says "this address is a scam". Each
  reporter counts once per address. People who aren't reporters are refused.
- When **3 different reporters** have reported the same address, it becomes
  **listed** and a `listed` event is published.
- `is_listed(address)`: anyone can ask. This is what the Guard asks.
- `report_count(address)` and `reporters()` let anyone check the count so far
  and who the reporters are.

Why 3 of 5: one mistaken, hacked or dishonest reporter can't get an innocent
address listed alone.

| Error | Meaning |
|-------|---------|
| #1 BadThreshold | Deployed with a threshold of 0 or more than the number of reporters |
| #2 NotAReporter | The caller isn't on the reporters list |
| #3 AlreadyReported | This reporter already reported this address |
| #4 DuplicateReporter | The same reporter appears twice in the deploy list |
| #5 TooManyReporters | More than 20 reporters |

## 2. Guard: the payment check (`contracts/guard`)

An OpenZeppelin smart-account **policy** (`stellar-accounts` 0.8.0). Every
time the wallet is about to approve something, it asks the Guard (`enforce`).

The Guard checks the contract being called (calling a listed contract, such as a known drainer, is blocked), and who would receive money:

| Call | Who is checked |
|------|----------------|
| `transfer(from, to, amount)` | `to` (muxed addresses by their real address) |
| `transfer_from(spender, from, to, amount)` | `to` |
| `approve(from, spender, amount, expiry)` | `spender` (handing a scammer spending rights is blocked; setting it back to 0 is always allowed) |
| `execute(target, fn, args)` on a smart account | looks inside the wrapped call |

Then it asks the Registry `is_listed(recipient)`:

- **Not listed:** allowed.
- **Listed:** blocked, unless the owner asked to pay anyway and the 12-hour
  hold is over (see Holds).
- **Registry can't be reached:** the check fails, so the payment is stopped
  (fail closed).

Any other call (checking a balance, changing settings) is allowed.

| Error | Meaning |
|-------|---------|
| #1 RecipientListed | Payment to a listed address. Blocked. |
| #2 NotInstalled | This wallet/rule never installed the Guard |
| #3 AlreadyInstalled | Installed twice on the same rule |
| #4 HoldNotOver | The owner asked to pay anyway, but the 12-hour hold isn't over |

**Setup rule:** a policy only runs on the wallet rules it is attached to.
Install the Guard on **every rule that can move money**, including the
Default rule and any rule that can change the Guard settings. Otherwise a
payment could leave through a rule without it.

## 3. Holds: "I still want to pay" (`contracts/holds`)

Sometimes an address gets listed by mistake, or the owner really means it.
So Ruko **holds** instead of refusing forever:

1. The owner calls `request(wallet, recipient)`. Their wallet has to approve
   this, like any other action.
2. For **12 hours**, payments to that address are still blocked (Guard error
   #4). This gives the owner, or someone helping them, time to notice and
   `cancel` if a scammer is pressuring them or has stolen a key.
3. After 12 hours, payments to that address are allowed for **48 hours**.
4. Then the override expires and the address is blocked again.

`status(wallet, recipient)` shows when it unlocks and expires. Overrides are
per wallet and per recipient.

Why a separate contract: the owner's request has to be approved by their
wallet, and that approval runs the Guard. A Soroban contract can't be called
again while it is already running (no re-entry), so the request can't live
inside the Guard.

## 4. Ruko Wallet (`contracts/wallet`)

An OpenZeppelin smart account. At deploy it creates one **Default** rule:
these signers must approve, and these policies (the Guard) must also say yes.
It refuses to be created with no signers. It has **no `execute` function** on purpose, so the only way to move money is
a normal signed call that goes through the rules. Rule management
(add/remove signers, policies, rules) comes from OpenZeppelin's
`SmartAccount` and also needs the wallet's approval.

## Design decisions

- **No admin anywhere.** The Registry has fixed reporters and a 3-of-N
  threshold. The Guard and Holds have no owner.
- **Fail closed.** If the Guard can't check, the payment doesn't go.
- **Block, then hold.** Blocked by default. The owner can override, but only
  after a 12-hour hold, and only for 48 hours.
- **soroban-sdk 28** across the workspace, to match OpenZeppelin
  `stellar-accounts` 0.8.0.

## Security

See the [security self-review](security-review.md): what was checked, what was fixed, and known limitations.

## Not built yet (later, after the solo month)

Reporter deposits, disputes and slashing, vouching, a passkey web app, a
24-hour lock on rule changes, the `ruko-check` SDK for other wallets, and
importing existing scam lists (e.g. from StellarExpert).
