# XCII.753 — T11.118.8 OpenTimestamps upgrades and durable OTS status

T11.118.8 (P0). Upgraded every committed OpenTimestamps anchor where calendar
attestations were available, recorded which anchors are Bitcoin-block attested
and which remain calendar-only pending, and added deterministic, offline OTS
status tracking (`tools/ots_status.py`, `research/ots-status.json`, tests).
Original committed `.ots` files were not overwritten: all 20 are hash-pinned in
anchored records, so upgraded proofs are committed as new files under
`research/ots-upgrades/` that embed the same anchored file digest. No anchored
source bytes were edited.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.8 (P0)
- Related: `research/receipts/xcii683-ots-status.md`,
  `research/receipts/xcii465-ots-anchors.md`,
  `research/receipts/xcii414-engine-reaudit.md`,
  `research/receipts/xcii365-go-addmulvvw-concrete-gate.md`, `AGENTS.md`
  §4/§7b/§8
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=c9223338a9797feb2b414204916a40ab69a4727d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Inventory and immutability rule

At base `c9223338` there are **20** committed `.ots` anchors (excluding the
`.bench/` and `target/package/` working copies). Their `sha256` values are
pinned by anchored preregistrations, spend records, manifests and receipts, so
none was modified. The hashes of all 20 originals are recorded in
`research/ots-status.json` and asserted byte-unchanged in
`tests/test_t11_118_8_ots_status.py`.

Each upgrade was attempted on a byte-identical scratch copy under the
git-ignored `.bench/t111188/upgrade/NN/`, together with a copy of its target
file, using:

```sh
.bench/ots-venv/bin/ots upgrade .bench/t111188/upgrade/NN/<basename>
.bench/ots-venv/bin/ots info    .bench/t111188/upgrade/NN/<basename>
```

Client: `.bench/ots-venv/bin/ots --version` -> `v0.8.0`.
The full verbatim per-anchor command log (rc, original/upgraded SHA-256,
stderr, `ots info`) is committed at `research/ots-upgrade-log.txt`.

## 2. Upgrade outcome

`python3 tools/ots_status.py --check` (actual output):

```text
path | original | upgraded | final_blocks | pending | target_match
research/axis-a/reserve-target-contracts-v4.json.ots | calendar_only_pending | bitcoin_block | 980689,980690,980710,980715 | 4 | yes
research/axis-a/sealed-reserve-v1.json.ots | calendar_only_pending | bitcoin_block | 980131,980132,980137,980149 | 4 | yes
research/axis-a/sealed-reserve-v2.json.ots | calendar_only_pending | bitcoin_block | 980398,980400 | 4 | yes
research/axis-a/sealed-reserve-v3.json.ots | calendar_only_pending | bitcoin_block | 980689,980690,980710,980715 | 4 | yes
research/axis-a/sealed-reserve-v4.json.ots | calendar_only_pending | none | - | 4 | yes
research/axis-a/sealed-reserve-v5.json.ots | calendar_only_pending | none | - | 4 | yes
research/axis-a/sealed-reserve.json.ots | calendar_only_pending | bitcoin_block | 980131,980132,980137,980149 | 4 | NO
research/evidence/crates/tekmerion-0.5.0.sha256.ots | calendar_only_pending | bitcoin_block | 979608,979626,979643 | 4 | yes
research/evidence/crates/tekmerion-0.5.1.sha256.ots | calendar_only_pending | bitcoin_block | 979608,979626,979643 | 4 | yes
research/hf-mirror-map.json.ots | calendar_only_pending | bitcoin_block | 980455,980459,980467,980494 | 4 | yes
research/sealed/reserve-populations-v4-eligibility.json.ots | calendar_only_pending | bitcoin_block | 980689,980690,980710,980715 | 4 | NO
research/sealed/reserve-populations-v4.json.ots | calendar_only_pending | bitcoin_block | 980689,980690,980710,980715 | 4 | yes
research/sealed/reserve2/preregistration.json.ots | calendar_only_pending | bitcoin_block | 980398,980400 | 4 | yes
research/sealed/reserve3/attempt2/preregistration.json.ots | calendar_only_pending | none | - | 4 | yes
research/sealed/reserve3/preregistration.json.ots | calendar_only_pending | bitcoin_block | 980689,980690,980710,980715 | 4 | yes
research/sealed/reserve3/void-attempt1.json.ots | calendar_only_pending | none | - | 4 | yes
research/specs/go-addmulvvw-statement-r2.txt.ots | bitcoin_block | none | 979360 | 4 | yes
research/specs/go-addmulvvw-statement-r3.txt.ots | calendar_only_pending | bitcoin_block | 979483,979502,979503 | 4 | yes
research/specs/go-holdouts-declaration-r2.md.ots | bitcoin_block | none | 979490 | 4 | yes
research/specs/go-holdouts-declaration.md.ots | calendar_only_pending | bitcoin_block | 979390,979394,979441 | 4 | yes
SUMMARY: anchors=20 original_bitcoin=2 upgraded_bitcoin=14 pending=4 upgraded_files=14
PENDING: research/axis-a/sealed-reserve-v4.json.ots, research/axis-a/sealed-reserve-v5.json.ots, research/sealed/reserve3/attempt2/preregistration.json.ots, research/sealed/reserve3/void-attempt1.json.ots
TARGET_MISMATCH: research/axis-a/sealed-reserve.json.ots, research/sealed/reserve-populations-v4-eligibility.json.ots
ots_status: OK anchors=20 original_bitcoin=2 upgraded_bitcoin=14 pending=4 upgraded_files=14
```

- **2 original anchors** already carried `BitcoinBlockHeaderAttestation` at
  base (`go-addmulvvw-statement-r2.txt.ots` block `979360`,
  `go-holdouts-declaration-r2.md.ots` block `979490`); `ots upgrade` rc=0 and
  the proof bytes did not change.
- **14 anchors** gained real `BitcoinBlockHeaderAttestation(s)` (rc=0) and were
  committed under `research/ots-upgrades/<anchor path without leading
  research/>`; each upgraded proof embeds the same anchored file digest as its
  original anchor.
- **4 anchors remain calendar-only pending** (rc=1, proof bytes unchanged, no
  upgraded file). Exact upgrade output:

```text
=== research/axis-a/sealed-reserve-v4.json.ots
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Calendar https://alice.btc.calendar.opentimestamps.org: Timestamped by transaction 680198ee95286dec137083dc8d4d73df68ec7cce417d50793bda14d1edbce450; waiting for 6 confirmations
Calendar https://bob.btc.calendar.opentimestamps.org: Timestamped by transaction 3785542457ea815fe5adba56ca8bd869a1fa06bed17488d61c88a9ca6a99bcff; waiting for 6 confirmations
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Failed! Timestamp not complete

=== research/axis-a/sealed-reserve-v5.json.ots
Calendar https://bob.btc.calendar.opentimestamps.org: Timestamped by transaction 3785542457ea815fe5adba56ca8bd869a1fa06bed17488d61c88a9ca6a99bcff; waiting for 6 confirmations
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://alice.btc.calendar.opentimestamps.org: Timestamped by transaction 680198ee95286dec137083dc8d4d73df68ec7cce417d50793bda14d1edbce450; waiting for 6 confirmations
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Failed! Timestamp not complete

=== research/sealed/reserve3/attempt2/preregistration.json.ots
Calendar https://alice.btc.calendar.opentimestamps.org: Timestamped by transaction 680198ee95286dec137083dc8d4d73df68ec7cce417d50793bda14d1edbce450; waiting for 6 confirmations
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Calendar https://bob.btc.calendar.opentimestamps.org: Timestamped by transaction 3785542457ea815fe5adba56ca8bd869a1fa06bed17488d61c88a9ca6a99bcff; waiting for 6 confirmations
Failed! Timestamp not complete

=== research/sealed/reserve3/void-attempt1.json.ots
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Calendar https://alice.btc.calendar.opentimestamps.org: Timestamped by transaction 680198ee95286dec137083dc8d4d73df68ec7cce417d50793bda14d1edbce450; waiting for 6 confirmations
Calendar https://bob.btc.calendar.opentimestamps.org: Timestamped by transaction 3785542457ea815fe5adba56ca8bd869a1fa06bed17488d61c88a9ca6a99bcff; waiting for 6 confirmations
Failed! Timestamp not complete
```

Those four are timestamped in Bitcoin transactions
`680198ee95286dec137083dc8d4d73df68ec7cce417d50793bda14d1edbce450` and
`3785542457ea815fe5adba56ca8bd869a1fa06bed17488d61c88a9ca6a99bcff` but
were still waiting for 6 confirmations at run time; re-run `ots upgrade` on
those four (or on a fresh copy, then replace the sidecar under
`research/ots-upgrades/`) once confirmed. The status tool will then pick up
their block attestations.

### 2.1 SHA-256 values of upgraded proofs

From `research/ots-status.json` (original anchor SHA-256 -> upgraded proof
SHA-256, attested block heights):

```text
research/axis-a/reserve-target-contracts-v4.json.ots original=dce7aaeac4fca1036faaab2f081f311cbe81596e8b3ecbe368b36304640ff83b upgraded=6dec9dc611ae9fb082d4eb89dd3c4cfc76a09b6c66cc16be9e4d53b778ecd421 blocks=980689,980690,980710,980715
research/axis-a/sealed-reserve-v1.json.ots original=80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304 upgraded=50bad45ef3fcb143f551a04b23f9235a140255a9dce94a490bdd9851a18d2499 blocks=980131,980132,980137,980149
research/axis-a/sealed-reserve-v2.json.ots original=2e87a63adf7049a16f67ff72f3e04e1f889b0d80e8e460be143ae2bf5221b760 upgraded=682f66c9ee9940849cf1898cd1cf42b984d5cdb797da6ad7a917f88c15f2c266 blocks=980398,980400
research/axis-a/sealed-reserve-v3.json.ots original=d305a505bb440adba7c911b5a62f04f97808fee7018bd6d3e0afccb3625752f9 upgraded=2bd3a649ff3759e9c90b9d336b7538afa569de9c7c3f0eecafc5c81f13df7170 blocks=980689,980690,980710,980715
research/axis-a/sealed-reserve.json.ots original=80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304 upgraded=50bad45ef3fcb143f551a04b23f9235a140255a9dce94a490bdd9851a18d2499 blocks=980131,980132,980137,980149
research/evidence/crates/tekmerion-0.5.0.sha256.ots original=ea8370fe9811f539df1fd05990dcd2cedb311a40d8be0c9559b08e8ebe5ab14a upgraded=f48a91c1acad32838bb066ae6598adb74ce12fb6a795ca353e16d5aa3a9e895a blocks=979608,979626,979643
research/evidence/crates/tekmerion-0.5.1.sha256.ots original=4721c6232e3a716cdcaf008e04c8b57480ec71faf075c2383027b97f200ef8f9 upgraded=8283e3f6fc324335aa4b4a60dcb10068534bcb34bab8823fe44afe03f14cb54f blocks=979608,979626,979643
research/hf-mirror-map.json.ots original=7193e503313fe8e499740cd83b05ad63d3ee4b55a750d945ccd45344e0e9a008 upgraded=6419d4654498f90854625605498319edc1600630782e6e38a069d67f6afa0ba5 blocks=980455,980459,980467,980494
research/sealed/reserve-populations-v4-eligibility.json.ots original=683c238fdee3c40ad447a4d27f0eb77ed3579b18e429f9731ad2be78afd00f63 upgraded=575df5b0e505a2ec40e71d78619eeae227d21e3029a529ce480cc452b02c0bea blocks=980689,980690,980710,980715
research/sealed/reserve-populations-v4.json.ots original=bd075b45eb1f373e71e71bf65951ddc46a56b0927fbeb1cbaadd8b2632703bf8 upgraded=e02dccf0c2737df2f616d6342d39b920abcb0525b832876f58903d01e4eb9ab8 blocks=980689,980690,980710,980715
research/sealed/reserve2/preregistration.json.ots original=e44b3c6970f6cb103e239456321da93f10e072b94fe51d8bba914ae2be987b48 upgraded=4bf4a5de8977bdd40ff8a021ddda1554ef0588b930b6570a4ffca21ca616a71e blocks=980398,980400
research/sealed/reserve3/preregistration.json.ots original=b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036 upgraded=248f3fbdd521ec0af46deca188859bb57d850380fe933db3751c741feb03161e blocks=980689,980690,980710,980715
research/specs/go-addmulvvw-statement-r3.txt.ots original=e62b541ea5aeba2a57769264762cf93b3ab5522cea1815fa0209986d9ced2161 upgraded=4dd8804442d6553cab777355f7f832afab2ea682ac1695f43fe8de8f97dcca5e blocks=979483,979502,979503
research/specs/go-holdouts-declaration.md.ots original=d28615b0d1d0370295668ff329454e1860b4aa50f9523c5d94d1d3872e2f0b64 upgraded=8fc40dc716e0d9076b09e6a5727b3876776aac4e81fdf07f4371598f8d7e7d6f blocks=979390,979394,979441
```

## 3. Target digest findings (honest, not edited)

18/20 anchors embed the current target file digest. Two do not, and the tool
reports them under `TARGET_MISMATCH`:

- `research/axis-a/sealed-reserve.json.ots` embeds
  `21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61`, which
  is the digest of `research/axis-a/sealed-reserve-v1.json` (the archived
  initial 40-task reserve). The active `research/axis-a/sealed-reserve.json`
  has since advanced to the v5 state
  (`8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba`). The
  `.ots` is a historical v1 anchor and was left byte-identical.
- `research/sealed/reserve-populations-v4-eligibility.json.ots` embeds
  `5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9`, the file
  bytes at commit `9ff36714`; commit `09143e7f` (T11.115.3) later changed the
  eligibility file to `e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed`.
  The original `.ots` was preserved and was not silently re-anchored. No
  anchored bytes were edited and no coverage/reserve claim is made.

## 4. Block info and timestamps

Across the original confirmed proofs and the 14 upgraded proofs, 25 unique
Bitcoin block heights are attested. All 25 merkle roots match
`https://blockstream.info/api` responses; observations (source, fetch time,
block hash, merkle root, Unix timestamp) are committed at
`research/ots-block-observations.json`. Actual header observations:

```text
height block_hash merkle_root block_time_utc matches_proof
979360 0000000000000000000179aaf335e607fbfca164ccf54f9e6f39b17d9ed3f1ce 8b15a15d8bd3b95684c368532e5954b565c006b29b7e0d3c083536656090fb6b 2026-12-09T03:02:47Z true
979390 00000000000000000001a333833d5ed9de4dbe6778bd1a22935349ed14495bc8 f455323e8f8ce53da6c65a456c05e9b538e58d0c3549e1b7bb266d26f27a4c68 2026-12-09T07:33:28Z true
979394 000000000000000000005948e8809850a72a95f004fbca09dd8a72122d427a90 64c9ea7f16dabc41ba33cbe15b150147207a62a8708f06e10828239dcf55ee1a 2026-12-09T07:52:37Z true
979441 000000000000000000003cfe64bcf0faec3fc5122e5a7ae9cc9985c0e1c4c81f 8865549bfb79508792aa7cee89412626c86caad752f8b5a0f3a959efcb5cc53d 2026-12-09T15:59:33Z true
979483 00000000000000000001238a2011e80ef1bd55278d308b284eb8b994956111f3 8de4716b439d7ceaacce3e4c2094dcc6c1068a22e7390421ac60dc8881cee31c 2026-12-10T00:08:18Z true
979490 000000000000000000007abbff0f35651affd812f551c026a8326820b90cb45c 72fb1dc0f3da1bb3e438a9b717fd0323a3f77943cfbdf0e951b6429815c849b1 2026-12-10T00:57:06Z true
979502 000000000000000000007fce0b84db64b5509ab9be575e9bb18da7c836047259 effed179f25c32a5dfce7d91ddb576fea233bc183e8ec7acba98be382114eb59 2026-12-10T03:43:17Z true
979503 00000000000000000001d21c507140906874e20d74953bc375e38ea51ee5f221 1b933b4aa720d3b5d2d2522370eb78f198afb6836b40486eb880797a8d777e6d 2026-12-10T03:44:40Z true
979608 000000000000000000019caa70efc7ad335ef243e774924d23308892f7f65f27 e17810bff412795c2d44d474961c0fb97eed685c300b2f196778e7c77d18a3f2 2026-12-10T22:47:27Z true
979626 000000000000000000001758f84e8c6cbd025db301f05fea436ffe56c34f7f57 0021b71d2234ab23f8d98aed17dff05799fe90b426aa1646af946c980e9610fd 2026-12-11T01:53:17Z true
979643 0000000000000000000073853079338460ffde47b91dd282a86df65d9ba528b1 8f74329672cd8610ee5667117814b741f0d687ddfb0d1570b7c62b66008ac46d 2026-12-11T04:47:09Z true
980131 00000000000000000000239cb0132eaabaeb4cd5d7cecb875b0828e5155d4e44 d13a050bf3aee78c22ecaef8a180336a3a2b502ae5303f43af73540bbe0f1e7b 2026-12-14T12:10:59Z true
980132 00000000000000000001ffde33f06cafe85850255bfec559fd469dd0cb3ae1df e2d81740034a347561998155b679f43f44ef561c68ecba8a5de941f018de9650 2026-12-14T12:15:31Z true
980137 000000000000000000006fe8d6f66e911ebee1ac451ebd6b3bc39c8763886276 9bcd950f737ebb82cac45a5d103ba7bc2a51e84936717afb6dc56e95d8e93ad2 2026-12-14T13:18:02Z true
980149 000000000000000000009485c08ac05a175854c4603521587d3c22de0d4f539b b1f7f279c11212f9a52d90679225d51c66038617c272bc27ba522aa9a419324b 2026-12-14T14:54:56Z true
980398 0000000000000000000206cd5fc3f8a4359e8c70841b7a3d263655a32c5ce577 01b62ef2dbbc544ca1d5309115d55cbdadb2a304296877a6ee3a296ff44c5a46 2026-12-16T11:11:57Z true
980400 00000000000000000000056b08bdaaabebb6d6874256fdb227865b7d587fea60 c6291c17b1424e21f5676891b66c18d1cbbebab18225c5ab299032f66416d32a 2026-12-16T11:30:52Z true
980455 000000000000000000012ceb88b80f6547b182a3fe01fb2c693f50a6f8be960f 07f94e7de863a1d13c1cbcccac9e9b7706ba325e5bda489d07503f5b52d5f43d 2026-12-16T20:41:34Z true
980459 00000000000000000000e8e50c2f92029f1e5a20b39694615707ce88e9ea442d 8b196485dbbf656a4e96343d13d9712f20eddadb90ea447103b05c8b4aa32f91 2026-12-16T21:18:27Z true
980467 000000000000000000008ed369b4753a3de62c9006e9c719aa5e509fee350166 0f07f7190ca950464bb8bb72c28e879c12f04c1b97a6711aef7d560915939948 2026-12-16T22:35:49Z true
980494 000000000000000000008b7d70523b064a67f0cf9338aba8746554117056ea89 411834286906c1785309ac25f303c3d88021a686c8d5b74afb7447d7f3187b60 2026-12-17T00:45:55Z true
980689 00000000000000000000d75bee944dd7433f9028898a00c899b0a24ec648e1f1 5f778e05322d39dc827b7a718942e395254533b4aa4302c94edf047dee6ac5d6 2026-12-18T16:28:58Z true
980690 000000000000000000004e1d6f763ee637011886c0547c29ac0e0d3b2332646e d759a009b1308ac2f9c2fa826a5c1836a29ff5f886df24590e87a5a659243a9a 2026-12-18T16:31:33Z true
980710 00000000000000000000076d7e8bf117fb6da45aeca1426fdf07f531080b2029 4b2408bc786cbd1303e25902d0d4d70f313243e831e53f8b6d1f47329e98c3cc 2026-12-18T21:03:52Z true
980715 000000000000000000019e2e8baf6b5d170ed3d146c1b0b163f8595f3716a19b 57bfd5695ef8e33fdb49a3654a5457595cf7cfb008af5dd0f7bf14302b613396 2026-12-18T21:59:43Z true
```

## 5. Local `ots verify` blocker

This host still has no Bitcoin node, so the client cannot complete a local
Bitcoin verification (`ots verify` rc=1). Exact output on the upgraded scratch
proof as an example:

```text
$ .bench/ots-venv/bin/ots verify .bench/t111188/upgrade/00/reserve-target-contracts-v4.json.ots
rc=1
Assuming target filename is '.bench/t111188/upgrade/00/reserve-target-contracts-v4.json'
Could not connect to Bitcoin node: Cookie file unusable ([Errno 2] No such file or directory: '/home/one/.bitcoin/.cookie') and rpcpassword not specified in the configuration file: '/home/one/.bitcoin/bitcoin.conf'

$ .bench/ots-venv/bin/ots --no-bitcoin verify .bench/t111188/upgrade/00/reserve-target-contracts-v4.json.ots
rc=1
Assuming target filename is '.bench/t111188/upgrade/00/reserve-target-contracts-v4.json'
Not checking Bitcoin attestation; Bitcoin disabled
To verify manually, check that Bitcoin block 980689 has merkleroot 5f778e05322d39dc827b7a718942e395254533b4aa4302c94edf047dee6ac5d6
Not checking Bitcoin attestation; Bitcoin disabled
To verify manually, check that Bitcoin block 980690 has merkleroot d759a009b1308ac2f9c2fa826a5c1836a29ff5f886df24590e87a5a659243a9a
Not checking Bitcoin attestation; Bitcoin disabled
To verify manually, check that Bitcoin block 980710 has merkleroot 4b2408bc786cbd1303e25902d0d4d70f313243e831e53f8b6d1f47329e98c3cc
Not checking Bitcoin attestation; Bitcoin disabled
To verify manually, check that Bitcoin block 980715 has merkleroot 57bfd5695ef8e33fdb49a3654a5457595cf7cfb008af5dd0f7bf14302b613396
```

Accordingly the status is recorded as **Bitcoin-block-attested** (embedded
`BitcoinBlockHeaderAttestation` with merkle roots matching the public explorer
observation above), not as a locally `ots verify`-confirmed result. The four
pending anchors are recorded as calendar-only pending.

## 6. Tool, status file, and tests

- `tools/ots_status.py`: offline pure-Python OTS parser and deterministic status
  report; `--json`, `--write`, `--check`. `--check` validates the tree against
  `research/ots-status.json`, lists every anchor/status, and fails on drift or
  on an upgraded proof embedding a different anchored digest.
- `research/ots-status.json`: canonical status manifest (schema
  `tekmerion.ots-status/v1`) with per-anchor original/upgraded SHA-256, embedded
  digest, target digest match, pending calendars, Bitcoin block attestations
  and upgrade state.
- `research/ots-upgrades/`: 14 upgraded proofs, same anchored file digest as
  their originals, named by the anchor path without the leading `research/`.
- `research/ots-upgrade-log.txt`: verbatim per-anchor upgrade command log.
- `research/ots-block-observations.json`: block-explorer merkle-root/time
  observations for all 25 attested heights.
- `tests/test_t11_118_8_ots_status.py`: 12 tests (parser, known block
  attestations, original-anchor immutability, deterministic status, `--check`
  pass/fail, upgraded-digest validation, block observation coverage).

Actual validation output:

```text
$ python3 -m unittest discover -s tests -p 'test_t11_118_8_ots_status.py' -v
...
Ran 12 tests in 0.145s

OK

$ python3 tools/ots_status.py --check
... (20-anchor table above) ...
ots_status: OK anchors=20 original_bitcoin=2 upgraded_bitcoin=14 pending=4 upgraded_files=14

$ python3 tools/receipt_lint.py --list
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 7. Scope and non-claims

- No anchored source bytes were edited; all 20 original `.ots` files remain
  byte-identical to base (asserted by test).
- No proof-consultation log record was added; `research/axis-a/proof-consultations.jsonl`
  still has 0 lines. No proof roots were read.
- No coverage, reserve, or proof claim is made. No `src/**` change; the frozen
  manifest is unchanged. 16G cap was not needed (network/documentation only).
