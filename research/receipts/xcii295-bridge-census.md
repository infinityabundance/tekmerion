# XCII.295 — bridge dependency census for the generated answers

**Status:** measurement only. This receipt quantifies the dependency-addressed
opportunity for **T11.49.10.1**; it is **not** the assembly change itself.

**Invariants held:** the judged artefact (`inlined_answer`) and every emitted
tactic are **byte-identical** to before this change. The census is a read-only
side channel that exists only when `--bridge-census-out` is supplied.

## 1. What was added

### 1.1 API (`src/tools/emit.rs`)

```rust
pub struct BridgeDependencyCensus {
    pub total_phrases: usize,
    pub kept_phrases: usize,
    pub total_bytes: usize,
    pub kept_bytes: usize,
    pub kept_names: Vec<String>,   // sorted union of kept top-level bindings
}

pub fn bridge_dependency_census(tactic: &str, repo: &Path)
    -> Result<BridgeDependencyCensus>;
```

The function reads `tools/bridge.ml`, splits it with `phrases_from`, runs the
existing `solver_free_bridge_phrases` selector, and reports:

* `total_phrases` / `total_bytes` — the full `bridge.ml` phrase set;
* `kept_phrases` / `kept_bytes` — the comment-stripped solver-free subset;
* `kept_names` — the sorted union of `top_level_definitions` over the kept
  phrases.

It returns `Err` when the selector refuses (for example, a SAT definition is
reached). It never assembles or writes an answer.

### 1.2 Flag (`run_arm` and `run_x86`)

`--bridge-census-out <path>` is parsed in the shared `parse_emit_args`, so it is
accepted by both CLIs (`src/bin/emit.rs` → `run_arm`, `src/bin/emit_x86.rs` →
`run_x86`). When set **and** `--mode answer` builds an answer, the emitter
writes one record for the **raw tactic** (before inlining), gated on the flag:

```json
{"arch": "...", "kept_bytes": N, "kept_names": ["..."],
 "kept_phrases": N, "task": "...", "total_bytes": N, "total_phrases": N}
```

Keys are emitted through `json::encode` over a `BTreeMap` (sorted), and the file
ends with one newline. With the flag absent nothing is written and no emitted
byte changes.

## 2. Method

The census was run over the **210 `generated` rows** of
`research/axis-a/coverage.csv`:

* the **34 held-out-family** rows were run under their authorized spent
  manifest, using each task's `primary_manifest` from
  `research/axis-a/heldout-reemission.json`, with
  `--spent --spent-manifest <path>` (as in XCII.294);
* the remaining 176 rows were run in the default mode.

For each row the emitter was invoked as, for example,

```
target/debug/emit --task <task> --mode answer \
  --out <tmp>/<i>.tactic --bridge-census-out <tmp>/<i>.census.json
```

(the held-out rows additionally pass `--spent --spent-manifest <manifest>`).
The output is `research/axis-a/bridge-dependencies.json`, schema
`tekmerion.bridge-dependencies.v1`, one record per task.

All 34 spent records name the manifest that `heldout-reemission.json` records as
`primary_manifest`; the check is asserted by the driver and re-verified from the
committed JSON.

The full `tools/bridge.ml` set is **346 phrases / 311,243 bytes**. (The judged
answer also inlines `csat_lib.ml` and the Cadical sources; the census measures
the bridge library only, as specified.)

## 3. Aggregate results

`tools/bridge.ml` full set: **346 phrases / 311,243 bytes**.

| population | tasks | mean kept phrases | median kept phrases | mean kept bytes | median kept bytes |
|---|---:|---:|---:|---:|---:|
| selector-accepted | 166 | 0.01494 | 0.00000 | 0.01092 | 0.00000 |
| accepted, kept > 0 | 4 | 0.61994 | 0.63873 | 0.45301 | 0.46809 |

* **210** generated rows in total: **166** selector-accepted, **44** refused.
* The 44 refusals are the solver-assisted `add`/`sub`/`neg`/`double` routes
  (11 of each op) whose raw tactic uses the SAT reference close; the selector
  refuses with `solver-free bridge reached a SAT definition in phrase 60`.
  No answer is emitted under `--bridge-census-out` for those rows; the record
  carries `refused` and `null` kept counts.
* Of the 166 accepted rows, **162 keep zero `bridge.ml` phrases**: their raw
  tactic is self-contained (the `arith_close_arm` template, or a route whose
  support lives outside `bridge.ml`). The four rows that keep a non-empty
  subset are the ARM p25519 algebraic closes:

| task | kept / total phrases | kept / total bytes | kept frac (phrases) |
|---|---:|---:|---:|
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | 221 / 346 | 145,689 / 311,243 | 0.6387 |
| `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | 221 / 346 | 145,689 / 311,243 | 0.6387 |
| `arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT` | 224 / 346 | 148,048 / 311,243 | 0.6474 |
| `arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | 192 / 346 | 124,555 / 311,243 | 0.5549 |

* Accepted sums: **858 / 57,436** kept phrases and **563,981 / 51,666,338**
  kept bytes over the 166 tasks (the denominators are the per-task full-set
  totals repeated).
* Union of kept binding names: **278** distinct names.
* Intersection of kept binding names across all accepted tasks: **empty**.
* Most-kept bindings: the top names are all kept by the same four p25519 tasks
  (the only tasks with a non-empty kept set), for example `BITVAL_AS_VAL`,
  `BRIDGE_ALGEBRA_TAC`, `BRIDGE_ALG_NORM_ASSUM`, `BRIDGE_ALG_NORM_TAC`,
  `BRIDGE_AND_MASK_FACTS_TAC`, `BRIDGE_ADD_REF_ALG_TAC`, `BRIDGE_FINISH_KEEP_ALG_TAC`.

The measurement therefore separates three cases: (a) 4 answers where the
selector keeps ~55–65 % of the phrases (~40–48 % of the bytes); (b) 162 accepted
answers where the selector keeps none of `bridge.ml` (the inlined library is
dead weight for those tactics); and (c) 44 SAT-route answers where the
solver-free selector does not apply at all.

## 4. Determinism

Two independent runs of the corpus driver produced byte-identical output:

```
$ cmp research/axis-a/bridge-dependencies.json /tmp/…/run_final2.json
cmp: identical
```

Per-record JSON is emitted through `json::encode` over a `BTreeMap`
(sorted keys), the aggregate is sorted, and the task list is sorted, so the file
contains no timestamps, paths, or run-dependent ordering.

## 5. Byte-identity anchors (flag absent)

Rebuilt and re-emitted with `--bridge-census-out` absent:

```
$ TEKMERION_STRICT_ZT=1 target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/…/g_madd.tactic
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  (470313 B)

$ target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/…/g_add.tactic
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  (376129 B)

$ target/debug/emit_x86 \
    --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/…/g_xadd.tactic
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  (372319 B)
```

All three required anchors match. The change touches no code on the answer
assembly path; it only adds the optional side output.

## 6. Validation

* `tools/cap.sh 12G -- cargo build --offline` → rc=0.
* `tools/cap.sh 12G -- cargo test --offline` → **183** `test result: ok`
  blocks, **0 FAILED**. (One earlier run hit the known parallel-fixture race in
  `tests/adjudicate_bin.rs::a_matching_recorded_answer_digest_is_admitted`; the
  test passes in isolation and the clean re-run above is fully green.)
* New census tests (3) live in `tests/tools_emit.rs`
  (`bridge_census_reports_a_bounded_subset_of_the_bridge`,
  `bridge_census_is_deterministic`,
  `bridge_census_keeps_the_referenced_lemma_and_not_an_unrelated_one`).
  `tools/check_claims.sh tests/tools_emit.rs 18` → OK.
* `tools/cap.sh 12G -- cargo clippy --offline -- -D warnings` → clean.
* `tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings` → clean.
* Goldens unchanged; the three anchors above are the pin.

## 7. Scope statement

This is a **measurement for T11.49.10.1**, not the dependency-addressed assembly
change. The judged artefact and every emitted tactic are unchanged. Adopting the
subset would require rebinding answers and is deliberately out of scope here.
