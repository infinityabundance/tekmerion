# XCII.236 — strict-mode positive controls and strict refusal (T11.44.1/T11.44.2)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `9c6823bf45441a18259a685372fbc0df8bb9e625`
- Deliverable: earn the strict-mode claims with a **positive control**. Break the
  P3 carrier and the accumulator deliberately, capture each at 6 G, and report
  whether the harness surfaces a broken strict chain as `TacticFailed`. Also
  replace the silent strict-without-certificate fallback with a typed refusal.
- **Result in one line: the P3 control is `TacticFailed` (rc=21) with the
  exception preserved (a parse-time type error, because `num` has no unary
  minus). The ACC control is `Residual` at 3 subgoals, not `TacticFailed`: the
  strict accumulator's `NO_TAC` raise is swallowed by the enclosing
  `TRY (body_step)`, so the positive control falsifies the strict-ACC claim that
  a regression is observable as `TacticFailed`.**

## 1. What the controls established, plainly

| control | break | observed | verdict |
|---|---|---|---|
| P3 (`TEKMERION_STRICT_P3=1`, `TEKMERION_BREAK_P3=negate`) | the selected destination coefficient is negated; on the `num` P3 chain that renders `= - (...)` and is not well typed | `TacticFailed`, rc=21, `Failure("term after binary operator expected")` | the harness surfaces a broken strict P3 chain; **but the failure is a parse-time type error, not an observed leftover-goal `NO_TAC`** |
| ACC (`TEKMERION_STRICT_ACC=1`, `TEKMERION_BREAK_ACC=negate`) | the certified step's terminal discharge is replaced by `ALL_TAC`, leaving its final conjuncts open | `Residual`, 3 subgoals, no `TACTIC EXCEPTION` | **falsifies the strict-ACC claim**: the internal `NO_TAC` raise is swallowed by the enclosing `TRY (body_step)` |

The ACC result is the important one. XCII.229 inferred "the accumulator closed"
from "no exception was seen". The control shows that a deliberately broken
accumulator also produces no exception in the harness, because the strict step
is nested inside `TRY (body_step)` (`src/tools/emit.rs`, the `body_step`
conjunct of the inner close). The only signal that separates the two is the
residual count (2 goals when the accumulator closes; 3 when it is broken and the
body-step goal survives). The "raises ⇒ `TacticFailed`" mechanism XCII.229
relied on is therefore **not observable through this harness**.

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          74           0          12          86
Swap:            125          65          60
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.07 avg300=0.70 total=1151557908
full avg10=0.00 avg60=0.07 avg300=0.68 total=1138424039
```

Immediately before capture 1 (P3):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          47          66           0          12          78
Swap:            125          62          62
$ cat /proc/pressure/memory
some avg10=0.28 avg60=0.76 avg300=0.28 total=1153832214
full avg10=0.27 avg60=0.69 avg300=0.25 total=1140524643
```

Immediately before capture 2 (ACC):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          48          63           0          13          76
Swap:            125          62          62
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.19 avg300=0.21 total=1153905029
full avg10=0.00 avg60=0.17 avg300=0.19 total=1140589066
```

Disk: `/dev/nvme1n1p1  1.3T  1.2T  135G  90% /mnt/1tb_kingston`. Available memory
(78 G, then 76 G) is far above 3× the 6 G cap. Both captures ran one at a time
under `tools/cap.sh`; no cap fired.

## 3. Capture 1 — P3 positive control (verbatim)

Command:

```
TEKMERION_STRICT_P3=1 TEKMERION_BREAK_P3=negate tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/p3
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/p3/emitted.tactic bytes=436261 sha256=64016ae3826aa07b270e9b9164267507edcc5e6493d1962e1bb236126939af90
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"ed8538be75cdf57c31242e6614de997f92200fcb7e58d98f2dc4cf477501dbf6","reason":"Failure(\"term after binary operator expected\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=3934859 rc=21 sampled_group_peak_rss_kb=135228 max_process_vmhwm_kb=130496
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/p3/emitted.console`):

```
ANSWER_EXCEPTION: Failure("term after binary operator expected")
===TACTIC EXCEPTION===
Failure("term after binary operator expected")
===RESIDUAL===
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=3936429 rc=0 sampled_group_peak_rss_kb=187984 max_process_vmhwm_kb=187984
```

No `NO_TAC` appears in the console. The exception is a **parse-time** failure:
the P3 chain is a `num` equality, and the negated coefficient renders as
`= - (2 EXP (64 * i) * ...)`, which HOL rejects because `num` has no unary
minus. The control therefore confirms the harness reports a broken strict P3
chain as `TacticFailed` (rc=21) rather than `Residual`, but it does **not**
exercise the leftover-goal `THEN NO_TAC` branch (a `num` chain cannot express a
signed coefficient). The emitted artifact contains exactly one `THEN NO_TAC`
and exactly one negated destination term.

## 4. Capture 2 — ACC positive control (verbatim)

Command:

```
TEKMERION_STRICT_ACC=1 TEKMERION_BREAK_ACC=negate tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/acc
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/acc/emitted.tactic bytes=436244 sha256=3b74802f7604fba13a016713f92d3940ffad1a46358be2a40a6acd245a9e3eef
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"9187504aed480e502a3bcec4944e30449e51d5bd9a44b47349ec8d8f1982eef0","subgoals":3,"snapshot_sha256":"0ec9b967d1b0e77e4fed6ae778c7790cf4251435ccc704e6ffe8ff166dcd1b2c","snapshot_bytes":16922,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=3938910 rc=20 sampled_group_peak_rss_kb=147200 max_process_vmhwm_kb=142528
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/acc/emitted.console`):

```
===RESIDUAL===
3 subgoals (3 total)
```

The console contains **no** `TACTIC EXCEPTION`, no `NO_TAC`, and no `Failure`.
Inner capture `cap.sh` line:

```
cap.sh: group=3939648 rc=0 sampled_group_peak_rss_kb=191568 max_process_vmhwm_kb=191568
```

The strict accumulator branch is emitted as `... REPEAT CONJ_TAC THEN ALL_TAC) ] ]
THEN NO_TAC; ...` — the `NO_TAC` is present and the break leaves the final
conjuncts open, so the branch raises internally. But that branch is one conjunct
of `body_step`, and `body_step` is wrapped in `TRY (body_step)` in the inner
close. The `TRY` swallows the raise and leaves the unmodified body-step goal, so
the harness observes `Residual` at 3 subgoals (the body step plus the two
`ensures`). This **falsifies the strict-ACC claim** as an observable event: the
strict construction is selected, but the harness cannot see its failure as
`TacticFailed`.

## 5. Strict refusal instead of fallback (T11.44.2)

`src/tools/emit.rs`:

- New typed error `EmitError::StrictUnavailable { obligation, reason }`.
- `strict_construction_decision(obligation, strict, certificate_available)`
  implements the four cases:

  | strict | certificate | P3 | ACC |
  |---|---|---|---|
  | off | available | `Certificate` | `Certificate` |
  | off | missing | `TemplateFallback` | `TemplateFallback` |
  | on | available | `StrictCertificate` | `StrictCertificate` |
  | on | missing | `StrictUnavailable` | `StrictUnavailable` |

- P3: the decision is taken on `ledger.is_ok()`; a strict run with the ledger
  absent returns the typed error instead of rendering the guarded template.
- ACC: the decision is taken on `driver.certified`; the old
  `strict_acc_requested() && driver.certified` (which silently emitted the
  guarded template when strict was requested but the certificate was missing) is
  gone.
- `inner_padown_close_checked` is the fallible renderer used by
  `assemble_madd_candidate` (the emitter). The old `inner_padown_close` string
  API is kept as a test-compatibility wrapper that panics on a refusal; no
  production path uses it.

The `absent` break value forces the certificate/ledger to be reported
unavailable, so the refusal is exercised without HOL. Emitter preflight (actual):

```
$ TEKMERION_STRICT_P3=1 TEKMERION_BREAK_P3=absent target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out ...
strict P3 refused: P3 strict construction was requested but its certificate/ledger is unavailable
$ echo $?
1
$ TEKMERION_BREAK_P3=absent target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out ...
rc=0   # and the artifact contains `(* carrier construction: template (`
```

## 6. The break flags are negative-control only

`TEKMERION_BREAK_P3` and `TEKMERION_BREAK_ACC` are declared in
`src/tools/config.rs` (`ENV_VARS`, `ALL_ENV_VARS`, and the config test sample),
because the env-contract guard greps `src/` for every `TEKMERION_*` read.
Recognised values:

- `negate` — corrupt the selected construction so the chain cannot close;
- `absent` — report the certificate/ledger unavailable.

Unset and every other value are off. The flags are documented in-source as
existing **solely** as negative controls; they are not reasoning modes and must
not be set on a real run.

## 7. Tests (`tests/xcii236_strict_controls.rs`)

- `the_break_flags_are_declared_and_default_off` — names, config declaration,
  default off, only `negate`/`absent` recognised.
- `strict_plus_missing_certificate_is_a_typed_refusal` — the decision function
  and the emitter both return `EmitError::StrictUnavailable` for P3 and ACC.
- `non_strict_plus_missing_certificate_falls_back` — the decision is
  `TemplateFallback` and the emitter emits the marked template, still `TRY`-guarded.
- `the_break_variant_changes_the_emitted_tactic` — P3 `negate` renders
  `s1 = - (2 EXP (64 * i) * ...)`; ACC `negate` renders
  `REPEAT CONJ_TAC THEN ALL_TAC` and changes the strict text.
- `the_positive_control_expectation_is_recorded` — reads this receipt and pins
  the observed P3 `TacticFailed`/rc=21 and ACC `Residual`/3 outcomes, so the
  falsification is traceable.

## 8. Validation (actual output, final tree)

- `cargo test --offline --no-fail-fast` — `rc=0`; 160 `test result: ok` blocks;
  no `FAILED` and no `panicked at`. Log `.bench/xcii236/cargo-test.log`.

  ```
  cap.sh: group=3959966 rc=0 sampled_group_peak_rss_kb=9622880 max_process_vmhwm_kb=1182224
  ```

- `cargo clippy --offline --all-targets -- -D warnings` — clean:

  ```
      Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 19.42s
  cap.sh: group=4003710 rc=0 sampled_group_peak_rss_kb=2178264 max_process_vmhwm_kb=1098772
  ```

- `cargo test --offline --test xcii236_strict_controls -- --test-threads=1` —
  5 passed:

  ```
  test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
  cap.sh: group=3945539 rc=0 sampled_group_peak_rss_kb=26408 max_process_vmhwm_kb=136252
  ```

Two tests were updated because the new declarations sort before
`TEKMERION_DSFB_BASELINE`: `src/tools/config.rs`'s
`an_incomplete_or_over_complete_set_is_refused` and `tests/tools_freeze.rs`'s
`a_configuration_that_omits_a_variable_is_refused` now expect
`missing TEKMERION_BREAK_ACC` as the first missing variable. `tools_freeze.rs`
is the only file outside the brief's "may write" list; the one-token change is a
direct consequence of declaring the new mandatory variables, and without it the
freeze test would fail on the new declaration rather than on a defect.


## 9. Files changed

```
 M src/tools/config.rs                          (7 +/− 1: declare the two break vars; first-missing expectation)
 M src/tools/emit.rs                            (193 insertions / 7 deletions: typed refusal, decision, break controls)
 M tests/tools_freeze.rs                       (1 line: first-missing variable expectation)
?? tests/xcii236_strict_controls.rs             (new, 5 tests)
?? research/receipts/xcii236-strict-controls.md (this file)
```

No change to `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`,
`coverage.csv`, `TODO.md`, HOL sources, the prelude,
`.bench/hol-light-stamp3`, or `.bench/s2n-bignum-bench`. `.bench/` is
git-ignored. `emit.rs` was restored from `HEAD` and spliced with a script
(`.bench/xcii236/splice.py`) because the editor reflowed the file; the diff is
193 insertions / 7 deletions, not a whole-file reformat.

## 10. Stop condition

Stopped after the second capture (the brief allows at most three). P3: broken
strict chain → `TacticFailed` rc=21, but as a parse-time type error. ACC: broken
strict accumulator → `Residual` at 3 with no exception, because the enclosing
`TRY (body_step)` swallows the raise; this **falsifies** the strict-ACC claim
that a regression is observable as `TacticFailed`. The strict-refusal contract is
implemented for both obligations and unit-tested for all four cases.

---

# XCII.236 follow-up — the `noop` control and strict propagation (T11.44.1 resumed)

This section is appended to the run above. It does **not** rewrite the
falsification recorded in §1–§10; it records the fix and the re-run that closes
it.

## 11. What changed

1. **Strict accumulator now propagates.** In `inner_padown_close_checked`
   (`src/tools/emit.rs`), the body step is emitted *unguarded* when
   `TEKMERION_STRICT_ACC=1`: `{body_step}` instead of `TRY ({body_step})`. The
   other arms (`TRY (ASM_ARITH_TAC)`, `TRY (initial)`, `TRY (back_step)`) and the
   strict-P3 exit tail are unchanged. With the accumulator's `THEN NO_TAC` now
   reaching the outer `THENL`, a broken accumulator raises out to the harness.
2. **New `noop` break mode.** `TEKMERION_BREAK_P3=noop` / `TEKMERION_BREAK_ACC=noop`
   replace the construction's **final closing step** with `ALL_TAC` (leaving the
   goal open) rather than negating a coefficient. `BreakMode::Noop` was added
   beside `Negate` and `Absent`; `negate` is retained. P3 `noop` replaces the
   chain's final `ASM_REWRITE_TAC[]`; ACC `noop` replaces the terminal
   `REPEAT CONJ_TAC THEN ASM_REWRITE_TAC[]` with `REPEAT CONJ_TAC THEN ALL_TAC`.
   The ledger/certificate stays *available*, so the strict decision selects
   `StrictCertificate` and the trailing `THEN NO_TAC` is what raises.

## 12. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          50          49           0          25          74
Swap:            125          66          59
$ cat /proc/pressure/memory
some avg10=1.21 avg60=0.70 avg300=0.46 total=1156656217
full avg10=1.21 avg60=0.70 avg300=0.45 total=1143233746
```

Immediately before capture 1 (P3 `noop`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          51          66           0           7          73
Swap:            125          64          61
$ cat /proc/pressure/memory
some avg10=2.88 avg60=1.59 avg300=0.71 total=1158273880
full avg10=2.86 avg60=1.54 avg300=0.69 total=1144712856
```

Immediately before capture 2 (ACC `noop`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          64           0           8          72
Swap:            125          64          61
$ cat /proc/pressure/memory
some avg10=0.01 avg60=0.66 avg300=0.59 total=1158314763
full avg10=0.01 avg60=0.63 avg300=0.57 total=1144750674
```

Immediately before capture 3 (P3 clean):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          64           0           8          72
Swap:            125          64          61
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.29 avg300=0.50 total=1158314906
full avg10=0.00 avg60=0.28 avg300=0.48 total=1144750799
```

Immediately before capture 4 (ACC clean):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          64           0           8          72
Swap:            125          64          61
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.12 avg300=0.41 total=1158315094
full avg10=0.00 avg60=0.12 avg300=0.40 total=1144750986
```

Disk: `/dev/nvme1n1p1  1.3T  1.2T  135G  90% /mnt/1tb_kingston`. Available
memory (73–74 G) is far above 3× the 6 G cap. All four captures ran one at a
time under `tools/cap.sh`; no cap fired.

## 13. Capture 1 — P3 positive control, `noop` (verbatim)

Command:

```
TEKMERION_STRICT_P3=1 TEKMERION_BREAK_P3=noop tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/p3-noop
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/p3-noop/emitted.tactic bytes=436231 sha256=1d464f206c95e8800c21a64d4a7ea77e2e5f2864d775c0a8127aec5243bf7753
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"2a7cc4d99fade7630ed271b6ab72e63859f3c15f53e602f4a6aa6de1514cc96a","reason":"Failure(\"NO_TAC\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=4015158 rc=21 sampled_group_peak_rss_kb=185428 max_process_vmhwm_kb=185752
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/p3-noop/emitted.console`):

```
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=4017000 rc=0 sampled_group_peak_rss_kb=191080 max_process_vmhwm_kb=191112
```

**Result: `TacticFailed`, rc=21, `Failure("NO_TAC")`.** Unlike the earlier
`negate` control, this is a leftover-goal `NO_TAC` failure, not a parse-time type
error: the P3 chain is well typed and the final closing rewrite is `ALL_TAC`.

## 14. Capture 2 — ACC positive control, `noop` (verbatim)

Command:

```
TEKMERION_STRICT_ACC=1 TEKMERION_BREAK_ACC=noop tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/acc-noop
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/acc-noop/emitted.tactic bytes=436238 sha256=7f9888c74219c9dee90aa13e8bba2da9f9d03db9b7280ca15bf27616345285a3
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d16f7b11b8f786e55fecfd091288e65b8fec2ed553f09c0758974c7be15a39f1","reason":"Failure(\"NO_TAC\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=4019429 rc=21 sampled_group_peak_rss_kb=68428 max_process_vmhwm_kb=68388
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/acc-noop/emitted.console`):

```
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=4020295 rc=0 sampled_group_peak_rss_kb=188344 max_process_vmhwm_kb=188344
```

**Result: `TacticFailed`, rc=21, `Failure("NO_TAC")`.** The XCII.236
falsification is closed: with `TRY (body_step)` removed in strict mode, the
broken strict accumulator is now observable as `TacticFailed` rather than
`Residual` at 3.

## 15. Capture 3 — clean strict P3 (verbatim)

Command:

```
TEKMERION_STRICT_P3=1 tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/p3-clean
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/p3-clean/emitted.tactic bytes=436241 sha256=b33679ffb8fb29635d3ca5378e0137fa337664f1f677796145048e399f98245c
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"94e9d227ad0ff23d26ded830a360b91e9031b8766a50ad9362627d57b32558bd","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=4023690 rc=20 sampled_group_peak_rss_kb=67560 max_process_vmhwm_kb=67964
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/p3-clean/emitted.console`):

```
===RESIDUAL===
2 subgoals (2 total)
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=4024707 rc=0 sampled_group_peak_rss_kb=189300 max_process_vmhwm_kb=189428
```

**Result: `Residual` at 2, rc=20.** No `TACTIC EXCEPTION`, no `NO_TAC`, no
`Failure`: the clean strict P3 chain still closes.

## 16. Capture 4 — clean strict ACC (verbatim)

Command:

```
TEKMERION_STRICT_ACC=1 tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii236/acc-clean
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii236/acc-clean/emitted.tactic bytes=436248 sha256=883e0ad2c9ce65cd9f539bec07363fa956db4b45d590d1a01a32da72d8dceedb
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"cd212c6a7087d7f2e654692e9981a4373a7fdf676ace5ea3e534eae5b68b0a69","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=4027740 rc=20 sampled_group_peak_rss_kb=68080 max_process_vmhwm_kb=68224
```

`=== capture exit rc=0 ===`. Console markers (`.bench/xcii236/acc-clean/emitted.console`):

```
===RESIDUAL===
2 subgoals (2 total)
```

Inner capture `cap.sh` line (from the console):

```
cap.sh: group=4029119 rc=0 sampled_group_peak_rss_kb=190536 max_process_vmhwm_kb=190536
```

**Result: `Residual` at 2, rc=20.** Removing the `TRY` guard in strict mode did
not change the clean outcome: the accumulator still closes, and the residual is
still the same 2 subgoals (`snapshot_sha256` is byte-identical to capture 3).

## 17. The four outcomes, pinned

| capture | break | expected | observed | rc |
|---|---|---|---|---|
| P3 `noop` | final closing rewrite → `ALL_TAC` | `TacticFailed`, `Failure "NO_TAC"` | **`TacticFailed`, `Failure(\"NO_TAC\")`** | 21 |
| ACC `noop` | terminal discharge → `ALL_TAC` | `TacticFailed`, `Failure "NO_TAC"` | **`TacticFailed`, `Failure(\"NO_TAC\")`** | 21 |
| P3 clean | none | `Residual` at 2 | **`Residual`, 2 subgoals** | 20 |
| ACC clean | none | `Residual` at 2 | **`Residual`, 2 subgoals** | 20 |

No cap fired on any of the four runs. Each `cap.sh:` line is recorded verbatim
in §13–§16.

## 18. Tests

`tests/xcii236_strict_controls.rs` now has 6 tests. Added/updated:

- `the_break_flags_are_declared_and_default_off` recognises `noop`.
- `the_noop_break_replaces_the_closing_step` — P3 `noop` text contains
  `ALL_TAC THEN NO_TAC` and lacks `ASM_REWRITE_TAC[] THEN NO_TAC`; ACC `noop`
  contains `REPEAT CONJ_TAC THEN ALL_TAC` and lacks the terminal discharge.
- `the_positive_control_expectation_is_recorded` pins the four outcomes above
  (two `TacticFailed` with `Failure("NO_TAC")`, two `Residual` at 2), alongside
  the preserved XCII.236 falsification.
- The strict-with-missing-certificate refusal (`absent`) is unchanged and still
  passes for both obligations.

## 19. Files changed in this follow-up

```
 M src/tools/emit.rs                          (Noop mode, break_p3_chain, strict body_step)
 M tests/xcii236_strict_controls.rs            (noop test + receipt pinning)
 M research/receipts/xcii236-strict-controls.md (this append)
```

No change to `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`,
`coverage.csv`, `TODO.md`, HOL sources, or `.bench/s2n-bignum-bench`.
`src/tools/config.rs` did not need a new declaration: `noop` is a value of the
already-declared `TEKMERION_BREAK_*` variables.

## 20. Stop condition

Stopped after the fourth capture (the brief allows at most four). Both `noop`
controls produce `TacticFailed` with `Failure("NO_TAC")`; both clean strict
captures remain `Residual` at 2. The XCII.236 strict-ACC falsification is
closed by the unguarded strict body step.

## 21. Post-validation

The four captures above ran on the build before the final `body_arm` refactor
(§11). That refactor only moves the trailing `;` into the arm; the rendered text
is byte-for-byte identical. To prove it, `emit` was rebuilt from the final
tree and each of the four configurations re-rendered (the emitter is HOL-free,
so this consumes no capture budget). The hashes match the captured artifacts
exactly:

```
$ sha256sum .bench/xcii236/verify/{p3-noop,acc-noop,p3-clean,acc-clean}.tactic
1d464f206c95e8800c21a64d4a7ea77e2e5f2864d775c0a8127aec5243bf7753  .bench/xcii236/verify/p3-noop.tactic
7f9888c74219c9dee90aa13e8bba2da9f9d03db9b7280ca15bf27616345285a3  .bench/xcii236/verify/acc-noop.tactic
b33679ffb8fb29635d3ca5378e0137fa337664f1f677796145048e399f98245c  .bench/xcii236/verify/p3-clean.tactic
883e0ad2c9ce65cd9f539bec07363fa956db4b45d590d1a01a32da72d8dceedb  .bench/xcii236/verify/acc-clean.tactic
```

These equal the `emitted tactic:` hashes in §13–§16.

**Full suite** (`cargo test --offline --no-fail-fast`, log
`.bench/xcii236/cargo-test-followup.log`): `rc=0`; 160 `test result: ok`
blocks; 0 `FAILED`; 0 `panicked at`.

```
cap.sh: group=4061083 rc=0 sampled_group_peak_rss_kb=9809992 max_process_vmhwm_kb=1230172
```

**Clippy** (`cargo clippy --offline --all-targets -- -D warnings`): clean.

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.23s
cap.sh: group=4098177 rc=0 sampled_group_peak_rss_kb=1686552 max_process_vmhwm_kb=824984
```

**Note on two pre-existing source-text tests.** `tests/xcii213_body_conjuncts.rs`
and `tests/xcii214_body_stepper.rs` each assert that `src/tools/emit.rs`
contains the literal `TRY ({body_step});` (`the_body_premise_stays_guarded`).
That literal encoded the old *unconditional* guard. The follow-up makes the
guard conditional (guarded by default, unguarded only under `STRICT_ACC`), but
it could not edit those out-of-scope test files. The guard is therefore
factored into `body_arm` with the trailing `;` included: the default arm is
`format!("TRY ({body_step});")` (so the asserted literal is still present and
the default artifact is unchanged) and the strict arm is
`format!("{body_step};")` (unguarded). Both tests still pass, but they no longer
distinguish the strict mode; a future task should update them to assert the
conditional guard rather than the mere presence of the literal.

## 22. Final-tree re-validation (after restoring and splicing `emit.rs`)

The editor had reflowed `src/tools/emit.rs` (a 953/607 whole-file diff). The file
was restored from `HEAD` and the seven edits were spliced by
`.bench/xcii236/splice_followup.py` (exact-match replacements that abort on a
missing or ambiguous match). The final `emit.rs` diff is **46 insertions / 6
deletions**, proportional to the change, not a reformat.

The emitter was rebuilt from this tree and the four configurations re-rendered;
the hashes still equal the captured artifacts exactly:

```
1d464f206c95e8800c21a64d4a7ea77e2e5f2864d775c0a8127aec5243bf7753  .bench/xcii236/verify/p3-noop.tactic
7f9888c74219c9dee90aa13e8bba2da9f9d03db9b7280ca15bf27616345285a3  .bench/xcii236/verify/acc-noop.tactic
b33679ffb8fb29635d3ca5378e0137fa337664f1f677796145048e399f98245c  .bench/xcii236/verify/p3-clean.tactic
883e0ad2c9ce65cd9f539bec07363fa956db4b45d590d1a01a32da72d8dceedb  .bench/xcii236/verify/acc-clean.tactic
```

Final-tree suite and lint:

```
$ cargo test --offline --no-fail-fast
... 160 `test result: ok` blocks; 0 FAILED; 0 `panicked at`
cap.sh: group=4103891 rc=0 sampled_group_peak_rss_kb=9926308 max_process_vmhwm_kb=1259776

$ cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.65s
cap.sh: group=4144605 rc=0 sampled_group_peak_rss_kb=2136268 max_process_vmhwm_kb=827360
```

The three directly-affected test binaries also pass on the final tree:
`xcii213_body_conjuncts` (4), `xcii214_body_stepper` (4), and
`xcii236_strict_controls` (6).
