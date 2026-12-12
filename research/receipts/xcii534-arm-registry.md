# XCII.534 — ARM registry coverage and the sealed-census operation tokens (T11.91.2)

Date: 2026-12-12
Repository branch: `staging` (not switched, not committed, not pushed)
HEAD at the run: `88f4d745d63bf3d21ea28889c29237c160b8cdc1`
Fresh local freeze tag: `freeze-sealed-population2-xcii534` → `88f4d74…` (not pushed)

**Result in one line:** the ARM operation registry grew from **231/463** to
**295/463** recognised ledger rows and admits all **18/18** sealed-census ARM
tasks. Every one of the 18 now reaches a typed `REFUSED by structure`; the
sealed rerun is **0 proved / 35 refused / 0 crashed**, unchanged. `recognised`
is **not** `constructed`: no close was added, no answer was emitted, and no
theorem is claimed.

## 1. What the registry is, and what changed

`op_of` in `src/tools/emit.rs` admitted a task only when a token in
`BIGNUM_OPS` followed a `bignum_` infix. A task with an absent token was
refused as `not a bignum ... task` and never reached structural analysis; a
bare-stem id (`arm.edwards25519_*`) had no `bignum_` at all.

The change is two ARM-scoped token lists plus a grammar branch, so no x86 id
changes route (the shared `op_of` is consulted by both emitters, and `emit_x86`
derives an unknown token from the decoded artifact):

- `ARM_BIGNUM_OPS` — `amontsqr`, `demont`, `inv`, `montinv`, `sqrt`
  (still spelled after `bignum_`, consulted only for `arm.` ids).
- `ARM_STEM_OPS` — `edwards25519_decode`, `edwards25519_encode`,
  `edwards25519_epadd`, `edwards25519_epdouble`, `edwards25519_pdouble`,
  `edwards25519_pepadd`, `edwards25519_scalarmulbase`,
  `edwards25519_scalarmuldouble` (bare stems, `_alt` admitted by the same
  boundary rule).
- `op_of` now tries the shared `BIGNUM_OPS` first, then the ARM list for `arm.`
  ids, then the bare-stem list for `arm.` ids without a `bignum_` infix.
- `build_arm_with_spec` reports a parse failure for an admitted census token as
  `REFUSED by structure: … its postcondition has no ARM constructor: <original
  reason>`, so the census classifies the stage rather than guessing. The
  original reason is retained verbatim.

No alias maps one mathematical operation onto another: each added token is the
task-id stem the census task already carries; `_alt` shares its base token
because it is the same operation (alternate implementation).

### Diff (verbatim, registry hunks)

```diff
@@ -32780,7 +32780,20 @@ pub fn build_arm_with_spec(
-    let spec = parse_spec(&query)?;
+    let spec = match parse_spec(&query) {
+        Ok(spec) => spec,
+        Err(reason) if is_arm_census_op(op) => {
+            return other(format!(
+                "REFUSED by structure: {task:?} ({op}) is admitted by the operation \
+                 registry but its postcondition has no ARM constructor: {reason}"
+            ));
+        }
+        Err(reason) => return Err(EmitError::Other(reason)),
+    };
@@ -35684,6 +35700,41 @@ const BIGNUM_OPS: &[&str] = &[
+const ARM_BIGNUM_OPS: &[&str] = &["amontsqr", "demont", "inv", "montinv", "sqrt"];
+
+const ARM_STEM_OPS: &[&str] = &[
+    "edwards25519_decode",
+    "edwards25519_encode",
+    "edwards25519_epadd",
+    "edwards25519_epdouble",
+    "edwards25519_pdouble",
+    "edwards25519_pepadd",
+    "edwards25519_scalarmulbase",
+    "edwards25519_scalarmuldouble",
+];
+
+fn is_arm_census_op(op: &str) -> bool {
+    ARM_BIGNUM_OPS.contains(&op) || ARM_STEM_OPS.contains(&op)
+}
+
+fn op_token_boundary(rest: &str, op: &str) -> bool {
+    rest.starts_with(op) && matches!(rest.as_bytes().get(op.len()), Some(b'_') | Some(b'.'))
+}
@@ -35696,16 +35747,29 @@ fn op_of(task: &str) -> std::result::Result<String, String> {
-    let at = find_from(task.as_bytes(), b"bignum_", 0).ok_or_else(|| {
-        format!("not a bignum ... task: {task:?}")
-    })?;
-    let rest = &task[at + "bignum_".len()..];
-    for &op in BIGNUM_OPS {
-        if rest.starts_with(op) && matches!(... Some(b'_') | Some(b'.')) {
-            return Ok(op.to_string());
+    let is_arm = task.starts_with("arm.");
+    if let Some(at) = find_from(task.as_bytes(), b"bignum_", 0) {
+        let rest = &task[at + "bignum_".len()..];
+        for &op in BIGNUM_OPS {
+            if op_token_boundary(rest, op) { return Ok(op.to_string()); }
+        }
+        if is_arm {
+            for &op in ARM_BIGNUM_OPS {
+                if op_token_boundary(rest, op) { return Ok(op.to_string()); }
+            }
+        }
+    } else if is_arm {
+        let after = &task["arm.".len()..];
+        let base = after.split('.').next().unwrap_or(after);
+        for &op in ARM_STEM_OPS {
+            if base == op || base.starts_with(op) && base.as_bytes().get(op.len()) == Some(&b'_') {
+                return Ok(op.to_string());
+            }
         }
     }
```

Tests (in `src/tools/emit.rs`, `mod arm_registry_coverage_tests`): one test per
new token (`every_census_token_is_admitted`), the `_alt` sibling rule, the
unchanged `.word_` and `bignum_muladd10` paths, a negative control
(`an_unknown_operation_still_refuses`), an x86 deferral guard
(`x86_ids_keep_the_deferred_route`), and a reconciliation test
(`the_coverage_report_reconciles_with_the_csv`).

## 2. Coverage metric

`tools/arm_registry_coverage.py` reads the registry lists **from
`src/tools/emit.rs`** (not a hand-typed copy), classifies all 463 ARM rows of
`research/axis-a/coverage.csv` with the same grammar, and marks the census
tasks. Outputs: `research/axis-a/arm-registry-coverage.json` (per-row detail and
counts) and `.md`.

Before (registry at `HEAD`), generated with
`--registry-source <(git show HEAD:src/tools/emit.rs)`:

```
arm_registry_recognised 231/463
census_registry_recognised 0/18
census_missing_op_tokens: ["amontsqr", "demont", "edwards25519_decode", "edwards25519_encode", "edwards25519_epadd_alt", "edwards25519_epdouble_alt", "edwards25519_pdouble_alt", "edwards25519_pepadd_alt", "edwards25519_scalarmulbase_alt", "edwards25519_scalarmuldouble_alt", "inv", "montinv", "sqrt"]
```

After (working tree):

```
$ python3 tools/arm_registry_coverage.py --census research/sealed/population2/sealed-refusals-xcii534.json
arm_registry_recognised 295/463
census_registry_recognised 18/18
census_missing_op_tokens: []
wrote research/axis-a/arm-registry-coverage.json
wrote research/axis-a/arm-registry-coverage.md
```

The 64 newly recognised rows are exactly the census families:
`amontsqr` 1, `demont` 6, `inv` 15, `montinv` 9, `sqrt` 6, `edwards25519` 27.
The report reconciles: a lib test recomputes `arm_rows`, `recognised`,
`missing`, `by_registry_op` and the census count from the CSV with `op_of` and
asserts equality (`test result: ok`).

### Next-stage reason per admitted token (verbatim from the rerun census)

| token | census tasks | stage | next-stage reason (prefix) |
| --- | ---: | --- | --- |
| `amontsqr` | 1 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `demont` | 4 | structure | `REFUSED: the emitted tactic contains an unknown-operation placeholder (unknown operation)` |
| `inv` | 3 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `montinv` | 1 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `sqrt` | 1 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `edwards25519_decode` | 1 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `edwards25519_encode` | 1 | structure | `… has no ARM constructor: unrecognised postcondition equality shape` |
| `edwards25519_epadd` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |
| `edwards25519_epdouble` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |
| `edwards25519_pdouble` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |
| `edwards25519_pepadd` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |
| `edwards25519_scalarmulbase` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |
| `edwards25519_scalarmuldouble` | 1 | structure | `… has no ARM constructor: cannot find nonoverlapping shape in query` |

None of these shapes has a constructor for its postcondition. The token is
registered only so the refusal moves past the registry; the build then names the
gap, and the census classifies it as `structure`.

## 3. Sealed rerun (verbatim)

A fresh freeze is required because the XCII.529 v2 freeze (`f59117f`) predates
two tracked `tools/` files, so the legacy `tools/` scope would refuse the
current tree. A new local tag was created at `HEAD` and a **new** manifest
(`guard-manifest-xcii534.json`, a new file; the XCII.527 manifest is untouched)
records the same 35 ids.

```
$ git --no-pager tag freeze-sealed-population2-xcii534 88f4d745d63bf3d21ea28889c29237c160b8cdc1
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-xcii534^{commit}'
88f4d745d63bf3d21ea28889c29237c160b8cdc1
```

Bench (35 targets):

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=…/guard-manifest-xcii534.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-xcii534 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results-population2-xcii534.csv \
    --workdir /tmp/xcii534-bench --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CSV research/axis-a/sealed-results-population2-xcii534.csv
cap.sh: group=3919860 rc=0 sampled_group_peak_rss_kb=194432 max_process_vmhwm_kb=25512
```

Census:

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=…/guard-manifest-xcii534.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-xcii534 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler research/sealed/population2/census_compiler.sh \
    --out-json research/sealed/population2/sealed-refusals-xcii534.json \
    --out-md research/sealed/population2/sealed-refusals-xcii534.md --cap 8G
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=1
CENSUS_STAGE stage=structure count=21
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=0
CENSUS_STAGE stage=unknown count=13
CENSUS_WROTE json=research/sealed/population2/sealed-refusals-xcii534.json md=research/sealed/population2/sealed-refusals-xcii534.md tasks=35
cap.sh: group=3922862 rc=0 sampled_group_peak_rss_kb=48344 max_process_vmhwm_kb=24368
```

Stage distribution, before → after:

| stage | XCII.527 (sealedguard2) | XCII.534 |
| --- | ---: | ---: |
| emit | 0 | 0 |
| close | 1 | 1 |
| structure | 3 | **21** |
| parse | 0 | 0 |
| registry | **18** | **0** |
| unknown | 13 | 13 |
| total | 35 | 35 |

The 18 ARM registry refusals became 18 structure refusals. The 13 x86
`unknown` and the 1 x86 `close` are unchanged (the new tokens are ARM-scoped).
`answer_bytes` is 0 for all 35; every exit code is 1; no crash. The result CSV
has 35 data rows, all `observed_outcome=refused`.

## 4. Non-regression (verbatim)

The 100-variant x86 `madd` sweep was regenerated with the release `emit_x86`
and compared entry by entry with `.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1200 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/release/emit_x86 /tmp/sweep-after.json
cap.sh: group=3919274 rc=0 sampled_group_peak_rss_kb=31096 max_process_vmhwm_kb=22228
ALL 100 BYTE-IDENTICAL
counts: {'schedule_reordering': 50, 'instruction_substitution': 50}
standard madd occurrences in sweep: 27 bytes: {169177}
```

```
$ sha256sum .bench/xcii521/standard/madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii521/standard/madd.answer
$ stat -c '%s bytes' .bench/xcii521/standard/madd.answer
169177 bytes
```

Tests and lints:

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 931 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=3926659 rc=0 sampled_group_peak_rss_kb=25724 max_process_vmhwm_kb=106376

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 173 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=3927680 rc=0 sampled_group_peak_rss_kb=7415756 max_process_vmhwm_kb=3409456

$ tools/cap.sh --timeout 1200 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.36s
cap.sh: group=3930544 rc=0 sampled_group_peak_rss_kb=1871860 max_process_vmhwm_kb=928772
```

`free -g` before the runs showed 102 GiB available and the project volume had
well over the 3 GB floor; no HOL run was made.

## 5. Boundary

- `recognised` means the task id passes the ARM operation registry. It does
  **not** mean a close, an answer, or a checked theorem exists. All 18 census
  tasks still refuse, now at `structure`, with the exact reason recorded above.
- No theorem is claimed without a kernel verdict. This task emitted no answer
  (`answer_bytes=0`) and ran no HOL Light build.
- The sealed guard's legacy `tools/` scope does not bind the Rust producer in
  `src/tools` (`research/receipts/ix59-freeze-closure.md`); the rerun therefore
  does not cryptographically bind the modified `src/tools/emit.rs`. It binds the
  35 declared ids, the extracted queries and the decoded objects, exactly as the
  XCII.527 guard did. This is reported, not papered over.
- The result is scoped to population 2, `harness-manifest.json` SHA-256
  `6d345fab…` (unchanged), the two emitters as built, and one run per target.

## 6. Files

Changed:
- `src/tools/emit.rs` — registry lists, `op_of` grammar, typed ARM parse refusal,
  and the `arm_registry_coverage_tests` module.

New:
- `tools/arm_registry_coverage.py`
- `research/axis-a/arm-registry-coverage.json`
- `research/axis-a/arm-registry-coverage.md`
- `research/axis-a/sealed-results-population2-xcii534.csv`
- `research/sealed/population2/guard-manifest-xcii534.json`
- `research/sealed/population2/sealed-refusals-xcii534.json`
- `research/sealed/population2/sealed-refusals-xcii534.md`
- `research/receipts/xcii534-arm-registry.md` (this file)

Tag (local, unpushed): `freeze-sealed-population2-xcii534`.

```
$ git --no-optional-locks status --short
 M src/tools/emit.rs
?? research/axis-a/arm-registry-coverage.json
?? research/axis-a/arm-registry-coverage.md
?? research/axis-a/sealed-results-population2-xcii534.csv
?? research/sealed/population2/guard-manifest-xcii534.json
?? research/sealed/population2/sealed-refusals-xcii534.json
?? research/sealed/population2/sealed-refusals-xcii534.md
?? tools/arm_registry_coverage.py
```

(The receipt file itself is the eighth untracked path once written; `target/`
and `.bench/` are ignored.)

### Artefact digests

```
180e04fa5060f43604e1648cad8648c0004aebecf6cb689bce16a6d44de7f12f  research/axis-a/arm-registry-coverage.json
d812082fa8f71a8d54ea03cfe15b8e73cbf4aa398ed4b1e5e1b31128d3676e45  research/axis-a/arm-registry-coverage.md
a01ad550d623e668316c23dfee4f4bc55310917ef54c37434c17fa2aae52a9ff  research/axis-a/sealed-results-population2-xcii534.csv
65964748f8edefd69c18cb64996b03f146c602645add1a8a5390c692370870fe  research/sealed/population2/sealed-refusals-xcii534.json
1acae7cbc5d8c5ab8a217d1756ae28bc7509978fb9c6e0db0960cebd6d3c29df  research/sealed/population2/sealed-refusals-xcii534.md
3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728  research/sealed/population2/guard-manifest-xcii534.json
e07867d377c19653d7699543fa7b9d6fcca4d215077f4fa23f2e37531410c5a7  tools/arm_registry_coverage.py
```
