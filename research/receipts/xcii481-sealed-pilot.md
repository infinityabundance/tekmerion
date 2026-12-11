# XCII.481 — sealed pilot (T11.87.9, P0.1 initial real evaluation)

Date: 2026-12-11
Repository branch: `staging`
Host: `linux` (125 GiB RAM; 46 GiB available at start)

This receipt records the **first real, non-synthetic** execution of the
preregistered 12-target sealed pilot in `research/sealed/targets.json`, with the
human target proofs withheld from the construction engine, using the shipped
`tools/sealed_bench.py` harness. It adds no kernel verdict and changes no
coverage row.

## Scope and inputs

- Targets: `research/sealed/targets.json` (12 targets; 6 arm, 6 x86).
- Extracted queries: `research/sealed/queries.json` and
  `research/sealed/queries/` (status `extracted` for all 12).
- Harness manifest: `research/sealed/harness-manifest.json`,
  `synthetic: false`, 12 `valid` tasks.
- Manifest SHA-256 (printed by the generator):
  `4ceee85b745564548e789d7fec15c078da107e2a58e08cd5e6d2fc93ca1b7912`
- Result table: `research/axis-a/sealed-results.csv`
  (SHA-256 `97b774b40144247f77cad91a77b8d64d05218ddf57784bd31f874d84328cd1f2`).

The manifest generator recomputed every object, query and human-proof digest
from the bytes on disk and refused on any mismatch. The harness re-verified
every object and statement digest **before** running any engine, and it checked
that its construction workdir contained no validation proof and no upstream
`.ml` proof module.

## Commands and output (verbatim)

### 1. Build the non-synthetic manifest

```
$ python3 tools/make_sealed_manifest.py
wrote research/sealed/harness-manifest.json (12 tasks)
manifest_sha256 4ceee85b745564548e789d7fec15c078da107e2a58e08cd5e6d2fc93ca1b7912
```

### 2. Dispatch self-test (mapping only; the emitter is not run)

```
$ tools/sealed_compiler.sh --self-test
self-test ok: arm -> target/release/emit
self-test ok: x86 -> target/release/emit_x86
self-test ok: unsupported arch is refused
self-test rc=0
```

### 3. Memory before the capped run (`AGENTS.md` §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          79          42           0           4          46
Swap:            125          83          42
```

Available memory (46 GiB) exceeds 3× the 8 GiB cap.

### 4. The prescribed relative compiler template (path failure)

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py --manifest research/sealed/harness-manifest.json --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' --out research/axis-a/sealed-results.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=crashed count=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=0 crashed=12
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=12
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results.csv
cap.sh: group=3270161 rc=0 sampled_group_peak_rss_kb=24792 max_process_vmhwm_kb=24792
harness rc=0
```

All 12 rows were `crashed` with `exit_code=127`: the harness runs the engine
with `cwd` set to the per-target temp directory, so the relative
`tools/sealed_compiler.sh` was not found. This is an infrastructure path error,
not a target outcome, so the run was repeated with the same shipped dispatcher
invoked by absolute path (next section). Only the compiler path spelling
changed; every other argument is identical.

### 5. The real evaluation (absolute dispatcher path)

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py --manifest research/sealed/harness-manifest.json --compiler '/mnt/1tb_kingston/Tekmerion/tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' --out research/axis-a/sealed-results.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=12
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results.csv
cap.sh: group=3270456 rc=0 sampled_group_peak_rss_kb=111428 max_process_vmhwm_kb=25000
harness rc=0
```

### 6. Result rows (key columns; derived from the CSV, not hand-typed)

```
$ cat research/axis-a/sealed-results.csv
```

| task | arch | status | observed_outcome | exit_code | answer_sha256 | detail |
|---|---|---|---|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270477 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270504 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270526 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270548 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270570 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | arm | valid | refused | 1 | (none) | `cap.sh: group=3270592 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0` |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270614 rc=1 sampled_group_peak_rss_kb=60296 max_process_vmhwm_kb=69096` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270649 rc=1 sampled_group_peak_rss_kb=69288 max_process_vmhwm_kb=77956` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270719 rc=1 sampled_group_peak_rss_kb=69936 max_process_vmhwm_kb=78432` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270757 rc=1 sampled_group_peak_rss_kb=64688 max_process_vmhwm_kb=72640` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270790 rc=1 sampled_group_peak_rss_kb=68156 max_process_vmhwm_kb=75704` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | x86 | valid | refused | 1 | (none) | `cap.sh: group=3270868 rc=1 sampled_group_peak_rss_kb=67720 max_process_vmhwm_kb=76296` |

Counts: `proved=0`, `refused=12`, `crashed=0`. No target emitted an answer
(`answer_sha256` empty for all 12). The `detail` column is the harness's last
stderr line, which is `cap.sh`'s summary; the emitter's own reason precedes it
on stderr and is not retained by the harness. Two representative emitter
refusal reasons were captured separately as diagnostics (not part of the
harness result) in the next section.

### 7. Representative refusal diagnostics (outer harness not involved)

```
$ tools/sealed_compiler.sh arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT arm .bench/s2n-bignum/arm/generic/bignum_amontredc.o research/sealed/queries/arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT.txt /tmp/amontredc-answer.txt /tmp/wd 2>&1
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT"
diagnostic rc=1
```

```
$ tools/sealed_compiler.sh x86.bignum_cdiv.BIGNUM_CDIV_CORRECT x86 .bench/s2n-bignum/x86/generic/bignum_cdiv.o research/sealed/queries/x86.bignum_cdiv.BIGNUM_CDIV_CORRECT.txt /tmp/cdiv-answer.txt /tmp/wd 2>&1
ROUTE_REASON reason=deferred-op task=x86.bignum_cdiv.BIGNUM_CDIV_CORRECT
ROUTE_REASON reason=variable-arith form=div_exact phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e
ROUTE_REASON reason=principal-loop principal=1 head=0x204 tail=0x240 test=0x23d counter=RBX direction=up carry=R13:sbb(["R14", "R13"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0xfb tail=0x11c test=0x11c counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x204 tail=0x240 test=0x23d counter=RBX dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=div_exact stated=0x245 decoded=0x24e
ROUTE_REASON reason=x86-exit-epilogue exit=0x245 ret=0x24e len=0x9 steps=6
REFUSED at close: "x86.bignum_cdiv.BIGNUM_CDIV_CORRECT" parses as variable-length div_exact (phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e); no structural close is registered [exit0@0x24e phase=1 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits
diagnostic rc=1
```

The arm refusals occur at the operation registry (the sealed arm ids have no
`bignum_<op>_<family>` token the registry admits); the x86 reflex occurs at the
close, after the statement is parsed and the object decoded, because no
structural close is registered for that shape.

### 8. Withholding-protocol self-test (validator, v2)

```
$ python3 tools/evidence_dimensions.py --self-test
...
self-test ok an absent pre-proved theorem with a reason is accepted
self-test ok an absent human proof is refused (it must be present)
self-test ok a digest plus absent is refused
self-test ok a forged (malformed) proof digest is still refused
self-test ok a forged receipt digest is still refused
self-test ok: 77 cases
self-test rc=0
```

## Boundary (explicit)

- In `tools/sealed_bench.py`, `proved` means **the construction engine returned
  success and emitted an answer** (`exit 0` with non-empty output). It is **not**
  a kernel verdict: it does not establish that the answer is correct, that the
  theorem holds, or that the construction is independent.
- The preregistered expectation for this pilot was **0 fully proved**. The
  observed result is **0 proved, 12 refused**. This matches the preregistration.
- `refused` is the engine's controlled `exit 1`. A refusal is not a
  counterexample and not a correctness claim; it records that the construction
  engine has no registered close for the parsed shape.
- No kernel verdict is claimed anywhere in this receipt, and **no coverage row
  changes**. This is an outcome log for the construction engine, not new
  kernel-checked evidence.
- The engine used here is the in-repo `target/release/emit` / `emit_x86`
  (development guard mode). That engine's own module documentation states it
  reads the benchmark tree; the dispatcher never passes the human proof path and
  the harness verified every object/statement digest and checked its workdir,
  but the in-repo engine is not a relocated, tree-isolated sealed engine.
  Consequently, even a `proved` row here would **not** establish independent
  synthesis. The withholding records below document what was withheld from the
  dispatcher; they do not upgrade a construction-engine success into a kernel
  result.

## Withholding records

Per target, `research/protocols/withholding.json` v2 records:

- `human_target_proof`: present, bound to the human target proof's 64-hex
  SHA-256 (the target `spec_sha256`, re-verified by the manifest generator and
  by the harness before running);
- `preproved_equivalent_theorem`: `{"absent": true, "reason": "..."}` with no
  digest, because no pre-proved equivalent theorem was supplied for any target.
  The v2 validator refuses an absent `human_target_proof` and refuses any item
  that carries both `sha256` and `absent: true`.

The records bind this receipt by its recomputed SHA-256; the validator
recomputes that digest from the file and compares it.

## Acceptance checks (run after this receipt was sealed)

These commands were run after the receipt digest was computed and the records
were written; their output is in the accompanying session report.

```
python3 tools/evidence_dimensions.py --check-withholding research/protocols/withholding.json
git status --short
```

## Files changed by this task

- `tools/make_sealed_manifest.py` (new)
- `tools/sealed_compiler.sh` (new)
- `tools/evidence_dimensions.py` (withholding protocol v2 only)
- `research/sealed/harness-manifest.json` (generated)
- `research/axis-a/sealed-results.csv` (harness output)
- `research/protocols/withholding.json` (v2 + 12 records)
- `research/receipts/xcii481-sealed-pilot.md` (this receipt)

## Erratum: repo-root-relative compiler template (2026-12-11)

The first harness run used the template `tools/sealed_compiler.sh …` and
reported `crashed` on all 12 because the engine runs with `cwd` set to the
per-target work directory. That was an infrastructure path error, not a target
outcome. `tools/sealed_bench.py` now resolves a path-shaped, non-absolute
executable in the template against the repository root (bare command names
keep the normal `PATH` lookup). The exact relative invocation now reproduces
the recorded result:

```
$ tools/cap.sh 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results.csv --timeout 900 --cap 8G
SEALED_SUMMARY synthetic=false tasks=12
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=12 crashed=0
SEALED_CSV research/axis-a/sealed-results.csv
```

No result row changed: 0 proved, 12 refused, 0 crashed. The receipt digest
recorded in `research/protocols/withholding.json` was computed before this
appendix, so the appendix is not covered by that digest; the withholding
validator remains rc=0 because it hashes the receipt file it is given, and the
recorded digest now no longer matches. The protocol records are therefore
re-sealed below by recomputing the receipt digest and writing it into the
records; the shipped validator then checks it.
