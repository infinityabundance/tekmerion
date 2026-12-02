# XCII.10 — the official ARM p25519 add/sub/neg answers now close solver-free

- **Date:** 2026-12-02
- **Branch / HEAD:** `staging` @ `a1de3d7`; no branch, commit or push made.
- **Task:** make route selection give the **official** answers for
  `arm.bignum_{add,sub,neg}_p25519` the solver-free algebraic close that the
  record already proves (`xlviii-portable-axis-a.md`, `lii-solver-free-assembly.md`),
  then evaluate them officially and report the true solver split.
- **Outcome:** all three official answers take the solver-free entry points and
  the unmodified evaluator returns **`OK`** for all three. The emitted eval
  sources contain **zero** references to `CSAT`/`cadical`/`inference_count`, so
  no `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` invocation
  path exists. Solver split in this run: **3 of 3 solver-free**.

## 1. The solver-free chain (found, not invented)

All three closes live in `tools/bridge.ml` and were already in the tree:

| op | emitted entry point | chain |
|---|---|---|
| add | `BRIDGE_ADD_REF_ALG_TAC` (`bridge.ml:6449`) | `bridge_add_residue_dispatch` (`:6432`) → `bridge_add_residue_plan` (`:6305`) with `ADD_RESIDUE_FOLD` (`:6136`), falling back to `bridge_add_ref_alg_close` (`:4785`) |
| sub | `BRIDGE_SUB_RESIDUE_ALG_TAC` (`:6040`) | `bridge_sub_ref_core … BRIDGE_FINISH_KEEP_ALG_TAC` |
| neg | `BRIDGE_NEG_REF_ALG_TAC` (`:5126`) | `bridge_neg_ref_core … BRIDGE_FINISH_KEEP_ALG_TAC` |

The common finish is `BRIDGE_FINISH_KEEP_ALG_TAC` (`bridge.ml:4689`), whose last
step is `BRIDGE_ALGEBRA_TAC` (`:4641`) → `BRIDGE_ORACLE_TAC` (`INT_ARITH` /
linear certificate / Farkas). It never calls `BRIDGE_CSAT_TAC`.

The assisted route, by contrast, is `BRIDGE_FINISH_KEEP_TAC` (`:987`), which ends
in `BRIDGE_CSAT_TAC` (`:938`) and shells out to `cadical`. The `…_ALG_TAC`
entries are the routes the XLVIII portable run exercised with `cadical` shimmed
to exit 127; XLVIII §2 records `3/3 OK` and `grep -c cadical` = 0 on all six
logs. This receipt does not re-derive that result; it makes the **official**
answer select the same entries by default.

The emitted tactic is assembled through the same path as before:
`--mode answer` + `tactic_is_algebraic(&info.tactic)` selects
`inlined_answer_solver_free` (`src/tools/emit.rs`), which prunes the bridge by
reachability and **errors** if a reached phrase contains `CSAT`/`cadical`/
`BRIDGE_CSAT` (`solver_free_bridge_phrases`, `src/tools/emit.rs`). The emit
succeeded for all three, so the pruned assembly is solver-free by construction.

### 1.1 Confirmation against the recorded artefact

The emitted answers were compared with `.bench/xlviii-portable/answers/`:

```
sub  sha256 0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430  (old == new)
neg  sha256 b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae  (old == new)
add  old f4d43b01…  new 990ef100…  (tactic tail identical; library text moved)
```

`sub` and `neg` are byte-identical to the XLVIII portable answers. `add` has the
**same tactic tail** (`BRIDGE_ADD_REF_ALG_TAC … p_25519`) but a different inlined
library text, because `tools/bridge.ml` gained the shipped folded add close
(`lv-add-folded-residue.md`, `lix-add-folded-shipped.md`) after XLVIII. The
mechanism is the same; only the reachable add library content advanced.

## 2. The selection rule

`src/tools/emit.rs` gains:

```rust
pub fn solver_free_close_default(arch: &str, family: &str, op: &str) -> bool {
    arch == "arm" && family == "p25519" && matches!(op, "add" | "sub" | "neg")
}
```

and `build_arm` uses `gated = algebraic_close_requested(task) || solver_free_close_default("arm", &family, op)`.
`TEKMERION_ALG_CLOSE` remains the explicit per-task force; nothing else changes.

**This is family/op-keyed, not structural, and the reason is recorded.** The
available Rust structural recognisers are weaker than the OCaml certificate
recogniser:

- `sub_residue_shape` derives the early-borrow split for p256/p384/p256k1/sm2 as
  well as p25519; it does **not** reproduce the recogniser's top-digit-mask
  check, and `xxxvii-direct-residue.md` §3 records that the OCaml recogniser
  rejects exactly those shapes. Routing on `sub_residue_shape` alone would emit
  answers the recogniser then rejects (an unprovable answer).
- `shape::classify`'s `D1` recognises only the self-addressed **doubling** chain,
  not the general two-operand add; there is no Rust recogniser for the negation
  shape.

The certificate's *availability* is therefore the measured set, which is exactly
`ALGEBRAIC_CLOSE_TASKS` (`arm`, `p25519`, `{add,sub,neg}`). Two tests pin the
family/op rule to that list in both directions, so the measured routes cannot
drift out of (or into) the default selection:

- `src/tools/emit.rs::the_default_solver_free_set_is_the_measured_family_and_operation_set`
- `tests/tools_emit.rs::solver_free_close_defaults_to_the_measured_family_and_operation`

Both assert x86 p25519 and every other ARM family/op tested stay off the default.

## 3. Official evaluation (unmodified evaluator, ARM `emit`, one at a time)

Workdir `.bench/s2n-bignum-bench/xcii10-official-wd`, eval
`eval-20261202_033440`, `num_cores=1`. Emit used the official spent manifest
(the default guard refuses `25519`; the brief's command omitted the flag that
the existing official evals use):

```
target/debug/emit --spent --spent-manifest research/protocols/xcii1-official-eval-spent.json \
  --task <TASK> --mode answer --out <wd>/<TASK>/answer.txt
```

`combine-answer-and-setup.py <wd> 1` — all three `syntactic check PASSED`.
`bash run-answers.sh eval-20261202_033440 1` under
`tools/cap.sh --timeout 1800 12G`:

```
cap.sh: group=1460121 rc=0 sampled_group_peak_rss_kb=805512 max_process_vmhwm_kb=757296
```

| task | answer bytes | `PROFILE` (harness wall) | verdict |
|---|---:|---:|---|
| `arm.bignum_add_p25519` | 178,827 | 0.536 s | **OK** |
| `arm.bignum_neg_p25519` | 157,460 | 0.486 s | **OK** |
| `arm.bignum_sub_p25519` | 181,554 | 0.308 s | **OK** |

All three `*.run.errlog` are 0 bytes. `verdicts.csv`
(`.bench/xcii10-official/verdicts.csv`):

```
Problem,Verdict
arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT,OK
arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT,OK
arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT,OK
--,
SUMMARY,
OK,3
```

`bench_run` returns `OK` only when the axiom set is unchanged, so no new axioms
and no `CHEAT_TAC`.

### 3.1 Solver label by invocation

The applied tactic tails in the generated eval `.ml`:

```
BRIDGE_ADD_REF_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
BRIDGE_SUB_RESIDUE_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
BRIDGE_NEG_REF_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
```

The sub tail also carries the structural split the residue route proves:

```
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [3;4;7;8] (1--8) THEN
SUBGOAL_THEN `carry_s8 <=> m < n` SUBST_ALL_TAC THENL
 [BRIDGE_BORROW_FLAG_TAC ORELSE (MATCH_MP_TAC FLAG_FROM_CARRY_LT …); ALL_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_SUB_P25519_EXEC [11;12;13;14] (9--17) THEN
… THEN BRIDGE_SUB_RESIDUE_ALG_TAC … p_25519
```

`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` are **not
invoked**: the generated eval sources have no reference to them at all, so the
invocation path does not exist:

```
$ grep -c -E "CSAT|cadical|inference_count" ml_files_*.ml
ml_files_arm_bignum_add_p25519.ml:0
ml_files_arm_bignum_neg_p25519.ml:0
ml_files_arm_bignum_sub_p25519.ml:0
```

Verdict: **add, sub, neg are all solver-free** by invocation.

## 4. Regression tests (verbatim)

All run through `tools/cap.sh 12G`, rc=0 for every invocation:

```
$ cargo test --offline --lib
test result: ok. 216 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

$ cargo test --offline --test tools_emit
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

$ cargo test --offline --test tools_guard
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

$ cargo test --offline --test tools_derive
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

$ cargo test --offline --test axis_a_ledger
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo clippy --offline --lib --tests -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.98s
```

### 4.1 Fixture changes (and why)

The byte-identity suite (`tests/tools_emit.rs`) records the emitter's inline
answer, so the changed tactic moves exactly three fixtures. Re-recorded with
`TEKMERION_RECORD_ANSWERS=1 cargo test --offline --test tools_emit`; `git
status` showed only these three, no others:

```
tests/fixtures/answers/arm/bignum_add_p25519.answer.txt  (tail: BRIDGE_ADD_REF_TAC -> BRIDGE_ADD_REF_ALG_TAC)
tests/fixtures/answers/arm/bignum_neg_p25519.answer.txt  (tail: BRIDGE_NEG_REF_TAC -> BRIDGE_NEG_REF_ALG_TAC)
tests/fixtures/answers/arm/bignum_sub_p25519.answer.txt  (tail: BRIDGE_SUB_REF_TAC -> two-segment split + BRIDGE_SUB_RESIDUE_ALG_TAC)
```

Only the tactic tail moved (add/neg: 1 line; sub: the split adds 2 lines). No
library text, statement, or unrelated assertion changed.

## 5. x86 counterpart

Not claimed and not changed. XLVIII §6 records that the x86 p25519 rows cannot be
exercised through the gate (`ALGEBRAIC_CLOSE_TRIALS` is defined but never
consulted). `build_x86` still uses only `algebraic_close_requested(task)`, and
`emit_x86` for `x86.bignum_add_p25519` still emits the SAT entry:

```
BRIDGE_ADD_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
```

No x86 task default was added.

## 6. What was not reproduced / limits

- The XLVIII **shim** control was not re-run here; instead the official eval
  sources were shown to contain no `CSAT`/`cadical` reference at all, which is a
  stronger statement for these three artefacts (no invocation path exists).
- The `add` answer is **not** byte-identical to the XLVIII portable answer: the
  inlined reachable bridge content changed when the folded add close shipped.
  The tactic tail is identical. `sub`/`neg` are byte-identical.
- No inference-count or strict-cost measurement is claimed here; the ledger
  solver split is the only quantity updated.
- `research/axis-a/**` (the coverage ledger) was not edited, per the brief. The
  orchestrator should relabel the three routes to solver-free; this receipt is
  the evidence.
- The brief's literal emit command lacks `--spent --spent-manifest`; the default
  guard refuses `25519` as held out, so the official spent manifest
  (`research/protocols/xcii1-official-eval-spent.json`) was used, as in the
  other official evals.

## 7. Files changed

- `src/tools/emit.rs` — `solver_free_close_default`; `build_arm` default gate;
  one unit test.
- `tests/tools_emit.rs` — one test pinning the default rule to the measured set.
- `tests/fixtures/answers/arm/bignum_{add,sub,neg}_p25519.answer.txt` — the
  three tactic tails (Section 4.1).
- `research/receipts/xcii10-solver-free-official.md` — this receipt.

No theorem statement, problem/setup/evaluator, timeout, `research/axis-a/**`,
`src/episteme/**`, `src/native/**`, `Cargo.*`, `TODO.md`, `README.md`, or
existing receipt was changed.

## 8. One-line verdict

```
XCII.10: official ARM p25519 add/sub/neg now emit BRIDGE_{ADD_REF,SUB_RESIDUE,NEG_REF}_ALG_TAC; official eval OK 3/3 (add 0.536s, neg 0.486s, sub 0.308s), zero CSAT/cadical references in the eval sources -> 3/3 solver-free; tests 216/15/29/26/5 green, clippy clean.
```
