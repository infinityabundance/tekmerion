# XCII.414 — re-audit the engine binding against the re-minted freeze (T11.69.7), and upgrade the r2 declaration timestamp (T11.69.9)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Tickets:** T11.69.7 (engine re-audit), T11.69.9 (`.ots` upgrade).
- **Method:** re-run the recorded audit producer only. No build, no HOL, no
  `tools/cap.sh`, no sealed target. The one observation-table write made by
  `--bound-observations` was reverted; only the audit artefact and the upgraded
  `.ots` are changed.

## 1. Why the observation path refused

`python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations`
exited 2 with:

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=72dd940b069133a657270f35c9032e3395e9845c756581e38a46efba5bb31cb3 is stale (current ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180)
```

The audit the tool reads is `research/receipts/xcii329-accepted-identity-audit.json`
(`tools/evidence_dimensions.py`, `AUDIT`, line 331), produced by
`tools/current_evidence.py --out`. Its engine identity was `72dd940b…`, minted
before the freeze was re-minted. The re-mint is a recorded decision:
XCII.370 (`research/receipts/xcii370-go-freeze-decision.md`), which archived the
old descriptor as `research/sealed/frozen-superseded-8b6ffa5.json`. The audit
therefore follows the recorded freeze, rather than the check being relaxed.

## 2. Producer and output

The producer is the same one the resolver documents (`tools/current_evidence.py`,
usage `--out PATH`); the committed audit names it as `generated_by`. It derives
the identities from the current `research/sealed/frozen.json`, which was not
edited here.

```console
$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 256
RESOLVED_IDENTITIES 256
MISSING 0
ledger_sha256 149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
rc=0
```

### 2.1 Stale and fresh identities

| field | stale audit | regenerated audit |
| --- | --- | --- |
| `engine_sha256` | `72dd940b069133a657270f35c9032e3395e9845c756581e38a46efba5bb31cb3` | `ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180` |
| `target_manifest_sha256` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` | `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605` |
| `kernel_environment_sha256` | `1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4` | `1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4` |
| `ledger_sha256` / `replay_sha256` | `149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3` | `149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3` |

Only the engine identity moved, as expected from a re-mint: the kernel, target
manifest and replay ledger are unchanged. The regenerated audit holds `256`
task rows with `0` missing. The one added row relative to the stale audit is the
accepted task `x86.bignum_madd.BIGNUM_MADD_CORRECT`
(`answer_sha256 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278`);
the stale audit had 255 rows. The full-file diff is 8 changed lines (the engine
digest and the added row), nothing else.

## 3. Decision

A re-mint of the sealed freeze is a recorded event (XCII.370). The audit follows
the recorded freeze: the authority is the producer's derivation of the current
`frozen.json`, not a stored digest. The freshness check is unchanged — the audit
was regenerated, not bypassed, and `--bound-observations` still refuses any audit
whose `engine_sha256` does not equal the currently derived identity. The accepted
task population is likewise re-derived from the resolver fold, which is why the
256th row appears. No freshness, kernel, target-manifest or replay check was
relaxed and `research/sealed/frozen.json` was not edited.

## 4. `--bound-observations` after the re-audit

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 256
observation_denominator 222 admitted, 34 refused, of 256 (historical 222/255)
current_emission_rows 255
policy_differences 211 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
currently_reproducible: yes=0 no=45 unknown=211
dependency_closed: yes=256 no=0 unknown=0
artifact_bound: yes=256 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=211
statement_bound: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
currently_admissible: yes=255 no=1 unknown=0
evidence_key: available=222 unavailable=34
proof_key: available=222 unavailable=34
construction_key: available=222 unavailable=34
observation_key: available=222 unavailable=34
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 222 refused 34
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 16 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
freeze_authenticity: yes
bindings: statement=256/256 executable=256/256 certificate=240/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=222/256 engine=222/256 configuration=222/256 ledger=256/256 observation=256/256 transcript=222/256 verdict=256/256
rc=0
```

The path runs (rc=0). The observation denominator is stated exactly as the tool
computes it — `222 admitted, 34 refused, of 256` — with the historical
`222/255` population kept alongside it. The two evidence CSVs the tool rewrote
as a normal side effect were reverted; they are not part of this change.

## 5. T11.69.9 — `.ots` upgrade

The declaration `research/specs/go-holdouts-declaration-r2.md`
(sha256 `b9bb7ec117f69aa3a96b252767bab54f30695edae25b4a2b5580a3f1f2f0138c`)
was calendar-only, with four `PendingAttestation` leaves (bob, alice, catallaxy,
finney). It was upgraded once:

```console
$ .bench/ots-venv/bin/ots upgrade research/specs/go-holdouts-declaration-r2.md.ots
Got 1 attestation(s) from https://bob.btc.calendar.opentimestamps.org
Got 1 attestation(s) from https://alice.btc.calendar.opentimestamps.org
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Success! Timestamp complete
rc=0
```

A Bitcoin attestation appeared on the bob calendar path. `ots info` now reports:

```text
verify BitcoinBlockHeaderAttestation(979490)
# Bitcoin block merkle root 72fb1dc0f3da1bb3e438a9b717fd0323a3f77943cfbdf0e951b6429815c849b1
# Transaction id 619f5232e51220216b2985b300f74351a3cc2e3f6cddc62a0ffac30a0fa620b1
```

The alice, catallaxy and finney leaves remain `PendingAttestation(...)`; a single
Bitcoin attestation is sufficient to make the timestamp complete. The `.ots` was
not hand-edited: the file digest moved from
`a9884c724c142148fa2f050f8e6081e03f786a0227713d4867c75322cabad7a5` to
`8429ffb1b024e205160b4afaf8128c0c720caa129da5a288e23474000de82568`
by `ots upgrade`, and the upgraded file is committed.
