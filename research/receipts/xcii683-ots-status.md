# XCII.683 — OpenTimestamps upgrade/verify status (T11.110.5)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `32490c0`
- **Tool:** `.bench/ots-venv/bin/ots` version `v0.8.0`
- **Scope:** Attempt `ots upgrade` and `ots verify` for the two pending proofs:
  `research/sealed/reserve2/preregistration.json.ots` and
  `research/axis-a/sealed-reserve-v2.json.ots`.

## 1. Originals were left untouched

Work was performed on copies under `.bench/xcii683/ots/` with matching target
files beside them (`reserve2-preregistration.json.ots` next to
`reserve2-preregistration.json`, and `sealed-reserve-v2.json.ots` next to
`sealed-reserve-v2.json`).

Original hashes (unchanged after the attempt):

```
e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48  research/sealed/reserve2/preregistration.json.ots
2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760  research/axis-a/sealed-reserve-v2.json.ots
```

Upgraded copies (scratch only, not adopted, because `ots verify` did not
succeed):

```
4bf4a5de8977bdd40ff8a021ddda1554ef0588b930b6570a4ffca21ca616a71e  .bench/xcii683/ots/reserve2-preregistration.json.ots
682f66c9ee9940849cf1898cd1cf42b984d5cdb797da6ad7a917f88c15f2c266  .bench/xcii683/ots/sealed-reserve-v2.json.ots
```

## 2. Commands and actual output

### reserve2 preregistration

```
$ .bench/ots-venv/bin/ots upgrade .bench/xcii683/ots/reserve2-preregistration.json.ots
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Got 1 attestation(s) from https://alice.btc.calendar.opentimestamps.org
Calendar https://btc.calendar.catallaxy.com: Timestamped by transaction 4c38eb9a1c10bcb119619dbb7e449702bc4c65b4c25729942a2bdef40597b77d; waiting for 5 confirmations
Got 1 attestation(s) from https://bob.btc.calendar.opentimestamps.org
Success! Timestamp complete
upgrade_r2_rc=0

$ .bench/ots-venv/bin/ots verify .bench/xcii683/ots/reserve2-preregistration.json.ots
Assuming target filename is '.bench/xcii683/ots/reserve2-preregistration.json'
Could not connect to Bitcoin node: Cookie file unusable ([Errno 2] No such file or directory: '/home/one/.bitcoin/.cookie') and rpcpassword not specified in the configuration file: '/home/one/.bitcoin/bitcoin.conf'
verify_r2_rc=1
```

### reserve archive v2

```
$ .bench/ots-venv/bin/ots upgrade .bench/xcii683/ots/sealed-reserve-v2.json.ots
Got 1 attestation(s) from https://bob.btc.calendar.opentimestamps.org
Got 1 attestation(s) from https://alice.btc.calendar.opentimestamps.org
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Calendar https://btc.calendar.catallaxy.com: Timestamped by transaction 4c38eb9a1c10bcb119619dbb7e449702bc4c65b4c25729942a2bdef40597b77d; waiting for 5 confirmations
Success! Timestamp complete
upgrade_v2_rc=0

$ .bench/ots-venv/bin/ots verify .bench/xcii683/ots/sealed-reserve-v2.json.ots
Assuming target filename is '.bench/xcii683/ots/sealed-reserve-v2.json'
Could not connect to Bitcoin node: Cookie file unusable ([Errno 2] No such file or directory: '/home/one/.bitcoin/.cookie') and rpcpassword not specified in the configuration file: '/home/one/.bitcoin/bitcoin.conf'
verify_v2_rc=1
```

## 3. Status — pending / unverified, not claimed confirmed

- `ots upgrade` succeeded (rc=0) on the copies and added Bitcoin block-header
  attestation branches to the upgraded `ots info` trees: the upgraded
  reserve2 copy lists `verify BitcoinBlockHeaderAttestation(980398)` and
  `verify BitcoinBlockHeaderAttestation(980400)`, and the upgraded v2 copy
  likewise lists blocks `980398` and `980400`; the upgrade output also reports
  transaction
  `4c38eb9a1c10bcb119619dbb7e449702bc4c65b4c25729942a2bdef40597b77d`
  as waiting for 5 confirmations on one calendar branch.
- `ots verify` **failed** (rc=1) for both proofs because this host has no
  Bitcoin node configured (`/home/one/.bitcoin/.cookie` absent and no
  `rpcpassword` in `/home/one/.bitcoin/bitcoin.conf`). Per the task rule, no
  Bitcoin-block confirmation is claimed unless `ots verify` actually succeeds.
- **Recorded status: pending/unverified.** The original `.ots` files are
  unchanged and retain their original hashes above. The upgraded copies are
  left in git-ignored `.bench/xcii683/ots/` only.
