# Registry contract: plan (week 2)

The Registry is Ruko's on-chain list of known scam addresses. The Guard
(built later) asks the Registry one question before a payment goes out:
"is this address on the list?" If yes, the Guard blocks or holds the payment.

## What it stores

| Key | Where | Value | Why |
|-----|-------|-------|-----|
| `Admin` | instance storage | `Address` | The one account allowed to change the list (us, for now). |
| `Flagged(Address)` | persistent storage | `Entry { reason: u32, added_at: u32 }` | One record per scam address. `reason` is a simple code (1 = phishing, 2 = fake support, 3 = impersonation, ...). `added_at` is the ledger number. |

Persistent entries expire on Soroban unless their TTL is extended, so
`add` and `is_flagged` extend the entry's TTL.

## Functions

| Function | Who can call | What it does |
|----------|--------------|--------------|
| `__constructor(admin)` | runs once at deploy | Saves the admin. |
| `add(address, reason)` | admin only | Puts an address on the list. Emits an `added` event. |
| `remove(address)` | admin only | Takes an address off the list (for mistakes). Emits a `removed` event. |
| `is_flagged(address) -> bool` | anyone | The question the Guard asks. Cheap and read-only. |
| `get(address) -> Option<Entry>` | anyone | Full record, for wallets and the website. |
| `set_admin(new_admin)` | admin only | Hand over control later (e.g. to a multisig). |

"Admin only" means the function calls `admin.require_auth()`, so the
transaction must be signed by the admin key.

## Tests to write first

1. A new address is not flagged.
2. Admin adds an address, then it is flagged, and `get` returns the reason.
3. Someone who is not the admin cannot add (the call fails).
4. Admin removes an address, then it is no longer flagged.
5. Adding the same address twice just updates the record.

## Later, not now

- More than one reporter, with votes or a reputation score.
- Appeals for addresses flagged by mistake.
- Listing all flagged addresses (needs an index; skip until the website needs it).
