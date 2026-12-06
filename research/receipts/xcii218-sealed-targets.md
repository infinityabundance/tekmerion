# XCII.218 — seal the pilot: 12 unread targets, hashed and frozen (T11.42.3)

**Status: done.** The sealed pilot now has 12 targets, two architectures, 11
distinct ops. The manifest is deterministic and is frozen by hash. The pilot
itself has **not** been run; this receipt records selection and reproducibility,
not a proof result.

Branch `staging`, base HEAD `32154d7`. Files written (nothing committed or
pushed):

- `tools/select_sealed_targets.py` (new)
- `research/sealed/targets.json` (new)
- `research/sealed/SELECTION.md` (new)
- `tekmerion-discovery-001/PROTOCOL.md` (appended only; +57 lines)
- `tests/xcii218_sealed_targets.rs` (new, 5 tests)
- this receipt

No source code, other tests, `coverage.csv`, `TODO.md`, or upstream proofs were
edited. The upstream `.ml` specs were hashed with `sha256sum`/SHA-256 only; none
was opened for reading.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the run (available **101 GB**; cap **12G**, and
`101 >= 3 × 12`, so the cap was admissible):

```
               total        used        free      shared  buff/cache   available
Mem:             125          23          83           0          18         101
Swap:            125          36          88
```

`/proc/pressure/memory` before the run:

```
some avg10=0.00 avg60=0.00 avg300=0.00 total=1103606887
full avg10=0.00 avg60=0.00 avg300=0.00 total=1092731902
```

Every command that compiled or ran the test suite went through `cap.sh`, one at
a time. The cap lines from the test runs, verbatim:

```
cap.sh: group=2300557 rc=0 sampled_group_peak_rss_kb=116744 max_process_vmhwm_kb=128380
cap.sh: group=2301098 rc=0 sampled_group_peak_rss_kb=116404 max_process_vmhwm_kb=84956
cap.sh: group=2301212 rc=0 sampled_group_peak_rss_kb=116260 max_process_vmhwm_kb=84900
```

`free -g` after the run (available **101 GB**):

```
               total        used        free      shared  buff/cache   available
Mem:             125          24          83           0          18         101
Swap:            125          36          88
```

`/proc/pressure/memory` after the run:

```
some avg10=0.00 avg60=0.00 avg300=0.00 total=1103612555
full avg10=0.00 avg60=0.00 avg300=0.00 total=1092737536
```

## 2. What the selector does

`tools/select_sealed_targets.py` reads `research/axis-a/coverage.csv` (898 rows:
463 ARM, 435 x86; 253 `official_accepted`, 643 `unsupported`, 2 `superseded`),
`research/receipts/` (text only, for the touched set) and the local
`.bench/s2n-bignum` tree.

Candidate rule: `status != "official_accepted"` **and** `op` outside the
receipt-derived touched set **and** a local object at
`.bench/s2n-bignum/<arch>/**/<basename>.o`.

Touched set (derived, not hand-listed), four sources:

1. ops of the 253 rows with a non-empty `solver`/`provenance`/`construction`
   (45 ops);
2. ops whose exact task id appears in a receipt;
3. ops whose object basename appears in a receipt as a whole identifier token;
4. ops whose token appears in a receipt filename.

This yields **66 touched ops**, including `madd` (its two rows are `superseded`,
but receipts name their task ids), so `madd` is not eligible. **23 ops** remain
untouched. **230 candidate rows** remain (122 ARM, 108 x86).

The selection record itself (`research/receipts/xcii218-sealed-targets.md`) is
excluded from all four sources. It describes the sealed targets, and reading it
back as prior work would make the touched set self-referential. The first draft
of this receipt did exactly that (the selected ops became "touched" and only 3
distinct ops survived); the selector now skips this file, and the regenerated
manifest has the same 66 touched ops and the same 12 targets. Only the
`touched_ops_rule` wording changed, which is why the hash changed from
`5be18a44…` to `4437f90f…` before the freeze.

Selection: 6 ARM + 6 x86, at least 6 distinct ops, no two rows sharing an
`(op, family)` pair. Groups are ordered by
`(group has no canonical task, receipt_mentions(op), op, family)`; within a
group the first row is `(not canonical, task)`. The output is sorted by task id.
`canonical` excludes `LOCAL_*` and `_UNOPT_` helper lemmas. This skipped the
`kmul`/`ksqr` `32_64` families, which contain only `LOCAL_*` tasks.

## 3. The selection

12 targets (6 ARM + 6 x86), 11 distinct ops, 12 distinct `(op, family)` pairs:

| task | arch | op | family |
|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | arm | `amontredc` | — |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | arm | `cdiv` | `exact` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | arm | `divmod10` | — |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | arm | `ksqr` | `16_32` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | arm | `montifier` | — |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | arm | `muladd10` | — |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | x86 | `cdiv` | — |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | x86 | `cmnegadd` | — |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | x86 | `cmod` | — |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | x86 | `kmul` | `16_32` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | x86 | `modexp` | — |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | x86 | `montredc` | — |

Distinct selected ops:

```
amontredc, cdiv, cmnegadd, cmod, divmod10, kmul, ksqr, modexp, montifier, montredc, muladd10
```

The manifest records the object and spec paths, both SHA-256 digests per target,
the 66 touched ops, the candidate count, and all 218 non-selected candidates
with `excluded_reason` (`duplicate_op_family` or `arch_quota_full`).

## 4. Determinism and freeze hash

Two selector runs into temp paths, and the committed manifest, are byte-identical:

```
python3 tools/select_sealed_targets.py --out /tmp/x218-a.json
python3 tools/select_sealed_targets.py --out /tmp/x218-b.json
cmp -s /tmp/x218-a.json /tmp/x218-b.json          # identical
cmp -s /tmp/x218-a.json research/sealed/targets.json  # identical
sha256sum research/sealed/targets.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  research/sealed/targets.json
```

Manifest bytes: `50878`. The hash above is the freeze point embedded in
`PROTOCOL.md` and `SELECTION.md`.

## 5. Tests

Command, verbatim:

```
tools/cap.sh --timeout 1500 12G -- cargo test --offline --test xcii218_sealed_targets
```

Output (verbatim, test lines):

```
running 5 tests
test the_selected_ops_are_outside_the_touched_set ... ok
test the_manifest_parses_and_has_twelve_targets ... ok
test every_hashed_object_exists_and_rehashes ... ok
test no_sealed_target_is_in_the_253 ... ok
test the_script_is_deterministic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.24s
```

Coverage of the five required checks:

1. `the_manifest_parses_and_has_twelve_targets` — 12 targets, 6/6 split, ≥6
   distinct ops, unique `(op, family)`, `madd` in `touched_ops`.
2. `no_sealed_target_is_in_the_253` — `coverage.csv` has 253
   `official_accepted` rows; every selected task is a row and none is one of
   them.
3. `the_selected_ops_are_outside_the_touched_set` — no selected op is in
   `touched_ops`; `madd` is in it.
4. `the_script_is_deterministic` — two `std::process::Command` runs are
   byte-identical to each other and to the committed manifest.
5. `every_hashed_object_exists_and_rehashes` — all 12 objects and all 12 specs
   exist and rehash to the recorded SHA-256.

## 6. Honest caveat

Local evidence cannot prove that **nobody has read** these twelve routines. The
touched set is derived from coverage rows, receipts and filenames; it cannot see
an unrecorded read, a conversation, or a model that absorbed the upstream tree
elsewhere. Selection is necessary, not sufficient. `SELECTION.md` §5 and
`PROTOCOL.md` therefore require the operator to attest the sealing condition,
and the hash commit is the freeze point: after the hash is committed, no hand
work on a sealed target, and a violation voids the run.

The 253 retrospective answers were built with the human proofs visible and are
excluded by rule 1; only routines outside them can be sealed.

## 7. `git status` (not committed)

```
 M tekmerion-discovery-001/PROTOCOL.md
?? research/receipts/xcii218-sealed-targets.md
?? research/sealed/
?? tests/xcii218_sealed_targets.rs
?? tools/select_sealed_targets.py
```

`git --no-pager diff --stat`: `tekmerion-discovery-001/PROTOCOL.md | 57 +++++`.
No other tracked file changed.
