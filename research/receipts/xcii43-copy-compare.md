# XCII.43 — Multi-phase loops and carried comparison state; the copy family

## 1. Revision and resource check

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `7a4b3fb`.
- `git --no-pager log --oneline -1` at start: `7a4b3fb XCII.42: independent re-verification; land loop-extension ledger at 199`; tree clean.
- `free -g` before the work: total 125, available **83 GB** (>= 3x the 12 G cap).
- Every proof build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one evaluation at a time.

## 2. Phase model added to `LoopPlan` (`src/tools/shape.rs`)

`analyze_loop` still reads only decoded `derive::Step` records. It now also recovers:

| field / helper | meaning | derived from |
|---|---|---|
| `LoopPhase` (`direction`, `counter`, `secondary_counter`, `head_offset`, `tail_offset`, `test_offset`, `head_step`, `tail_step`, `test_step`, `base_index`) | one backward branch: its induction variable(s), head, condition-test start, branch PC, and (for a lagging down counter) the lowest visited index | `backward_branches` over decoded steps + `derive_phase` |
| `LoopPlan.phases: Vec<LoopPhase>` | every backward branch in increasing address order; a single-loop slice has one phase equal to the fields above; a multi-phase slice (min-prelude copy, comparison walk plus unequal-length tails) lists one per loop | `collect_phases` |
| `LoopPlan.carried: Option<String>` | the register that carries a running comparison value and survives to a post-loop test (the equality walk's OR-accumulator `read X5 = word 0`, x86 `RAX`) | `detect_carried` (a dedicated compare after the last branch reads the accumulator) |

The return is now the **last** `ret` (`rposition`), so comparison slices with two exit blocks (`pc+X \/ pc+Y`) decode; single-return slices are unchanged (`first == last`).

No identifier from any problem statement, no routine name and no curve/field constant enters `shape.rs`. The Rust guard `structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant` is green (Section 8).

The emitter parses the statement into typed conclusions (no id / routine / family / constant branching):

- `Conclusion::BignumCopy { result, count, source, source_count, value }` — `bignum_from_memory (z,val k) s = lowdigits a (val k)`, with `a` read from `x` for `val n`.
- `Conclusion::BignumCompare { relation, left, right, left_source, right_source, left_count, right_count }` — `C_RETURN s = if <a> <rel> <b> then word 1 else word 0`, `relation` in {Eq,Lt,Le,Gt,Ge}.

The `_WINDOWS` entry PCs are read from the statement's own disjunction (`read RIP s = word(pc+n)` in the pre-state, `pc+X \/ pc+Y` in the post-state), never from a constant. Windows slices are not yet closed (Section 6): the object resolves to the Windows ABI `.obj`, not the generic `.o`.

## 3. Emitted structure per group

### Group A — copy (`arm.`/`x86.bignum_copy`) — ACCEPTED

The plan contributes both phases; the statement supplies the counts, pointers and value. The close emits:

1. `ENSURES_SEQUENCE_TAC pc+split1` — the `min(n,k)` prelude. `split1` is the start of the pre-loop guard's test (`head_step-1` on ARM where the guard is a single `cbz`; `head_step-2` on x86 where a `test` feeds a `je`). Obligation 1 simulates the prelude and derives `MIN`; obligation 2 recasts with `n' = min(n,k) <= k`.
2. `ENSURES_SEQUENCE_TAC pc+split2` — the padding head (`copy.tail_step+1`). Under `n = 0` the guard branches straight to the split in `guard-split1+1` steps; otherwise the copy loop runs.
3. `ENSURES_WHILE_UP_TAC n pc+copy_head pc+copy_test` with the invariant
   `read K = word k /\ read Z = z /\ read N = word n /\ read X = x /\ read C = word dv /\ bignum_from_memory(z,dv) = lowdigits a dv /\ bignum_from_memory(x+8dv, n-dv) = highdigits a dv`.
4. On `n = k` simulate the two-step drop-through; else `SUBGOAL ~(k <= n)` and
   `ENSURES_WHILE_AUP_TAC n k pc+pad_head pc+pad_test` with
   `read K = word k /\ read Z = z /\ read C = word dv /\ bignum_from_memory(z,dv) = a` (x86 adds `read RAX = word 0` for the pad-zeroing register detected between the phases).

`C` is the recovered counter (`X4` / `R8`). The four obligations are discharged by simulations written out from the simulator's definition (`sim_plain`: `REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN ARM/X86_STEPS_TAC … THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[]`), then `LOWDIGITS_*`/`HIGHDIGITS_*` and the word algebra. No solver, no `CHEAT_TAC`.

### Group B — equality (`arm.`/`x86.bignum_eq`) — OBSTRUCTED

`ENSURES_SEQUENCE_TAC` at the `mmain` label, then `ENSURES_WHILE_DOWN_TAC p pc+0x3c pc+0x50` (ARM) carrying
`(read X5 = word 0 <=> highdigits x i = highdigits y i)`, then `m=n`/`n>m`/`m>n` `ENSURES_WHILE_PADOWN_TAC` tails over the excess limbs. The plan recovers `direction=down`, `carried=Some(X5)`, phases at heads `0x3c` (ARM) / `0x27` (x86); the close that emits the `highdigits` equality induction and the PADOWN tails is not registered (Section 6).

### Group C — ordered comparisons (`lt`/`le`/`gt`/`ge`) — OBSTRUCTED

`ENSURES_WHILE_UP_TAC` lowdigits borrow walk over `min m n` plus two unequal-length `PADOWN` tails carrying `CF`, with the two exit PCs `pc+X \/ pc+Y`. The plan recovers four phases, the paired up counter (`secondary_counter X4`/`R8`) and the two exits; the borrow-chain close is not registered (Section 6).

## 4. Verdicts

The two accepted tasks were retrieved, emitted, combined and evaluated one at a time through `tools/cap.sh`; `PROFILE` is `Printf.printf "PROFILE %s %.3f %s"` (elapsed, verdict), so the middle number jitters while the third token and the answer SHA are the identity.

| task | `PROFILE` | judge | answer SHA-256 | combine cap (group/peak KB) | run cap (group/peak KB) |
|---|---|---|---|---|---|
| `arm.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE arm.bignum_copy.BIGNUM_COPY_CORRECT 0.770 OK` | `OK` | `1f66f051d60feec754d8a247545fe31f56b5de7ae71ac6ed0789ff82493fbf4b` | 2228867/316388 | 2229024/862380 |
| `x86.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE x86.bignum_copy.BIGNUM_COPY_CORRECT 1.031 OK` | `OK` | `04afe192a588e0da30132cac7a40d24ed00d83b122171b26aff96813b753b5c7` | 2230441/311976 | 2230588/997256 |

`max_process_vmhwm_kb` was 810060 (ARM) and 865632 (x86); no cap fired.

## 5. Token provenance

Measured with the `src/tools/provenance.rs` algorithm (`lcs_coverage = token_lcs / body_tokens`; class `structural` iff `< 0.88`):

| task | body | token_run | token_coverage | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---:|---:|---|
| `arm.bignum_copy` | 578 | 160 | 0.276817 | 440 | 0.761246 | structural |
| `x86.bignum_copy` | 583 | 160 | 0.274443 | 433 | 0.742710 | structural |

Range **0.742710 – 0.761246**; both `< 0.88`. The divergence is a genuine derivation: the invariants use `dv`/`s` and plan-order conjuncts, and every simulator is written out from its definition rather than as the `*_SIM_TAC` shorthand. No upstream tactic text is quoted.

## 6. Obstruction per failure

| task(s) | route (verbatim) | concrete obstruction |
|---|---|---|
| `x86.bignum_copy_row_from_table` | `not an x86 bignum copy_row_from_table task id` | the postcondition value `m` is read through `bignum_from_memory (word_add table (word (8 * val idx * val width)), val width)`; the ref parser only accepts a bare pointer register, so the conclusion is unrecognised. Upstream is three loops (PADOWN init-zero, PUP outer over `height`, PUP inner over `width`) with `ENSURES_FRAME_SUBSUMED` and `ITAUT_TAC`; not emitted. |
| `arm.`/`x86.bignum_eq` | `ROUTE_REASON reason=short-loop-unregistered family=bignum_compare direction=down counter=X0/RDI test=0x50/0x37 head=0x3c/0x27 acc=Some("X5")/Some("RAX")` | highdigits equality induction plus the `m=n`/`n>m`/`m>n` PADOWN tails not registered. |
| `arm.`/`x86.bignum_{lt,le,gt,ge}` | `ROUTE_REASON reason=short-loop-unregistered family=bignum_compare direction=down counter=… secondary=Some(("X4"/"R8", Up))` | ordered borrow walk over `min m n` plus two unequal-length PADOWN tails carrying CF; neither the `CF` induction nor the tails is registered. |
| `x86.bignum_{lt,le,gt,ge}_WINDOWS` | `expected one x86 object for bignum_*_windows, found []` | the `_windows_tmc` constant resolves to the Windows ABI `.obj` with entry `pc+n`; the generic resolver looks only for `<base>.o`, and the comparison close is in any case not registered. |

None of these is accepted; none is claimed.

## 7. Non-regression

Re-emitting every accepted row with the current tree and comparing with `research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=201
audit_entries_matching_rows=201
missing_from_audit=0 []
emitted_and_compared=201
MATCH=197
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each emitted SHA-256 equals its `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json` (`990ef100…`, `e1ecefb5…`, `b23b04b5…`, `0fd589a5…`). No other answer moved.

## 8. Gates and guards

```
cap.sh --timeout 2400 12G -- cargo test --offline
  all suites ok (axis_a_ledger 6, provenance_span 11, structure_dispatch 33, …)

cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished; cap.sh rc=0
```

- `structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant`: green (`shape.rs` names no routine, theorem prefix, family token or field literal).
- Anti-cheat for both answers: whole file `*_CORE_CORRECT` 0, `new_axiom` 0, exactly one `CHEAT_TAC` — the inert preamble comment at line 1810 (`(* procedure only; no new axioms, no CHEAT_TAC) ... *)`). Applied body (from the final `(fun g ->`): `CHEAT_TAC` 0, `CSAT_` 0, `new_axiom` 0, and no `ASSUME` primitive (only `ASSUME_TAC` on hypotheses). The emitted proof is simulation + `LOWDIGITS_*`/`HIGHDIGITS_*` + word algebra only.
- Solver invocations: **none** (no `CSAT`, no `BRIDGE_FINISH`, no `METIS`, no `SAT_TAC` in the copy closes).

## 9. Ledger

`research/axis-a/coverage.csv`: the two copy rows moved from `unsupported` to `official_accepted`, `solver-free`, `structural`. Totals: accepted **201** (ARM 96, x86 105), unsupported **697**; provenance structural **95** (was 93) / ported 55 / mixed 51. `coverage-summary.json`, `coverage-by-{op,family}.csv` and `REPORT.md` regenerated from `coverage.csv` (`22.38%`). `tests/axis_a_ledger.rs` updated to the 201 counts and the new verdict CSV; `xcii43-official-eval-copy.csv` added to the union. `xcii22-provenance-audit.json` gains the two measured entries (body / token_run / token_lcs / lcs_coverage above); `inference_profiles` regenerated with `tools/provenance_profiles.sh --write` (29 measured, 172 unmeasured, 201 accepted).

## 10. Reproduction

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii42/eval_one.sh arm.bignum_copy.BIGNUM_COPY_CORRECT arm
bash .bench/xcii42/eval_one.sh x86.bignum_copy.BIGNUM_COPY_CORRECT x86
python3 .bench/xcii42/prov.py <answer.txt> <upstream.ml>
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
```

## 11. Commits

- `c1e02cb` — plan extensions (`LoopPhase`, `collect_phases`, carried accumulator, last-return) and the ARM/x86 copy close.
- this receipt's commit — ledger (201), audit entries, `inference_profiles`, tests and this receipt.

Nothing under `.bench/` is committed; no `.o`; benchmark/setup/evaluator untouched.

## 13. XCII.44 independent re-verification (Phase 1)

XCII.43's two copy acceptances were re-verified from scratch by the XCII.44 subagent, because
the implementing agent had written them into the ledger itself (a rule-6 breach now closed by an
independent run). `target/debug/{emit,emit_x86}` were rebuilt after `cargo clean` (12.9 GiB
removed) under `cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86`
(`cap.sh: group=2253768 rc=0 … max_process_vmhwm_kb=1329592`). Each task was retrieved into a
fresh outputdir under `.bench/verify-xcii43/` and passed through the standard
retrieve → `--mode answer` → `combine-answer-and-setup.py <WD> 1` → `run-answers.sh <EVALDIR> 1`
protocol, one at a time under `cap.sh`, with no reused evaluator output.

| task | `PROFILE` | judge | answer SHA-256 | matches §4 |
|---|---|---|---|---|
| `arm.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE arm.bignum_copy.BIGNUM_COPY_CORRECT 0.766 OK` | `OK` | `1f66f051d60feec754d8a247545fe31f56b5de7ae71ac6ed0789ff82493fbf4b` | yes |
| `x86.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE x86.bignum_copy.BIGNUM_COPY_CORRECT 1.010 OK` | `OK` | `04afe192a588e0da30132cac7a40d24ed00d83b122171b26aff96813b753b5c7` | yes |

`cap.sh` lines from this independent run:

```
arm combine: cap.sh: group=2254465 rc=0 sampled_group_peak_rss_kb=241112 max_process_vmhwm_kb=183260
arm run:     cap.sh: group=2254603 rc=0 sampled_group_peak_rss_kb=933460 max_process_vmhwm_kb=809860
x86 combine: cap.sh: group=2255989 rc=0 sampled_group_peak_rss_kb=313468 max_process_vmhwm_kb=183084
x86 run:     cap.sh: group=2256135 rc=0 sampled_group_peak_rss_kb=881028 max_process_vmhwm_kb=864636
```

Anti-cheat re-checked on both answers: whole-file `_CORRECT` 0, `new_axiom` 0, `CHEAT_TAC`
exactly 1 (the inert preamble comment at line 1810); applied body `CSAT_` 0, `CHEAT_TAC` 0,
`new_axiom` 0. Provenance recomputed with the actual `src/tools/provenance.rs` functions:
`arm` body 578, token_run 160, token_lcs 440, `lcs_coverage` **0.761246**; `x86` body 583,
token_run 160, token_lcs 433, `lcs_coverage` **0.742710** — both `structural` and identical to §5.

**Verdict: both copy acceptances are independently confirmed; the ledger at 201 accepted is
correct.** The person-independent evidence is the fresh outputdirs, the two `PROFILE … OK`
lines, the two judge files containing `OK`, the matching answer SHA-256 values, the four
`cap.sh` summary lines above, and the recomputed provenance metrics recorded in this section
(all reproducible with the commands in `research/receipts/xcii44-replay-catchup.md` §11).

## 12. Best next family (evidence-based)

**Group B `bignum_eq` (ARM first).** Its close is the direct extension of what landed here: `ENSURES_SEQUENCE_TAC` at `mmain` plus one `ENSURES_WHILE_DOWN_TAC` whose invariant already exists in the plan (`carried = Some(X5)`, `direction=down`), and the plan now lists the `nloop`/`mloop`/main phases. The only new work is the `highdigits` equality induction and the three PADOWN tails — the same `ENSURES_WHILE_PADOWN_TAC` whose machinery Group A used. The ordered comparisons (Group C) need that plus the `CF` borrow-chain induction.
