# Ruko deployments

Every contract we have put on a Stellar network. Testnet only so far.

## Current (testnet): use these

| Contract | Contract ID | What it is |
|----------|-------------|------------|
| Registry | [`CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR`](https://stellar.expert/explorer/testnet/contract/CAPTOF5EQ322HSMERKTIYXSHT5KVX5RS3JFM65UDYOSPNT5OFQHBGIXR) | Scam-address list. 5 test reporters, 3 reports to list. Built with soroban-sdk 29 (same functions as the current code). |
| Holds | [`CBVSZ3AJJBBUO6AFMX6SS3WIHZ5BQGSRER3G5TKEBHCRYZWSNIXXVJ6P`](https://stellar.expert/explorer/testnet/contract/CBVSZ3AJJBBUO6AFMX6SS3WIHZ5BQGSRER3G5TKEBHCRYZWSNIXXVJ6P) | Where an owner asks to pay a listed address anyway (12h hold, then 48h window). |
| Guard | [`CBTCC2JA4JL3N2V5K3ZHSBXKOYEOYI6ON5SGONAA6JW2I46CXHPSO2RS`](https://stellar.expert/explorer/testnet/contract/CBTCC2JA4JL3N2V5K3ZHSBXKOYEOYI6ON5SGONAA6JW2I46CXHPSO2RS) | Smart-wallet policy. Checks the Registry above and the Holds above. |
| Demo wallet (`ruko_wallet_demo`) | [`CBJSWN3FOZW5AISHXAD6XNFWYYB7AOHX2W7YT6KWL6XZ5UBITMWRNSIU`](https://stellar.expert/explorer/testnet/contract/CBJSWN3FOZW5AISHXAD6XNFWYYB7AOHX2W7YT6KWL6XZ5UBITMWRNSIU) | Ruko Wallet. Owner `ruko-dev`, Guard on its Default rule. Funded with 50 test XLM. |
| Hello World | [`CALDRMSUSDZQB5LD5L6WVE3WMEYLZKPCMN2FIZXOOTNVNJ37FKEHP3K6`](https://stellar.expert/explorer/testnet/contract/CALDRMSUSDZQB5LD5L6WVE3WMEYLZKPCMN2FIZXOOTNVNJ37FKEHP3K6) | First practice contract. |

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

## Key transactions

- Pretend scam address listed (3rd report): [tx](https://stellar.expert/explorer/testnet/tx/a92e12f53f03bbd25b048fee1e284d2d235706e5b433b1a8b6e926d2d0f02cf8). A repeat report was refused (error #3), and a non-reporter was refused (error #2).
- Demo wallet paid 1 XLM to a normal address: [tx](https://stellar.expert/explorer/testnet/tx/0ae65fa020cb84d30a7f67a77ce7c5cfe50d52498e3b690d360d0cc39fe075c1). The payment to the listed address was blocked by the Guard (error #1) before sending.
- Owner asked to pay the listed address anyway, starting the 12h hold: [tx](https://stellar.expert/explorer/testnet/tx/54e3917ca1803e9aab0926c99ee6463476119dde83622c7bd1eec4aed7e93326). During the hold the payment was blocked (Guard error #4).

## Retired (testnet, replaced, do not use)

All deployed 2026-12-11 while building.

| Contract | Contract ID | Why retired |
|----------|-------------|-------------|
| Guard v0 | `CBHUOGEUUTPJ23CRFBJDEGZJVGJVJ7IWPI7BEN53CLEYSHJR5C4HIYT3` | Before the 12h hold. |
| Guard (hold inside Guard) | `CBSRBYE6BPKKZ6QAWJV7LT2FK5L7IEYGCBFKFYGEKHX42QFV4CXUAAEU` | Override requests couldn't work there (re-entry); moved to Holds. |
| Demo wallets | `CBFG6JFQRPMN7T472GEXXPHX7ZHMAXILSCSWPJ57LFBFXPT2YEDZ7VOU`, `CDMP57UGUCYOIJN2E2CTHJFCJTUAHEF52ZUCZVQBOPYVDNO6MAY2QPNA`, `CATZQJXKWYFTKHDQPHLVUKGADJKIF4XMFNTPNLJNGK74UPANRAJ34CVG` | Used the retired Guards. |
