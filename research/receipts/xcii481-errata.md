# XCII.481-ERRATA — sealed-pilot record, separate from the sealed receipt

- **Sealed receipt:** `research/receipts/xcii481-sealed-pilot.md`
- **Sealed receipt sha256:** `d556d54504ae193c195cebe4dc6cd2733ef07d27119d3a11afcdd0da29a75d79`
  (12,854 bytes, restored byte-for-byte; the withholding records bind this digest)
- **Rule established by this erratum:** a sealed receipt is immutable. Corrections are written to a
  separate errata file that cites the sealed digest; the sealed file is never appended to or edited.

## 1. What was wrong with the first record

The first version of this erratum was appended to `xcii481-sealed-pilot.md` after the receipt digest
had been recorded in `research/protocols/withholding.json`. That broke the seal: the recorded digest
no longer matched the file it named. The receipt has now been restored to its original 12,854 bytes
(digest above), and the correction lives here instead.

## 2. The correction: repo-root-relative compiler template

The first harness run used the template `tools/sealed_compiler.sh …`. `tools/sealed_bench.py` runs
the engine with `cwd` set to the per-target work directory, so the dispatcher was not found and all
12 targets were reported `crashed` (`exit 127`). That was an infrastructure path error, not a target
outcome. `tools/sealed_bench.py` now resolves a path-shaped, non-absolute executable in the template
against the repository root; bare command names keep the normal `PATH` lookup.

The exact relative invocation now reproduces the recorded result:

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_CSV research/axis-a/sealed-results.csv
```

No result row changed: **0 proved, 12 refused, 0 crashed**. The sealed receipt's result is unchanged;
only the invocation contract is corrected. The `sealed-results.csv` is the harness output from the
corrected run.

## 3. Boundary (restated, not a new claim)

`proved` in this harness means the construction engine returned success, not a kernel verdict. The
pilot is a real withheld-input construction run, not a filesystem-isolated blind verification
experiment; the engine still runs against the repository tree. T11.89.10 records the isolation work.
No coverage row changes.
