# XCII.251 (T11.46.5.3) — receipt for the madd-template audit

**This is a pre-freeze audit. No emitted tactic changed.** No `src/`, sealed
artifact, HOL source or prelude file was modified. The only new files are this
receipt, the audit `research/audits/xcii251-madd-template-audit.md`, and the
guard `tests/xcii251_madd_fence.rs`.

Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `77e98a4`.
Memory before the runs: `free -g` reported 51 GB free / 78 GB available; the
per-process cap was `12G`, so the "available ≥ 3× cap" rule was satisfied.
Disk: 144 GB free on `/mnt/1tb_kingston`.

## 1. Audit method

1. Read `src/tools/emit.rs` helper blocks and close functions:
   `MADD_PROLOGUE_BRANCH_HELPERS` (12340), `MADD_ACC_CLOSE_HELPERS` (12374),
   `MADD_ZERO_TRIP_HELPERS` (12416),
   `MADD_ZERO_TRIP_CLOSE_TEMPLATE` (12474), `zero_trip_conservation_close`
   (12528), `prologue_branch_decision` (12583), `prologue_accumulator_close`
   (12642), `prologue_pointer_close` (12793), `inner_padown_close_checked`
   (12944).
2. Read the two gates: `13370`
   (`if prologue_accumulated == vec![2, 3] && prologue_len >= 4 {`) and `14192`
   (`let zero_close_available = prologue_accumulated == vec![2, 3] && prologue_len >= 4;`),
   plus the split conditions `13338` (`if pre == 0 || pre >= prologue_len { return None; }`)
   and `14148` (`if target < branch || test < target || start > branch { return None; }`).
3. Read `tests/xcii245_zero_trip.rs` (scaffolding),
   `tests/xcii175_remainder.rs` and `tests/xcii205_pointwise_run.rs` (different
   `accumulate` sets).
4. Read `research/experiments/ablation-aligned.md` §4a (claim wording).
5. Read `research/sealed/frozen.json` and `tools/freeze_sealed_engine.py`
   (what a re-freeze hashes).
6. Classified every construct as **general**, **derivable**, or **madd-only**;
   the full table is in the audit §3. Added the D2 guard without touching
   emission.

## 2. Classification summary

Full detail (symbol, line, emitter, quoted gate, action) is in
`research/audits/xcii251-madd-template-audit.md` §3. Summary:

| class | constructs |
|---|---|
| **general** (keep) | `MADD_VAL_CSEL_MIN` (12340), `MADD_VAL_CSEL_SUB` (12350), `MADD_LS_PURE` (12358), `MADD_ADC_CARRY` (12374), `MADD_ACC_FOLD` (12381/12416), `ZT_FOLD` (12440), `NSUM_APPEND_I` (12459); `is_control_branch` (8121), `branch_target_index` (8172) |
| **derivable** (from the decoded plan) | `@…@` substitution (12546–12560) from `KernelPlan`/`ArrayRole`/`RegisterRole`/states/`RemainderGhost`; `keep_range`/`prologue_keep` (13097/13114) from `BodyDecomposition`+decoded `steps`+`word_writes`; computed step ranges (12971–12974, 13428–13737); decoded states `s11`/`s15` (14168–14169); `Rghost` via `RemainderGhost` (remainder.rs:1047–1122, emit 13694–13712 / 14200–14216) |
| **madd-only** (fence) | csel min/sub idiom (12583–12630, 12793–12902); `b.ls` split (13318–13342, 14129–14272); literal step-shape gate `vec![2,3] && len>=4` (13370, 14192); `X6`/`X7`/`X8` fallbacks (13062–13073); structural form of `MADD_ZERO_TRIP_CLOSE_TEMPLATE` (12474) |

The close **uses** but does not construct `CONSERV_ZERO` (12513, 14106, 14116),
`BIGNUM_FROM_MEMORY_POINTWISE_FRAME` (12491, 14054), `MOD_UNIQ` (12504/12505,
12676, 12683), `VAL_WORD_BITVAL` (12499, 12686, 12689) and `GSYM EXP_MULT`
(12511/12512/12514, 13946); these are general.

## 3. Fence answer

- **Can the closes fire on a non-madd target?** Not in production:
  `inner_padown_close_checked` is reached only through `assemble_madd_candidate`
  (`emit.rs:14506`, call at `17928`, route `reason=madd-answer` at `17944`).
  Through the public renderer, the closes require
  `prologue_accumulated == vec![2, 3] && prologue_len >= 4` (`13370`, `14192`).
  The `xcii205` fixture uses `accumulate = vec![20, 22, 23, 24]`
  (`tests/xcii205_pointwise_run.rs:121`) and does not get the close.
- **Safe-but-unfenced:** the csel/`b.ls` branch-decision text can fire on any
  plan with a decoded control branch before the inner head; it is safe because
  it is `TRY`-guarded, but the restriction is only `is_control_branch`, not the
  `csel`/`subs`/`b.ls` shape.
- **Required before "the general one" (recorded, not applied):** fence the
  csel/`b.ls` idiom; replace the literal `[2,3]`/`>=4` gate with a decoded
  consecutive-`adds`/`adcs` predicate; refuse rather than default to
  `X6`/`X7`/`X8`; move the zero-trip template to a decoded-write-footprint
  constructor (T11.46.3.1). See the audit §5.2.
- **Already general/derived:** the seven arithmetic/append lemmas and the
  generic facts (§2, general); the `@…@` substitution, `keep_range`, computed
  ranges, decoded states and `Rghost` (§2, derivable).

## 4. D2 guard — `tests/xcii251_madd_fence.rs`

The test renders the real ARM `bignum_madd` plan (same scaffolding as
`tests/xcii245_zero_trip.rs`) and two near-miss plans through the public
`inner_padown_close_checked`, and asserts:

- the real plan (`accumulate=[6,7,8,22,23,24]`, `prologue_len=16`) contains the
  close-only text (`(* zero-trip: define the complement ghost … *)`,
  `(* XCII.239 prologue accumulator … *)`, `ZT_FOLD) THEN ASM_REWRITE_TAC[VAL_BOUND_64]`,
  `MATCH_MP_TAC MOD_UNIQ THEN`);
- a non-pair plan (`accumulate=[8,22,23,24]`, `prologue_len=16`) does not;
- a short-prologue plan (`accumulate=[19,20,22,23,24]`, `prologue_len=3`) does
  not;
- the near-miss plan still contains the gate-independent helper definitions
  (`let MADD_VAL_CSEL_MIN = prove`, `let ZT_FOLD = prove`) and the exit-sim
  `ABBREV_TAC \`Rghost =`, documenting why the brief's named substrings are not
  used as the close marker.

If either conjunct of `13370`/`14192` is deleted, the corresponding near-miss
plan emits the close and the test fails. Emission is unchanged.

### Test tail (verbatim)

```
running 3 tests
test a_non_pair_prologue_does_not_get_the_close ... ok
test a_short_prologue_does_not_get_the_close ... ok
test the_real_madd_plan_gets_the_decoded_closes ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1373638 rc=0 sampled_group_peak_rss_kb=26976 max_process_vmhwm_kb=117972
```

## 5. Acceptance commands and actual results

All runs were sequential, one process at a time, through `tools/cap.sh 12G`.

### 5.1 Fence test

```
tools/cap.sh 12G -- cargo test --offline --test xcii251_madd_fence
```

Result: **3 passed; 0 failed** (tail in §4).

### 5.2 Regression trio

```
tools/cap.sh 12G -- cargo test --offline --test xcii245_zero_trip --test xcii175_remainder --test xcii205_pointwise_run
```

Result (verbatim tails):

```
tests/xcii175_remainder.rs: 3 passed; 0 failed
tests/xcii205_pointwise_run.rs: 5 passed; 0 failed
tests/xcii245_zero_trip.rs: 5 passed; 0 failed
cap.sh: group=1373738 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Total **13 passed; 0 failed**.

### 5.3 Full suite

```
tools/cap.sh 12G -- cargo test --offline
```

Result: `rc=0`, **0 FAILED**. Representative tail:

```
tests/xcii251_madd_fence.rs
running 3 tests
test a_short_prologue_does_not_get_the_close ... ok
test a_non_pair_prologue_does_not_get_the_close ... ok
test the_real_madd_plan_gets_the_decoded_closes ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests tekmerion
running 9 tests
...
test result: ok. 8 passed; 0 failed; 0 ignored; 1 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1373788 rc=0 sampled_group_peak_rss_kb=541564 max_process_vmhwm_kb=520612
```

`cargo test` returns non-zero if any test binary fails, so `rc=0` is the
"0 FAILED" evidence.

### 5.4 Clippy

```
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
```

Result (verbatim):

```
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
cap.sh: group=1377780 rc=0 sampled_group_peak_rss_kb=48800 max_process_vmhwm_kb=27740
```

### 5.5 Git state

```
git --no-optional-locks status --short
git --no-pager diff --stat
```

(Output appended below after the files were written; this audit is not
committed or pushed.)

```
$ git --no-optional-locks status --short
?? research/audits/
?? research/receipts/xcii251-madd-audit.md
?? tests/xcii251_madd_fence.rs

$ git --no-pager diff --stat
(empty: the audit adds only untracked files; nothing tracked was modified)
```

New-file sizes: `research/audits/xcii251-madd-template-audit.md` 265 lines,
`research/receipts/xcii251-madd-audit.md` 197 lines, `tests/xcii251_madd_fence.rs`
319 lines. No commit and no push were made.

## 6. Re-freeze note

`tools/freeze_sealed_engine.py` hashes the engine binaries
(`target/release/emit`, `target/release/emit_x86`), `Cargo.lock`, the dependency
closure, the three kernel scripts, the HOL entry/library/prelude objects and the
toolchain versions — not `src/tools/emit.rs` directly. Any fence in audit §5.2
would require a rebuild and a re-freeze (T11.46.5.4) with the superseded
`frozen.json` digest recorded. `research/sealed/frozen.json` was not modified.
