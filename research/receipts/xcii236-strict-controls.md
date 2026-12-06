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
