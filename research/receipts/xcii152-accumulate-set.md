# XCII.152 — the `madd` accumulate set is decoded, and the lever contract asserts it (T11.27.1)

**Status: the `madd` body's accumulate set is now the decoded set, not a
contiguous range.  The inner body is `[3;5;6;7]` (mul, adds, adcs, adc) where the
old body decomposition emitted `[1;2;3;4;5;6;7;8;9]`.  A lever contract refuses
any emission whose accumulate set differs from the decoded set; a negative
control proves the over-broad literal is rejected.  Six anchors are
byte-identical, `cargo test --offline` is green, clippy is clean, the ledger is
untouched at 253.**

---

## 1. Environment (`AGENTS.md` §7)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125         117           2           0           3           8
Swap:            125          42          82

$ free -g                     # before the final test/clippy/capture runs
               total        used        free      shared  buff/cache   available
Mem:             125          91          26           0           6          33
Swap:            125          76          48
```

Cap = `min(12G, available/3)`: **3G** for the first compile/test while 9G was
available, **7G** for the final test, clippy, anchor and capture runs when 21–33G
was available. Every command ran through `tools/cap.sh`; one proof/capture at a
time; no network; no HOL rebuild (`--skip-hol` not needed — the stamp3 kernel and
the approved genuine prelude were reused). `.bench/` is git-ignored.

---

## 2. The decoded set

`bignum_madd` decodes (1-based) to 37 steps. Decoded by `derive::derive_accumulate`
plus the plan's recovered carry window:

* `derive` yields the carried add/sub chain `[6, 7, 12, 14, 25, 26, 27, 28]`.
* The plan's carry registers are `{X6, X7, X8}` (principal carry `X7:adcs(["X6","X7"])`,
  nested inner carry `X8:adc`).
* The low-word `mul` (step 23) feeds the chain's `adds` and needs a relation; the
  loop counters' own `subs` (12, 14, 28) and the flag-only readers do not.

So the decoded set is

```
[6, 7, 23, 25, 26, 27]
```

and, per decoded body range,

| range | decoded set (relative) |
|---|---|
| prologue `5--20` | `[2;3]` |
| inner `21--28` | `[3;5;6;7]` |
| epilogue `30--34` | `[]` |

The inner body's `[3;5;6;7]` is `mul, adds, adcs, adc` — the set the human `madd`
treatment accumulates. It is derived from the instruction stream and the plan,
never listed as a literal (`src/tools/emit.rs::decoded_madd_accumulate`).

---

## 3. Before and after (verbatim emitter obligations)

The `madd` close is still partial (no answer is emitted), so the obligations are
read from the emitter's refusal text.

**Before (HEAD `8a89f99`):**

```
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;...;30] (1--16)      # prologue
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;...;30] (26--30)     # outer-body epilogue
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;...;30] (26--30)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5;6;7;8;9] (1--8)  # inner body
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;...;16] (1--16)        # prologue obligation
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [1;2;3;4;5] (1--6)          # epilogue obligation
```

**After (this cycle):**

```
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [2;3] (1--16)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (26--30)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (26--30)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [3;5;6;7] (1--8)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [2;3] (1--16)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (1--6)
```

Accumulated-step claims: **30 → 6** overall (inner **9 → 4**, prologue **16 → 2**,
epilogue **5 → 0**). The inner body's 9-entry list also named step 9, which is
outside the `1--8` span the simulation actually runs.

### 3.1 The sealed capture and its subgoal count

The sealed capture (stamp3 kernel + genuine prelude + the XCII.151 algebra
lemmas; the upstream proof file is not on the load path) was re-run on the
XCII.151 candidate:

```
$ .bench/xcii152-madd/capture152.sh .bench/xcii151/cand_reindex.txt after 7G
===RESIDUAL===
2 subgoals (2 total)
cap.sh: group=2873617 rc=0 sampled_group_peak_rss_kb=171176 max_process_vmhwm_kb=173416
```

**The subgoal count is unchanged at 2** (the XCII.151 baseline was also 2). This
is the honest result, and the reason is mechanical: the capture applies a fixed
candidate tactic and never calls the emitter, and `ARM_ACCSTEPS_TAC` runs
`ACCUMULATEX_ARITH_TAC` under `TRY`, so out-of-span and non-arithmetic entries in
the over-broad set were no-ops. The reduction this cycle delivers is in the
**emitted accumulate set** (30 → 6 step claims, inner 9 → 4), which is the drift
the review named; it does **not** show up as a kernel subgoal-count reduction in
this fixed candidate. The capture re-run is therefore a non-regression check, not
a measurement of the new set.

---

## 4. The lever contract and the negative control

`src/tools/emit.rs` now has one decoded source of truth and one checker:

* `decoded_accumulate_set(arch, steps)` — `derive` under the architecture's
  semantics (x86 drops the materialising `neg`).
* `decoded_madd_accumulate(...)` — the carried-chain set restricted to the
  accumulator registers plus the low-word `mul` steps.
* `check_accumulate_contract(label, emitted, decoded)` — sorts and dedups both
  and returns `Err("accumulate-set drift … emitted … != decoded …")` on a
  mismatch. Every call site propagates that error, so a drifting literal cannot
  be emitted.

Assertions are installed for:

| close | emitted set | decoded set |
|---|---|---|
| ARM carried add/sub (`build_arm`, generic) | `derive_accumulate` | `decoded_accumulate_set("arm", …)` |
| x86 carried add/sub and Windows (`build_x86`) | `accumulate_set` | `decoded_accumulate_set("x86", …)` |
| ARM/x86 variable-length add/sub (the six anchors) | no list (`*_STEPS_TAC`) | `[]` (lift-based close) |
| `madd` body | `decoded_madd_accumulate` | the same decode recomputed from the steps |

The tests:

```
$ cargo test --offline --test tools_derive accumulate
test a_deliberately_wrong_accumulate_literal_is_rejected ... ok
test the_emitted_accumulate_set_equals_the_decoded_set ... ok
```

`the_emitted_accumulate_set_equals_the_decoded_set` checks the fixed-width ARM
p256 and x86 p384 add/sub closes against their decoded sets, checks that the six
lift-based anchors emit no list, and checks the `madd` inner body is `[3;5;6;7]`
both through the helper and through the emitter's printed obligation.
`a_deliberately_wrong_accumulate_literal_is_rejected` fails closed on `[1..9]`,
on an extra step, and accepts the same set in a different order.

---

## 5. Six anchors byte-identical

Re-emitted from the final tree with `TEKMERION_XCII30_LIVE=1` and the audit
identity check (which asserts equality against
`research/receipts/xcii22-provenance-audit.json`):

```
$ sha256sum /tmp/anchors152/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt
```

All six match the published identities exactly.

---

## 6. Tests and clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 7G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored   (doc-tests)
cap.sh: group=2896935 rc=0 sampled_group_peak_rss_kb=2339620 max_process_vmhwm_kb=1189324

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 7G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.94s
cap.sh: group=2906897 rc=0 sampled_group_peak_rss_kb=1875616 max_process_vmhwm_kb=617632
```

`cargo test --offline` ran 104 test binaries/suites with no failure. The ledger
test `tests/axis_a_ledger.rs` is green (`accepted_count_matches_the_verdict_csvs`,
`ledger_has_all_898_functional_correctness_tasks`), so the ledger is untouched at
**253**.

Final diff:

```
$ git --no-pager diff --stat
 src/tools/arith_derive/positional.rs |  34 ++++++----
 src/tools/emit.rs                    | 186 ++++++++++++++++++++++++++++++++++++++++++++++++++++---
 tests/tools_derive.rs                | 134 +++++++++++++++++++++++++++++++++++++++
 3 files changed, 332 insertions(+), 22 deletions(-)
```

---

## 7. What this does **not** prove

- **The `madd` close is still partial.** `emit --mode answer` still refuses; no
  `answer.txt`, no evaluator run, no judge `OK`. Both `madd` rows stay
  `superseded`; the ledger is untouched at 253.
- **The sealed capture's subgoal count did not drop (2 → 2).** The fixed
  candidate does not consume the emitted list and `ACCUMULATEX_ARITH_TAC` is
  `TRY`-wrapped, so the over-broad entries were no-ops. The reduction is in the
  emitted set (30 → 6 step claims; inner 9 → 4), not in this capture's residual.
- **The remaining kernel steps are unchanged.** The inner accumulator recursion
  and the terminal `nsum`/`lowdigits` bridge are still the open obligations
  (T11.27.3–T11.27.6).
- **Scope.** The decoded set is ARM `madd`. The x86 `madd` transfer (T11.26.2)
  still needs the decode-mismatch fix; the two whole-span `(1..=last)`
  accumulations (ARM `mod_condsub`, x86 `mulx`) are deliberate, documented
  whole-span sims, not literals in this drift class, and were left unchanged.

---

## 8. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii152-madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode partial --out /tmp/madd_after.txt          # rc=1; obligations printed
$ .bench/xcii152-madd/capture152.sh .bench/xcii151/cand_reindex.txt after 7G
    # ===RESIDUAL=== 2 subgoals
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 7G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 7G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
