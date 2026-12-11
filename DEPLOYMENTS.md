# Ruko deployments

A running list of every contract we put on a Stellar network.

## Testnet

| Date | Contract | Contract ID | Notes |
|------|----------|-------------|-------|
| 2026-12-11 | hello-world | `CALDRMSUSDZQB5LD5L6WVE3WMEYLZKPCMN2FIZXOOTNVNJ37FKEHP3K6` | First deploy. `hello --to Ruko` returns `["Hello","Ruko"]`. [Deploy tx](https://stellar.expert/explorer/testnet/tx/23b5b1ac147e1fa0d84e0c2ccaeb6b0e5b464af5b97f277a2fb6adf0fc02712d) |
| 2026-12-11 | registry | `CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR` | 5 test reporters (local keys `ruko-reporter-1`..`5`), threshold 3. Test address `GAXNXRSB3K76YPP2NOTESTELXKI4PWT7DRTVQNVX4JDFTOATP6RGJCJR` (key `ruko-test-scammer`) listed after reports 1, 2, 3 ([listing tx](https://stellar.expert/explorer/testnet/tx/a92e12f53f03bbd25b048fee1e284d2d235706e5b433b1a8b6e926d2d0f02cf8)). Repeat report refused (error #3, AlreadyReported); outsider refused (error #2, NotAReporter). |

### Registry test reporters (testnet only)

| Key alias | Address |
|-----------|---------|
| ruko-reporter-1 | `GD6RAJA3VEPIVWGAH6N5LWNXVWA4NQ53BWANTTPQMV66CSS2YXU24ZK7` |
| ruko-reporter-2 | `GBOHHASLM3B4WTDPTL62KH2BW7QEFDIC6OLGVHYLG247AM5O7MNHGLSK` |
| ruko-reporter-3 | `GA57OI6JEKQNKTEFFITQO2XVPZG32P2CBWUDOTOQSEUTSEHHQF4GRWD6` |
| ruko-reporter-4 | `GDBOZTPV2IRMYEILRKZITTOK4ZKOZCIGE6D2P6TW4PU6AYNHUKW2EL3S` |
| ruko-reporter-5 | `GAVGCNEA4DVRZRA5RGPSP77WFW7GM32KUCAFQKDAXEG5PDICU5WDS6RZ` |

Secret keys stay on this Mac (`~/.config/stellar`), never in the repo.

## Testnet: Guard and demo wallet (2026-12-11, soroban-sdk 28, OZ stellar-accounts 0.8.0)

| Contract | Contract ID | Notes |
|----------|-------------|-------|
| guard | `CBHUOGEUUTPJ23CRFBJDEGZJVGJVJ7IWPI7BEN53CLEYSHJR5C4HIYT3` | Points at the registry above (`registry()` returns `CAPTOF5E…BGIXR`). |
| wallet (`ruko_wallet_demo`) | `CBFG6JFQRPMN7T472GEXXPHX7ZHMAXILSCSWPJ57LFBFXPT2YEDZ7VOU` | Default rule: signer = `ruko-dev` (delegated), policy = guard. |
| wallet (spare) | `CDMP57UGUCYOIJN2E2CTHJFCJTUAHEF52ZUCZVQBOPYVDNO6MAY2QPNA` | Same setup, created while testing the CLI argument format. Not used. |

A real payment from the demo wallet on testnet needs signed smart-account auth
entries (not supported by plain `stellar contract invoke`). That is the W4
testnet demo script.
