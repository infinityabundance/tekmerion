# XCII.468 — sealed harness and withholding-validator machinery check

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `ef47e9e` (work uncommitted at the time of writing).
- **Task:** P0.1 / T11.86.1.1–.2, machinery audit only.
- **Outcome:** the shipped `tools/sealed_bench.py` classifies all three synthetic
  fixtures correctly (valid → proved; invalid binary → refused; invalid spec →
  refused) and the withholding validator accepts the declared protocol with
  **0 records**. There is still **no real sealed run**, no external population
  and no external evaluator. No theorem is claimed.

## 1. Withholding protocol

```sh
$ python3 tools/evidence_dimensions.py --check-withholding research/protocols/withholding.json
records 0
accepted 0
```

The protocol is declared (`status: defined-no-runs`); it has no verified record.
This is the honest state: the validator works, but independence is still
`unknown` for every task.

## 2. Synthetic sealed harness — first attempt (usage error)

```sh
$ python3 tools/sealed_bench.py \
    --manifest tests/fixtures/sealed/manifest.json \
    --compiler "python3 tests/fixtures/sealed/synthetic_compiler.py --arch {arch} --object {object} --statement {statement} --out {out}" \
    --out /tmp/sealed-selftest.csv
SEALED_SUMMARY synthetic=true tasks=3
SEALED_CATEGORY synthetic=true status=valid expected=proved observed=crashed count=1
SEALED_CATEGORY synthetic=true status=invalid_binary expected=refused observed=crashed count=1
SEALED_CATEGORY synthetic=true status=invalid_spec expected=refused observed=crashed count=1
...
```

All three crashed because the compiler template used a path relative to the
harness's temporary workdir, not the repository. This is a harness-usage error,
not a protocol verdict. It is recorded rather than hidden.

## 3. Synthetic sealed harness — corrected absolute path

```sh
$ python3 tools/sealed_bench.py \
    --manifest tests/fixtures/sealed/manifest.json \
    --compiler "python3 /mnt/1tb_kingston/Tekmerion/tests/fixtures/sealed/synthetic_compiler.py --arch {arch} --object {object} --statement {statement} --out {out}" \
    --out /tmp/sealed-selftest.csv
SEALED_SUMMARY synthetic=true tasks=3
SEALED_CATEGORY synthetic=true status=valid expected=proved observed=proved count=1
SEALED_CATEGORY synthetic=true status=invalid_binary expected=refused observed=refused count=1
SEALED_CATEGORY synthetic=true status=invalid_spec expected=refused observed=refused count=1
SEALED_OBSERVED synthetic=true status=valid proved=1 refused=0 crashed=0
SEALED_OBSERVED synthetic=true status=invalid_binary proved=0 refused=1 crashed=0
SEALED_OBSERVED synthetic=true status=invalid_spec proved=0 refused=1 crashed=0
SEALED_CORRECT synthetic=true status=valid correct=1 incorrect=0
SEALED_CORRECT synthetic=true status=invalid_binary correct=1 incorrect=0
SEALED_CORRECT synthetic=true status=invalid_spec correct=1 incorrect=0
SEALED_CSV /tmp/sealed-selftest.csv
```

The result CSV is synthetic (`synthetic=true`), written to `/tmp`, and is not a
benchmark result. The fixture engine only checks sentinel markers; it proves no
theorem.

## 4. What is established and what is not

Established:

- the harness reads the manifest, recomputes object/spec digests, excludes the
  validation proof and upstream proof text from the construction workdir, and
  classifies proved/refused/crashed separately;
- the synthetic corpus exercises one valid and two invalid targets;
- the withholding validator runs and correctly reports zero records;
- the fixture engine never reads `proofs/`.

Not established:

- no real external supplier, no unseen population, no 30–50-target family;
- no frozen engine that consumes sealed inputs (the in-repo emitters read the
  benchmark tree, as the protocol says);
- no withheld real proofs, no independent adjudication of a real answer;
- no kernel verdict, no coverage change, no independent-synthesis claim.

## 5. Commands and scope

Only Python harnesses were run. No cargo, no HOL, no network, no source or test
change. `git status --short` after the work:

```text
(clean before this receipt; the receipt is the only new file)
```
