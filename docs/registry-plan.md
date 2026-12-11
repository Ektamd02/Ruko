# Registry contract: plan (week 2)

The Registry is Ruko's on-chain list of known scam addresses. The Guard
(built later) asks the Registry one question before a payment goes out:
"is this address listed?" If yes, the Guard blocks or holds the payment.

## The big rule: nobody owns the list

There is **no admin key**. No single person (not even us) can put an
address on the list or take it off. Instead:

- The Registry starts with **5 founding reporters** (test keys for now).
- Any reporter can **report** an address.
- An address becomes **listed** only once **3 different reporters** have
  reported it (3-of-N).

This way one mistaken, hacked or dishonest reporter cannot get an innocent
address listed on their own.

## What it stores

| Key | Where | Value | Why |
|-----|-------|-------|-----|
| `Reporters` | instance storage | `Vec<Address>` | The 5 founding reporters, set once at deploy. |
| `Threshold` | instance storage | `u32` (3) | How many reports it takes to list an address. |
| `Reports(Address)` | persistent storage | `Vec<Address>` | Which reporters have reported this address so far. |
| `Listed(Address)` | persistent storage | `u32` | Ledger number when it reached 3 reports. Present = listed. |

Persistent entries expire on Soroban unless their TTL is extended, so
`report` and `is_listed` extend the TTL of the entries they touch.

## Functions

| Function | Who can call | What it does |
|----------|--------------|--------------|
| `__constructor(reporters, threshold)` | runs once at deploy | Saves the 5 reporters and the threshold (3). Checks threshold is between 1 and the number of reporters. |
| `report(reporter, address)` | a reporter | `reporter.require_auth()`, checks they are on the reporters list, records their report once. When reports reach 3, marks the address listed and emits a `listed` event. Emits a `reported` event every time. |
| `is_listed(address) -> bool` | anyone | The question the Guard asks. Cheap and read-only. |
| `report_count(address) -> u32` | anyone | How many reporters have reported it so far. |
| `reporters() -> Vec<Address>` | anyone | Shows who the reporters are, so anyone can check. |

## Tests to write first

1. A new address is not listed.
2. One report: count is 1, still not listed.
3. Three different reporters report: now listed, and a `listed` event fired.
4. The same reporter reporting twice only counts once.
5. Someone who is not a reporter cannot report (the call fails).
6. The constructor rejects a threshold of 0 or more than the number of reporters.

## Later, not now

- Deposits (a reporter puts money down, lost for false reports). Moved out of the solo month.
- Un-listing an address flagged by mistake (also by 3-of-N, never by one key).
- Adding or removing reporters (again by vote, not by an admin).
- Listing all listed addresses (needs an index; skip until the website needs it).
