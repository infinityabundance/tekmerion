# XCII.263 — generic strict certification outside madd, proven on `arm.bignum_add`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `bb642eb` (working tree modified; **not committed or pushed**, per the brief)
- **Deliverables:** `src/tools/config.rs` (flag declaration), `src/tools/emit.rs`
  (emission-boundary wrapper), `tests/xcii263_generic_strict.rs` (tests), this receipt.
- **One-line result:** `TEKMERION_STRICT_CERT=1` now applies the strict
  `(…) THEN NO_TAC` contract at the general arithmetic-close boundary. On the
  non-madd `arm.bignum_add` loop the clean strict capture reaches **0 subgoals**
  (`===CLOSED===`, `EMITTED_SUBGOALS=0`), and the `TEKMERION_BREAK_CERT=noop`
  control raises `Failure("NO_TAC")` (`TacticFailed`, rc=21).

## 1. Why the endpoint was unreachable outside madd

The pilot's primary endpoint counts strict-certified invariant subproofs, but
`TEKMERION_STRICT_P3`, `TEKMERION_STRICT_ACC` and `TEKMERION_STRICT_ZT` are read
only inside `inner_padown_close_checked` (the madd route). A non-madd loop never
calls that constructor, so its emission is byte-identical with and without the
three flags and its strict count is zero by construction. XCII.261 recorded that
as a fact about the frozen tree.

## 2. Mechanism (D1 + D2)

### 2.1 Flags (`src/tools/config.rs`)

Two variables were added to `ENV_VARS`, `ALL_ENV_VARS` and the `sample()` fixture
in sorted position:

| variable | meaning |
|---|---|
| `TEKMERION_STRICT_CERT` | `1` enables generic strict certification at the emission boundary; unset or any other value is off. |
| `TEKMERION_BREAK_CERT` | `noop` is the **negative control only**: it replaces the inner close with `ALL_TAC` while keeping the strict tail. Never a reasoning mode. |

Declaring them in `ALL_ENV_VARS` means the freeze closure binds them. That is the
point of the config module; the frozen engine itself is not re-frozen here.

### 2.2 Wrapper (`src/tools/emit.rs`)

The helper is `strict_cert_wrap_with(tactic, strict, brk)` (pure) behind
`strict_cert_wrap(tactic)` (reads the two variables). The three cases are:

| flags | emitted tactic |
|---|---|
| default | `tactic` — unchanged, byte-identical |
| `STRICT_CERT=1` | `(tactic) THEN NO_TAC` |
| `STRICT_CERT=1` + `BREAK_CERT=noop` | `(ALL_TAC) THEN NO_TAC` |

The parentheses matter: without them a `let … in` tactic would absorb the
trailing combinator. The wrapper is applied at three general arithmetic-close
call sites and nowhere else:

- ARM: `arith_close_arm` (`reason=arith-close … shared=arith_close_arm`);
- x86 add: `arith_close_x86`;
- x86 sub: `arith_close_x86_sub`.

**Control semantics, stated plainly.** The brief wrote the noop case as "return
`ALL_TAC`". A bare `ALL_TAC` does not raise, and the first capture attempt
confirmed it: it left one goal (`Residual`, `subgoals=1`, rc=20). For the control
to satisfy the decisive expectation — `TacticFailed` with `Failure("NO_TAC")` —
the wrapper must substitute `ALL_TAC` as the **inner close** and keep the strict
tail, i.e. `(ALL_TAC) THEN NO_TAC`. That is what is implemented, unit-tested and
demonstrated in §4.2. The deviation is recorded rather than hidden.

## 3. Unit and API tests (`tests/xcii263_generic_strict.rs`)

Nine tests, all passing. They cover the three wrapper cases, the two flag
parsers, the environment-driven wrapper, the real emitted `arm.bignum_add`
tactic (wrapped only when flagged; strict is exactly the parenthesised default),
and the default answer anchor.

```
running 9 tests
test the_break_cert_mode_parses_only_documented_values ... ok
test strict_wraps_the_tactic_and_ends_in_no_tac ... ok
test the_break_control_yields_all_tac ... ok
test the_default_wrapper_returns_the_tactic_unchanged ... ok
test the_flag_names_are_the_declared_ones ... ok
test the_strict_cert_flag_defaults_off ... ok
test the_default_arm_add_answer_keeps_its_anchor ... ok
test the_emitted_arm_add_tactic_is_wrapped_only_when_flagged ... ok
test the_environment_selects_the_three_cases ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.84s
```

The API test renders `arm.bignum_add` through `emit::build_arm` +
`emit::inlined_answer` and asserts:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129 bytes
```

## 4. Dry run (decisive evidence)

Pre-run memory check (`free -g`, taken before the capped runs; the 6G cap is far
below the 80G available):

```
               total        used        free      shared  buff/cache   available
Mem:             125          45          55           0          24          80
Swap:            125          60          64
```

Target: `arm.bignum_add.BIGNUM_ADD_CORRECT`, a variable-length add loop (not
madd). Inputs:

- object `.bench/s2n-bignum/arm/generic/bignum_add.o`
- query `.bench/xcii156/anchors/arm_add/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt`

Each run is one process group through `tools/cap.sh`; the capture compiles and
runs the stamp3 kernel with the genuine replay prelude.

### 4.1 Clean strict — 0 subgoals

```
$ TEKMERION_STRICT_CERT=1 tools/cap.sh --timeout 2400 6G -- \
    bash tools/capture_emitted.sh --task arm.bignum_add.BIGNUM_ADD_CORRECT \
    --arch arm --mode answer --object .bench/s2n-bignum/arm/generic/bignum_add.o \
    --query .bench/xcii156/anchors/arm_add/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt \
    --cap 6G --timeout 1800 --workdir .bench/xcii263/add-strict

ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote …/add-strict/emitted.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376143
emitted tactic: …/add-strict/emitted.tactic bytes=376143 sha256=28e531b525fda6ae759d7ac904544b1a098bae288c30f2ae67eca5bea7577d72
…
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=1629319 rc=0 sampled_group_peak_rss_kb=198716 max_process_vmhwm_kb=198716
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3ac562f1f4d8a9e90a6c4a959e3bda2a1f0d01be2c31f03694c5d6fed5b2eace","attempt":"6609b6486163ad90a03989393c6290449eb668957f4bcc8e8f6355054be2b9d0","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=1628687 rc=20 sampled_group_peak_rss_kb=145336 max_process_vmhwm_kb=140588
```

The emitted answer's protocol tail confirms the wrapper:

```
SM_SIMP_TAC[ARITH_RULE `i < n ==> 1 <= n - i`]]) THEN NO_TAC) g
```

`CAPTURE_OUTCOME` is typed `Residual` with `subgoals=0`, not `Closed`, because
the harness supplied no structured verdict and no independent adjudication; a
zero-goal residual is never promoted to a close by `capture_outcome`. The
decisive facts are the in-kernel `===CLOSED===` marker and `EMITTED_SUBGOALS=0`:
the strict tail found nothing left to fail on.

### 4.2 Negative control — strict tail must raise

```
$ TEKMERION_STRICT_CERT=1 TEKMERION_BREAK_CERT=noop tools/cap.sh --timeout 2400 6G -- \
    bash tools/capture_emitted.sh --task arm.bignum_add.BIGNUM_ADD_CORRECT \
    --arch arm --mode answer --object .bench/s2n-bignum/arm/generic/bignum_add.o \
    --query .bench/xcii156/anchors/arm_add/arm.bignum_add.BIGNUM_ADD_CORRECT/query.txt \
    --cap 6G --timeout 1800 --workdir .bench/xcii263/add-noop

ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote …/add-noop/emitted.tactic mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=346840
emitted tactic: …/add-noop/emitted.tactic bytes=346840 sha256=9b744febb5b8883d2d284ff2c125017b84161fa5fd3ad3409050b8bc34078b77
…
=== capture exit rc=0 ===
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
cap.sh: group=1626911 rc=0 sampled_group_peak_rss_kb=200008 max_process_vmhwm_kb=200012
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"3ac562f1f4d8a9e90a6c4a959e3bda2a1f0d01be2c31f03694c5d6fed5b2eace","attempt":"aabc959624baa5077d06ec855f892213e74971bc1d1e3a1d0eb097c0ba7c638c","reason":"Failure(\"NO_TAC\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=1626401 rc=21 sampled_group_peak_rss_kb=145412 max_process_vmhwm_kb=140752
```

`ANSWER_EXCEPTION: Failure("NO_TAC")` is also in the transcript (line 21979 of
`.bench/xcii263/add-noop/emitted.console`), followed by the harness's
`===TACTIC EXCEPTION===` and `Failure("NO_TAC")`. The answer's protocol tail is
`((ALL_TAC) THEN NO_TAC) g`.

The control artifact is smaller (346840 vs 376143 bytes) because an `ALL_TAC`
tactic no longer names the route support the answer inliner selects. That is an
artifact of the control, not a close.

### 4.3 Default regression — byte identity

```
$ ./target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out .bench/xcii263/default/arm.bignum_add.answer
ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote .bench/xcii263/default/arm.bignum_add.answer mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
$ sha256sum .bench/xcii263/default/arm.bignum_add.answer
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii263/default/arm.bignum_add.answer
```

`376129` bytes and `fec6d538…ef51e5` match the published anchor. The default
protocol tail has no wrapper:

```
 n ==> 1 <= n - i`]]) g
```

## 5. Acceptance commands

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii263_generic_strict --test tools_emit
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok.  9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1623243 rc=0 sampled_group_peak_rss_kb=6342300 max_process_vmhwm_kb=2919584

$ tools/cap.sh --timeout 3600 12G -- cargo test --offline
cargo_test_rc=0
passed=1634 failed=0 ignored=9
grep -c FAILED → 0
cap.sh: group=1650710 rc=0 sampled_group_peak_rss_kb=493428 max_process_vmhwm_kb=543584

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.41s
cap.sh: group=1649202 rc=0 sampled_group_peak_rss_kb=2785200 max_process_vmhwm_kb=796892
```

## 6. Diff (uncommitted)

```
$ git --no-pager diff --stat
 src/tools/config.rs |  6 ++++++
 src/tools/emit.rs   | 63 +++++++++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 69 insertions(+)
```

plus the new untracked `tests/xcii263_generic_strict.rs`. `.bench/xcii263/` holds
the run artefacts and is git-ignored.

## 7. Scope — what this does and does not do

- **Does:** make the strict-certified count reachable **above zero outside
  madd**, demonstrated on the ARM arithmetic-close route (`arm.bignum_add`) with
  a clean strict capture at 0 subgoals and a control that raises.
- **Does not:** wrap every certificate-driven route. The wrapper is applied at
  the ARM `arith_close_arm` and the two x86 arithmetic-close sites; extending it
  to every certificate-driven route, and updating the pilot pre-registration from
  “unreachable” to “reachable”, is the follow-on.
- **Does not** change the frozen engine; a re-freeze is a separate event. Adding
  the two names to `ALL_ENV_VARS` only means a future freeze binds them.
- **Does not** run the pilot.
- **Honest caveat:** the clean strict capture is typed `Residual` with 0
  subgoals, not `Closed`, because no structured verdict/adjudication was
  supplied. The endpoint evidence is the in-kernel `===CLOSED===` marker and
  `EMITTED_SUBGOALS=0`; the control shows the strict tail is live.
