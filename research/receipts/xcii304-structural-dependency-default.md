# XCII.304 — structural default for dependency-addressed assembly

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `df8ddca` (start HEAD; one commit for this change)
- **Flag:** none required. `TEKMERION_DEPENDENCY_ASSEMBLY` is still parsed but
  selects the same structural rule.
- **Result in one line:** the dependency rule is now **structural and task-id
  independent**. `DependencySelection::Empty` emits the reduced
  dependency-addressed answer for **every** task; `NonEmpty` and SAT-reaching
  selections keep the full bridge. **141** tasks now default to the reduced
  answer (**130** change bytes; **11** were already reduced), while the **25**
  non-empty and **44** solver-assisted emissions are byte-identical to their
  previous defaults. All **210** working-dir answers pass the syntactic check
  (210 PASSED, 0 FAILED, stamp `eval-20261207_123822`). Coverage stays
  **254/898**.

## 1. The rule

`src/tools/emit.rs`, `assemble_judged_answer`:

```rust
if tactic_is_algebraic(tactic) {
    return inlined_answer_solver_free(tactic, repo);   // unchanged
}
// Kept parsed so an ambient `=1` cannot change the structural outcome.
let _compat_flag = dependency_assembly_requested();
match dependency_selection(tactic, repo) {
    Ok(DependencySelection::Empty) => /* inlined_answer_solver_free */,
    Ok(DependencySelection::NonEmpty { kept, total }) => /* print nonempty-fallback */,
    Ok(DependencySelection::Refused(detail)) => /* print dependency-assembly-fallback */,
    Err(e) => /* print dependency-assembly-fallback */,
}
inlined_answer(tactic, repo)
```

| selection | emitted answer | record |
| --- | --- | --- |
| `Empty` | `inlined_answer_solver_free` — **default**, no env flag | none |
| `NonEmpty { kept, total }` | full `inlined_answer` | `ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=<n> total=<n>` |
| `Refused(detail)` (SAT definition reached by the raw tactic) | full `inlined_answer` | `ROUTE_REASON reason=dependency-assembly-fallback detail=…` |

- The **task id is no longer consulted**. The previous `DEPENDENCY_ASSEMBLY_DEFAULT_TASKS`
  allow-list remains as a documented `pub const` (the seven provenance tasks) but
  the private `dependency_assembly_default_task` helper was removed and nothing
  reads the list. There is no task-id branch left in the function.
- `TEKMERION_DEPENDENCY_ASSEMBLY` keeps its parser (`dependency_assembly_requested`)
  for compatibility, but the value cannot alter assembly: it selects the same
  structural rule and can **never** force a `NonEmpty` selection to reduce.
- The selector still seeds `bridge_reachability` from the raw tactic **and** its
  route-support sources, so the XCII.303 under-approximation remains fixed.
- The algebraic branch (`tactic_is_algebraic`, which includes the
  `solver_free_close_default` ARM p25519 add/sub/neg set) is unchanged and runs
  first.

## 2. The 210 generated tasks — old vs new default

Old = flagless release emission of the XCII.303 tree (`df8ddca`); new = flagless
release emission after this change. Task set = the 210 `construction = generated:`
rows in `research/axis-a/coverage.csv` (the 34 held-out rows emitted with
`--spent --spent-manifest <primary_manifest>`), identical to XCII.302's set.

| class | n | old bytes | new bytes | changed tasks | note |
| --- | ---: | ---: | ---: | ---: | --- |
| `Empty` → reduced | 141 | 46,939,094 | 1,873,814 | 130 | 11 already reduced (see below) |
| `NonEmpty` → full bridge | 25 | 9,575,523 | 9,575,523 | 0 | byte-identical |
| SAT / `Refused` → full bridge | 44 | 15,903,959 | 15,903,959 | 0 | byte-identical |
| **all** | **210** | **72,418,576** | **27,353,296** | **130** | 210 rc=0 |

- The **130** changed tasks are all `Empty`: 59 ARM, 71 x86. Old→new saved
  **45,065,280 B** on those tasks; mean `new/old` = **0.0203**, min **0.00085**,
  max **0.1265**.
- The **11** `Empty` tasks already at the reduced bytes are the seven XCII.301
  defaults plus four ARM p25519-family tasks that were already on the algebraic
  solver-free close: `arm.bignum_add_p25519`, `arm.bignum_double_p25519`,
  `arm.bignum_neg_p25519`, `arm.bignum_sub_p25519`.
- Totals cross-check with XCII.302 §7: old 72,418,576 B is exactly the XCII.302
  `default_bytes` sum; new 27,353,296 B is exactly the XCII.303 all-emitted sum.

Per-arch class counts:

| arch | Empty | NonEmpty | SAT |
| --- | ---: | ---: | ---: |
| arm | 68 | 10 | 20 |
| x86 | 73 | 15 | 24 |

### 2.1 The seven XCII.301 tasks — required reduced hashes

All seven are `Empty`; their new flagless bytes equal the previously judged
reduced answer **and** the old flagless bytes (already default since XCII.301):

| # | task | bytes | sha256 |
| -: | --- | ---: | --- |
| 1 | `arm.bignum_add.BIGNUM_ADD_CORRECT` | 29,473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` |
| 2 | `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | 667 | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` |
| 3 | `arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT` | 7,752 | `749770f5ff4ca1bd399d3eb7080ca6329d1c1c25a1af0b4a64336c8a80743183` |
| 4 | `arm.bignum_eq.BIGNUM_EQ_CORRECT` | 9,207 | `5eac60361314f4be57c3e1c82e7279a6b74f9259a578dbc4d0d22ad1b36c2f94` |
| 5 | `x86.bignum_add.BIGNUM_ADD_CORRECT` | 25,663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` |
| 6 | `x86.bignum_ctz.BIGNUM_CTZ_CORRECT` | 5,715 | `7d419f7ecf36d7d16cb6ab92acb1eb9954649370535e5af60f1067794af404f3` |
| 7 | `arm.bignum_madd.BIGNUM_MADD_CORRECT` | 123,653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` |

### 2.2 NonEmpty and SAT — byte identity

- **25/25** `NonEmpty` emissions print
  `dependency-assembly-nonempty-fallback kept=39 total=346` (`half`) or
  `kept=47 total=346` (`triple`) and are **byte-identical** to the old flagless
  full-bridge default: **0 mismatches**. Example:
  `arm.bignum_half_p256` 404,895 B `de7ba1d1e51cabb180a114a97b86a60b06735b91acf7ad9a96f991cd9a768e52`.
- **44/44** SAT emissions print `dependency-assembly-fallback` and are
  **byte-identical** to the old flagless full-bridge default: **0 mismatches**.
  Example: `arm.bignum_add_p256` 379,757 B `c1f2a4bcf2aa…`.
- Every `Empty` new hash equals the XCII.302 `reduced_sha256`; every
  `NonEmpty`/SAT new hash equals the XCII.302 `default_sha256` (0 mismatches in
  both directions).

## 3. Test and source pins changed

Grepping the old default hashes across `tests/` and `src/` found two live pins of
a default whose task is `Empty`; both are object-driven paths that previously
escaped the allow-list because they carry no benchmark task id:

| file | what it pinned | change |
| --- | --- | --- |
| `tests/xcii272_object_driven.rs` | object-driven `arm.bignum_add` (no `--task`) as full bridge | 376,129 B / `fec6d538…` → **29,473 B / `8daa5155…`**; comment cites XCII.304 |
| `tests/xcii274_object_driven_x86.rs` | object-driven `x86.bignum_add` (no `--task`) as full bridge; and an `assert_ne!` between the `--task` reduced default and the object-driven full-bridge answer | 372,319 B / `04a6a56e…` → **25,663 B / `2b098f22…`**; `assert_ne!` → `assert_eq!` (both paths are now the same `Empty` reduction); comments cite XCII.304 |

Unchanged, and verified so:

- `tests/tools_emit.rs` (`x86_answers_are_byte_identical`,
  `arm_answers_are_byte_identical`) calls `emit::inlined_answer` — the
  **full-bridge helper**, not the default route. Its 27 tracked golden answers
  (`tests/fixtures/answers/`) are untouched; no cascade.
- `tests/xcii271_external_spec.rs` and `tests/xcii263_generic_strict.rs` also pin
  `emit::inlined_answer`; their tasks (`arm.bignum_add_p256`,
  `x86.bignum_add_p25519`, `arm.bignum_add`) are SAT/reduced-by-helper and
  unchanged. 9/9 and 2/2 green.
- `src/tools/emit.rs`'s
  `the_default_madd_answer_is_byte_identical_without_the_baseline_flag` already
  pinned the reduced `madd` bytes (XCII.301); no change.
- `tests/xcii245_zero_trip.rs` (`9b72b5a0…`) and `tests/xcii268_fences.rs`
  (`9b72b5a0…` comment) assert historical receipt text, not a live default; no
  change.
- Historical receipts that record `fec6d538…` / `04a6a56e…` were **not**
  rewritten.

## 4. Syntactic check — all 210 working-dir answers

Same recipe as XCII.303: every new flagless emission copied to
`<workdir>/<task>/answer.txt` and run through the combine script. Memory before
the run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          50           0          10          60
Swap:            125          60          65
```

```
$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- \
    python3 combine-answer-and-setup.py /tmp/depstruct/sweep210/judge 1)
Loaded per-problem timeouts for 2622 problems from timeout-map.json
… 210 × "syntactic check PASSED" …
eval-20261207_123822
cap.sh: group=3676752 rc=0 sampled_group_peak_rss_kb=467996 max_process_vmhwm_kb=261704
```

**210 PASSED, 0 FAILED, 0 refusals.** Every one of the 210 emissions returned
rc=0. The 130 newly reduced answers are among those 210 and parse.

## 5. Re-freeze

Appended in full to `research/receipts/xcii293-refreeze.md`. The XCII.303 pin
was preserved as `research/sealed/frozen-superseded-df8ddca.json`, then the
release binaries were frozen twice and compared:

```
$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.75s
cap.sh: group=3708815 rc=0 sampled_group_peak_rss_kb=2749620 max_process_vmhwm_kb=1916596
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/depstruct/frozen2.json
freeze_sealed_engine: wrote /tmp/depstruct/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/depstruct/frozen2.json && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.303) | new (XCII.304) |
|---|---|---|
| `emit` | `3a72abc2fbea…` | `0891f5139227…` |
| `emit_x86` | `5738b28a8be4…` | `951697bc726c…` |

Full new digests: `emit`
`0891f51392278f2fa819c9501b3721d03dcdd244ec33328750c7764873fb6215` (5,364,128 B),
`emit_x86`
`951697bc726cd8c5a97965e71580ec8b5b1484364072aeb6a75c3f60391981f1`
(5,216,792 B). `manifest_sha256` `4437f90f…` (unchanged); `egress: unverified`.
No sealed target ran. The freeze was taken from the final minimal-diff source tree;
a re-emission of all 210 tasks after the final build matched the earlier emissions
task-for-task (0 byte/sha differences).

## 6. Validation (actual)

Run on the final minimal-diff source tree (the earlier auto-formatted tree produced
identical emissions and the same results):

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.16s
cap.sh: group=3712346 rc=0 sampled_group_peak_rss_kb=1362096 max_process_vmhwm_kb=790360

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
rc=0
  183 `test result:` blocks; 1723 passed, 0 failed, 9 ignored
cap.sh: group=3714955 rc=0 sampled_group_peak_rss_kb=3040480 max_process_vmhwm_kb=1409352

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 12G -- \
    cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed
cap.sh: group=3712682 rc=0 sampled_group_peak_rss_kb=2342344 max_process_vmhwm_kb=1588012

$ tools/check_claims.sh tests/xcii228_sealed_freeze.rs 4
check_claims: OK tests/xcii228_sealed_freeze.rs: cited 4, actual 4
```

The baseline is **183** test-result blocks (XCII.303 was 183, 1723 passed / 0
failed / 9 ignored); this change adds no test block.

## 7. Scope — what this is and is not

- **The default is now structural.** The emitted answer depends on
  `dependency_selection(tactic, repo)` only: an empty kept set reduces. No task
  id and no environment variable can change that; `TEKMERION_DEPENDENCY_ASSEMBLY=1`
  is a compatibility no-op for assembly.
- **Judge attestation is partial.** XCII.302 judged **109** answers `OK` with
  **0** failures; that 109 is total, split **87 `Empty` + 22 `SAT` fallback**.
  Therefore **87 of the 141 `Empty` tasks are judge-attested**; the remaining
  **54 `Empty` tasks are syntactically valid but not judge-attested** (they were
  not reached before the XCII.302 wall timeout). See §7.1.

  > The brief's "**109 of the Empty set** / the other **32**" does not reproduce
  > from the XCII.302 artifacts (`research/axis-a/dependency-sweep.json` and
  > `research/receipts/xcii302-dependency-sweep.md`): 141 − 109 = 32 arithmetic
  > double-counts the 22 solver-assisted fallbacks that were judged `OK` but are
  > not `Empty`. The measured split is **87 OK / 54 unattested** among `Empty`.
  > This receipt records the measurement, not the brief's arithmetic.

- **32 vs 54.** To be explicit: no subset of 32 reproduces as the unattested
  `Empty` set. The 54 are listed in §7.1.
- **No coverage change.** Coverage remains **254/898**.
  `research/axis-a/coverage.csv`, `research/receipts/ix55-sealed-manifest.json`
  (its `manifest_sha256` is still `4437f90f…`), and historical receipts are
  untouched.
- **Syntactic check only for the default switch.** No new HOL judge run was
  performed for this receipt. The 54 unattested `Empty` answers parse and are
  produced by the same rule as the 87 that were judged `OK`; they are not
  claimed to pass the official evaluator.
- **Negative/unchanged results are stated as such:** 25 `NonEmpty` and 44 SAT
  tasks did not change, and the shared full-bridge goldens did not cascade.

### 7.1 The 54 `Empty` tasks without a judge attestation

XCII.302 verdict `missing` (not reached before the 45-minute wall timeout), all
`solver-free`, all now default to the reduced answer and all passed the XCII.304
syntactic check:

```
arm.bignum_cld.BIGNUM_CLD_CORRECT
arm.bignum_clz.BIGNUM_CLZ_CORRECT
arm.bignum_ctz.BIGNUM_CTZ_CORRECT
arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT
arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT
arm.bignum_eq.BIGNUM_EQ_CORRECT
arm.bignum_ge.BIGNUM_GE_CORRECT
arm.bignum_gt.BIGNUM_GT_CORRECT
arm.bignum_le.BIGNUM_LE_CORRECT
arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT
arm.bignum_mux.BIGNUM_MUX_CORRECT
arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT
arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT
arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT
arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT
arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT
arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT
arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT
arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT
arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT
arm.bignum_sub.BIGNUM_SUB_CORRECT
arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
arm.word_max.WORD_MAX_CORRECT
x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT
x86.bignum_clz.BIGNUM_CLZ_CORRECT
x86.bignum_copy.BIGNUM_COPY_CORRECT
x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT
x86.bignum_even.BIGNUM_EVEN_CORRECT
x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT
x86.bignum_ge.BIGNUM_GE_CORRECT
x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT
x86.bignum_gt.BIGNUM_GT_CORRECT
x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT
x86.bignum_iszero.BIGNUM_ISZERO_CORRECT
x86.bignum_le.BIGNUM_LE_CORRECT
x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT
x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT
x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT
x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT
x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT
x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT
x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT
x86.bignum_pow2.BIGNUM_POW2_CORRECT
x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT
x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT
x86.bignum_sub.BIGNUM_SUB_CORRECT
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT
x86.word_max.WORD_MAX_CORRECT
```

Note that `arm.bignum_eq` and the four ARM p25519 tasks in this list are
`Empty` but were already at the reduced bytes before XCII.304 (see §2), so they
are not among the 130 byte changes.

## 8. Reproduce

```
$ tools/cap.sh 12G -- cargo build --release --offline
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/t1.answer
$ sha256sum /tmp/t1.answer          # 8daa5155…
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/emit \
    --task arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT --mode answer --out /tmp/h.answer
#   → ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=39 total=346
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/release/emit \
    --task arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT --mode answer --out /tmp/h2.answer
$ cmp /tmp/h.answer /tmp/h2.answer && echo FLAG_IS_NOOP   # same structural rule
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
```

## 9. Artefacts

- `research/receipts/xcii304-structural-dependency-default.md` — this receipt.
- `research/receipts/xcii293-refreeze.md` — appended XCII.304 section.
- `research/sealed/frozen.json` — new freeze;
  `research/sealed/frozen-superseded-df8ddca.json` — the superseded XCII.303 pin.
- `/tmp/depstruct/{old,new,sweep210}/…`, `/tmp/depstruct/emit210.py`,
  `/tmp/depstruct/combine210.log`, `/tmp/depstruct/cargo-test.log` — scratch,
  not committed. `.bench/eval-20261207_123822/` is git-ignored, not committed.
