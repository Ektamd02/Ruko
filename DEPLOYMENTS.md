# Ruko deployments

Every contract we have put on a Stellar network. Testnet only so far.

## Current (testnet): use these

Redeployed 2026-12-15 from the security-fixed code (see [`docs/security-review.md`](docs/security-review.md)). All 41 tests passed before deploying.

| Contract | Contract ID | What it is |
|----------|-------------|------------|
| Registry | [`CA3QNE6I76ZFDI4MHIKPLDULDDEQWF4HOEWXVJZXAXDUVSQU67YNKN4L`](https://stellar.expert/explorer/testnet/contract/CA3QNE6I76ZFDI4MHIKPLDULDDEQWF4HOEWXVJZXAXDUVSQU67YNKN4L) | Scam-address list. 5 test reporters (`ruko-reporter-1..5`), 3 reports to list. |
| Holds | [`CBK6UIVMTZEWTMSTF7OZ6WYJ4FTLWWR75MDHEAHUAUACEFDC33X56EQ5`](https://stellar.expert/explorer/testnet/contract/CBK6UIVMTZEWTMSTF7OZ6WYJ4FTLWWR75MDHEAHUAUACEFDC33X56EQ5) | Where an owner asks to pay a listed address anyway (12h hold, then 48h window). |
| Guard | [`CD4W7VK2KFXG4EQTGYYQAA5VQMBFGGKCT6GUARIPM3GFHSCB7NJ4ABJF`](https://stellar.expert/explorer/testnet/contract/CD4W7VK2KFXG4EQTGYYQAA5VQMBFGGKCT6GUARIPM3GFHSCB7NJ4ABJF) | Smart-wallet policy. Checks the Registry above and the Holds above. |
| Demo wallet (`ruko_wallet_demo`) | [`CCOGMRA53HIQ7ZZUFTF7XT37HSN77QIITSJZX7WMR3337JI3BAUDZBZP`](https://stellar.expert/explorer/testnet/contract/CCOGMRA53HIQ7ZZUFTF7XT37HSN77QIITSJZX7WMR3337JI3BAUDZBZP) | Ruko Wallet. Owner `ruko-dev`, Guard on its Default rule. Funded with 50 test XLM. |
| Comparison wallet (`ruko_wallet_noguard`) | [`CDSKRC6QSZD7PDGWTQY63WHYAYHL6J5STR2BB7X5QJW2GLZQEPUW36WY`](https://stellar.expert/explorer/testnet/contract/CDSKRC6QSZD7PDGWTQY63WHYAYHL6J5STR2BB7X5QJW2GLZQEPUW36WY) | Same wallet code with **no** Guard. Only used by [`docs/fees.md`](docs/fees.md) to measure what the Guard adds. |
| Hello World | [`CALDRMSUSDZQB5LD5L6WVE3WMEYLZKPCMN2FIZXOOTNVNJ37FKEHP3K6`](https://stellar.expert/explorer/testnet/contract/CALDRMSUSDZQB5LD5L6WVE3WMEYLZKPCMN2FIZXOOTNVNJ37FKEHP3K6) | First practice contract. |

### Wasm hashes (sha256 of the uploaded `.wasm`)

Anyone can rebuild with `stellar contract build` and compare.

| Contract | Wasm hash |
|----------|-----------|
| registry.wasm | `9b72929f5919147d5cad0b8be578fe0cf09fb21734d61b1acad0dd11647e3c91` |
| holds.wasm | `2749d7a4079462b58663f2d2ad44f3099a8a5229bae2ef32644cc98bb1b716cb` |
| guard.wasm | `76370042a9f3e6ded0c9a0ec7f15770be9d2ad4f7243b3e37d9c83d5e42699e0` |
| wallet.wasm | `e0846a1b9c963214e83a16d3452546a3d58095804983e1e27543f85f0f97f409` |

## Test accounts (testnet only)

| Key alias (stellar-cli) | Address | Role |
|-------------------------|---------|------|
| ruko-dev | `GBUBT5XTM6DUSZ4UDHTHO7FWE63QOTM2T4XUI2CBDC5YZYO4EJBHTEFK` | Deployer, demo wallet owner, pays fees |
| ruko-reporter-1 | `GD6RAJA3VEPIVWGAH6N5LWNXVWA4NQ53BWANTTPQMV66CSS2YXU24ZK7` | Registry reporter |
| ruko-reporter-2 | `GBOHHASLM3B4WTDPTL62KH2BW7QEFDIC6OLGVHYLG247AM5O7MNHGLSK` | Registry reporter |
| ruko-reporter-3 | `GA57OI6JEKQNKTEFFITQO2XVPZG32P2CBWUDOTOQSEUTSEHHQF4GRWD6` | Registry reporter |
| ruko-reporter-4 | `GDBOZTPV2IRMYEILRKZITTOK4ZKOZCIGE6D2P6TW4PU6AYNHUKW2EL3S` | Registry reporter |
| ruko-reporter-5 | `GAVGCNEA4DVRZRA5RGPSP77WFW7GM32KUCAFQKDAXEG5PDICU5WDS6RZ` | Registry reporter |
| ruko-test-scammer | `GAXNXRSB3K76YPP2NOTESTELXKI4PWT7DRTVQNVX4JDFTOATP6RGJCJR` | Pretend scam address (listed) |
| ruko-test-friend | `GCYIJCPZAA3Q3P6GT7HDNJQ4JNPE3FRWTAHWGOFRLS6V5PYZMV3TW527` | Normal recipient for the demo |

Secret keys stay on the developer's machine (`~/.config/stellar`), never in the repo.

## Key transactions (2026-12-15 contracts)

- Pretend scam address reported by reporters 1, 2 and 3: [report 1](https://stellar.expert/explorer/testnet/tx/cec6d3ff73906b83444166d41ef992558cb0befd7d371cbad91cd0a2d4060b32), [report 2](https://stellar.expert/explorer/testnet/tx/ccc778d69777cb2b40f55c8c93b6b2a73e54f428f3b96683eb2d9747f0e91562), [report 3: listed](https://stellar.expert/explorer/testnet/tx/7d16e7bd49f0a33692d010977cad10691b4c59ac36350d7eae5880725a0676c0).
- Demo wallet funded with 50 test XLM: [tx](https://stellar.expert/explorer/testnet/tx/c5a25d6a4e0b27367fadb84f5c6ca44f84c6b3c753e30e5a3975d9532509715d).
- Demo wallet paid 1 XLM to a normal address: [tx](https://stellar.expert/explorer/testnet/tx/19fb137ce9119a314aa444e1d51bc0029ff113cdba191557513f7eb79f2a70a8). The payment to the listed address was blocked by the Guard (error #1) before sending, so no fee was spent.
- Fee measurements: see [`docs/fees.md`](docs/fees.md).

### Earlier (2026-12-11 contracts, now retired)

- Listing: [tx](https://stellar.expert/explorer/testnet/tx/a92e12f53f03bbd25b048fee1e284d2d235706e5b433b1a8b6e926d2d0f02cf8). Normal payment: [tx](https://stellar.expert/explorer/testnet/tx/0ae65fa020cb84d30a7f67a77ce7c5cfe50d52498e3b690d360d0cc39fe075c1). 12h hold started: [tx](https://stellar.expert/explorer/testnet/tx/54e3917ca1803e9aab0926c99ee6463476119dde83622c7bd1eec4aed7e93326).

## Retired (testnet, replaced, do not use)

All deployed 2026-12-11 while building.

| Contract | Contract ID | Why retired |
|----------|-------------|-------------|
| Registry | `CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR` | Deployed before the security fixes in docs/security-review.md. |
| Holds | `CBVSZ3AJJBBUO6AFMX6SS3WIHZ5BQGSRER3G5TKEBHCRYZWSNIXXVJ6P` | Deployed before the security fixes in docs/security-review.md. |
| Guard | `CBTCC2JA4JL3N2V5K3ZHSBXKOYEOYI6ON5SGONAA6JW2I46CXHPSO2RS` | Deployed before the security fixes in docs/security-review.md. |
| Demo wallet | `CBJSWN3FOZW5AISHXAD6XNFWYYB7AOHX2W7YT6KWL6XZ5UBITMWRNSIU` | Deployed before the security fixes in docs/security-review.md. |
| Guard v0 | `CBHUOGEUUTPJ23CRFBJDEGZJVGJVJ7IWPI7BEN53CLEYSHJR5C4HIYT3` | Before the 12h hold. |
| Guard (hold inside Guard) | `CBSRBYE6BPKKZ6QAWJV7LT2FK5L7IEYGCBFKFYGEKHX42QFV4CXUAAEU` | Override requests couldn't work there (re-entry); moved to Holds. |
| Demo wallets | `CBFG6JFQRPMN7T472GEXXPHX7ZHMAXILSCSWPJ57LFBFXPT2YEDZ7VOU`, `CDMP57UGUCYOIJN2E2CTHJFCJTUAHEF52ZUCZVQBOPYVDNO6MAY2QPNA`, `CATZQJXKWYFTKHDQPHLVUKGADJKIF4XMFNTPNLJNGK74UPANRAJ34CVG` | Used the retired Guards. |
