# XCII.39 — ARM unoptimised Montgomery: object selection fixed; core derivation obstructed

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `dbb01a8`.
- **Objective:** close the 20 scalar/unoptimised ARM Montgomery tasks by (a) fixing
  object selection so the object comes from the problem's declaration and (b)
  implementing the scalar Montgomery core derivation.
- **Result: (a) done and tested; (b) obstructed at a precise subgoal.** No task is
  accepted. No emitted answer cites any `_CORE_CORRECT`, `CHEAT_TAC`,
  `new_axiom`, `ASSUME`, or an unproved premise: there is no accepted answer this
  cycle, so the integrity rule is met vacuously. The only verified run is a
  calibration **port** of the genuine upstream proof, used to confirm that the
  corrected object selection feeds the right program; it is measured, reported as
  a port, and **not** entered as an answer.

## 1. Inventory (20 targets, from `research/axis-a/coverage.csv`, read only)

| curve | operation | `_UNOPT_CORE_CORRECT` | `_UNOPT_CORRECT` | `AMONT…_UNOPT_CORE` | `AMONT…_UNOPT` |
|---|---|---:|---:|---:|---:|
| p256 | montmul | ✓ | ✓ | ✓ | ✓ |
| p256 | montsqr | ✓ | ✓ | ✓ | ✓ |
| p384 | montmul | ✓ | ✓ | ✓ | ✓ |
| p384 | montsqr | ✓ | ✓ | ✓ | ✓ |
| p521 | montmul | ✓ | ✓ | — | — |
| p521 | montsqr | ✓ | ✓ | — | — |

20 total. No id containing `25519`, `p256k1`, `secp256k1`, `sm2` was read; the
emitter guard is unchanged. No optimised (`_CORE_CORRECT` without `UNOPT`) object
was attempted.

## 2. Step 0 — object selection (fixed)

### 2.1 The defect (XCII.38 §3.2)

`build_arm` called `object_for("arm", op, family, repo)`, which searched for
`bignum_<op>_<family>.o`. For `…p256.montmul` that is
`arm/p256/bignum_montmul_p256.o` — the **optimised** SLOTHY object (205 steps).
The unoptimised object is `arm/p256/unopt/bignum_montmul_p256_base.o` (176
instructions), so every `_UNOPT` task decoded the wrong program.

### 2.2 The fix

The problem's own declaration is used. `build_arm` now calls
`object_for_declared` (`src/tools/emit.rs`), which:

1. reads the execution constant from the precondition's
   `aligned_bytes_loaded s (word pc…) <mc>` clause (`declared_exec_constant`);
2. resolves `<mc>` through the benchmark's `define_assert_from_elf` /
   `define_from_elf` and `mk_sublist_of_mc` declarations in the problem's
   `inlined_locations` files (`resolve_mc_in_texts`, `defined_elf_for`,
   `sublist_parent`);
3. returns the ELF path exactly as declared, and refuses if a declared program
   cannot be resolved.

For the two forms the corpus uses:

```
define_assert_from_elf "bignum_montmul_p256_unopt_mc" "arm/p256/unopt/bignum_montmul_p256_base.o"
mk_sublist_of_mc "bignum_montmul_p256_unopt_core_mc" bignum_montmul_p256_unopt_mc …
define_from_elf "bignum_montmul_p256_mc" "arm/p256/bignum_montmul_p256.o"
mk_sublist_of_mc "bignum_montmul_p256_core_mc" bignum_montmul_p256_mc …
```

so a `_UNOPT` core resolves to `…/unopt/…_base.o` and the normal core to the
optimised `.o`. There is no task-id pattern match. The historical
`object_for` search remains only as the fallback for a bench-free corpus that
carries **no** declaration metadata at all (the hermetic fixture corpus drops
`inlined_locations`); a corpus that *does* declare a program but whose
declaration cannot be resolved is an error, never a silent fallback.

### 2.3 Test (driven by the declared path, no task ids hardcoded)

Three unit tests in `mod object_selection_tests`:

```
test tools::emit::object_selection_tests::the_declared_program_is_read_from_the_precondition ... ok
test tools::emit::object_selection_tests::a_declared_unoptimised_core_resolves_to_the_unoptimised_object ... ok
test tools::emit::object_selection_tests::a_declared_optimised_core_resolves_to_the_optimised_object ... ok
```

They build a synthetic ml file with an unoptimised `mk_sublist_of_mc` chain and an
optimised `define_from_elf` chain, extract the constant from two synthetic
preconditions, and assert the two resolved paths. The resolver never inspects a
task id.

### 2.4 Evidence on the real corpus (all 40 block tasks)

`./target/debug/emit --task <id> --mode answer --spent --spent-manifest
.bench/xcii39/spent-union.json`, first `reason=` token:

| tasks | decoded object | reason |
|---|---|---|
| all 12 `MONTMUL/MONTSQR …_UNOPT*` (p256/p384/p521) | scalar base `.o` (175 steps) | `montgomery-karatsuba-no-vector-product` |
| all 20 optimised `…_CORE_CORRECT`/`_CORRECT` | optimised `.o` | `montgomery` (passes the vector-Karatsuba recogniser) |
| 4 `AMONTMUL …_UNOPT*` | scalar base `.o` | `montgomery-karatsuba-almost-unregistered` |
| 4 `AMONTSQR …_UNOPT*` | (not reached) | postcondition parse fails: `unrecognised postcondition equality shape` |

The discriminator is decisive: the scalar object has no vector partial products,
so it now stops at `no-vector-product`; the optimised object still reaches the
Karatsuba plan. Before the fix every `_UNOPT` task printed the 205-step plan
(XCII.38 §3.2); after the fix it decodes the 175-step scalar program.

## 3. The Montgomery interface (recovered as mathematics)

From the decoded unoptimised object `bignum_montmul_p256_base.o` (176
instructions; the core executes steps 1–175, excluding the final `ret`) and the
genuine upstream argument, the scalar schedule is an ADK Karatsuba product
interleaved with a word-carry Montgomery reduction. Let

- `a = bignum_of_wordlist[x_0;x_1;x_2;x_3]`, `b` likewise (the two inputs);
- `a_lo = [x_0;x_1]`, `a_hi = [x_2;x_3]`, and similarly for `b`.

The regions (1-based executed instruction ordinals) are:

| region | steps | mathematics |
|---|---|---|
| lower ADK product | 1–28 | `L = a_lo*b_lo` (256 bits) |
| low Montgomery reduction | 29–46 | `2^128 * L' = L + p*m0`, `m0 = [mullo_s5; sum_s33]` |
| upper ADK product | 47–70 | `H = a_hi*b_hi` |
| absolute differences | 71–86 | `|a_hi−a_lo|`, `|b_lo−b_hi|` |
| sign | 87 | `msgn` (XOR of the two comparisons) |
| `H + L'` | 88–94 | `S = H + L'` (5 words) |
| mid ADK product | 95–118 | `M = |a_hi−a_lo|*|b_lo−b_hi|` |
| net accumulation | 119–135 | `2^128 * N = a*b + p*(2^128+1)*m0` |
| last two Montgomery steps | 136–154 | `2^256 * t = a*b + p*((2^128+1)*m0 + 2^128*m1)`, `m1 = [sum_s121; sum_s140]`, `t = [sum_s148;sum_s149;sum_s152;sum_s153;sum_s154]` |
| quotient approximation | 155–165 | `h = t DIV 2^256 < 3`; `t − (h+1)p` and its borrow `carry_s165` |
| final correction | 166–175 | masked add-back; stored `[sum_s166;sum_s169;sum_s170;sum_s173] = t MOD p` |

The pre-reduction identity is the interface clause, with `t` the **pre-reduction**
value (not the corrected result):

```
2^256 * t = a*b + p_256 * ((2^128 + 1)*m0 + 2^128*m1)
```

It yields `t < 3*p_256` and `(2^256 * t == a*b) (mod p_256)`; the correction then
produces `t MOD p`, and `INVERSE_MOD_RMUL_EQ` gives
`(inverse_mod p_256 (2^256) * a*b) MOD p_256`.

## 4. Mechanism and the exact obstruction

The emitter still refuses the scalar object at classification
(`montgomery-karatsuba-no-vector-product`): `classify_mont_karatsuba` requires
vector partial products, which the unoptimised scalar object does not have.
Fixing that alone is not a mechanism, so a derivation was attempted directly.

**Single-pass simulation.** `ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_P256_UNOPT_CORE_EXEC
<accumulate> (1--175)` runs all 175 instructions. After the frame is discharged
and the memory expanded, the goal is exactly the raw identity:

```
val sum_s166 + 2 EXP 64 * val sum_s169 + 2 EXP 128 * val sum_s170 +
2 EXP 192 * val sum_s173 =
(inverse_mod p_256 (2 EXP 256) * a * b) MOD p_256
```

**Calibration (route and object).** Wrapping the genuine upstream tactic as the
answer verifies — this confirms the corrected object selection feeds the right
`BIGNUM_MONTMUL_P256_UNOPT_CORE_EXEC` and that the benchmark setup carries the
needed lemmas (`p256shortredlemma` is proved before the theorem):

```
PROFILE arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT 6.951 OK
judge: OK
cap.sh: group=1794563 rc=0 sampled_group_peak_rss_kb=1275632 max_process_vmhwm_kb=1103844
answer SHA-256: 0ca713561da20dd03994346d9e06dedf1dfa4bae4adb83e8deac283d4221939b
```

This answer is a **port**: its ordered-token coverage against
`arm/proofs/bignum_montmul_p256.ml` is

```
body_tokens=1921 token_run=1918 lcs=1918 span_coverage=0.998438 lcs_coverage=0.998438
```

`0.998438 ≥ 0.88`, so it is a mechanism defect and is not accepted (XCII.38 §6
records the same for the `_alt` ports).

**Two-phase attempt (the brief's prescription).** `t` was named from the
pre-reduction words `[sum_s148;sum_s149;sum_s152;sum_s153;sum_s154]`, with
`m0 = [mullo_s5;sum_s33]`, `m1 = [sum_s121;sum_s140]`, and the pre-reduction
equality asserted as a `SUBGOAL_THEN`. The simulation, frame discharge, memory
expansion, and all three `ABBREV_TAC`s succeed. The proof fails at exactly:

```
PROVE: 2 EXP 256 * t = a * b + p_256 * ((2 EXP 128 + 1) * m0 + 2 EXP 128 * m1)
PROFILE arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT 8.190 FAIL
judge: FAIL
cap.sh: group=1805175 rc=0 sampled_group_peak_rss_kb=1164280 max_process_vmhwm_kb=1094396
answer SHA-256: 6b6788200d9c71a6a2c743354ee21ee03f5538e7ecf4edd89c257ec091eeacab
```

The single `ACCUMULATOR_* → DESUM_RULE/DECARRY_RULE → REAL_INTEGER_TAC` pass does
not close the equality: the sign-magnitude cross product (`cneg`/`csetsm`/`cinv`/
`eor`, `msgn`) must be resolved in the upstream's **staged** subgoals (lower
product, `L'`, upper product, the two absolute differences, the sign, `H+L'`, the
mid product, the net accumulation) before the last two Montgomery steps can be
linearly combined. Those stages are schedule-specific: they name the partial
multiples and the pre-reduction words by decoded step ordinal. The current
`shape::MontPlan` exposes only `product/reduction/correction` boundaries, not the
column→word map or the reduction's partial multiples (XCII.38 §5 step 1). That
is the missing component, and it is not derivable from the plan as it stands.

**A second, independent obstruction** was exposed for the `AMONTSQR` targets:
they fail earlier still, at postcondition parsing
(`unrecognised postcondition equality shape`), before any decode. The
`AMONTMUL` targets fail at `montgomery-karatsuba-almost-unregistered` (the
almost variant is refused by the classifier).

## 5. No-cheat evidence

- No accepted answer exists this cycle, so no answer inline exists and nothing
  cites a `_CORE_CORRECT`, `CHEAT_TAC`, `new_axiom`, or `ASSUME`.
- The two experimental answers contain no `CHEAT_TAC`/`new_axiom`/`ASSUME`; they
  reference only `ARM_ACCSTEPS_TAC`, `ACCUMULATOR_*`, `DESUM`/`DECARRY`,
  `EQUAL_FROM_CONGRUENT_REAL`, `FLAG_FROM_CARRY_LT`, `REAL_INTEGER_TAC`, and the
  parsed statement's symbols.
- The calibration answer is a port of the genuine upstream proof; it is measured
  and labelled, never accepted.

## 6. Token coverage

| answer | `lcs_coverage` | class |
|---|---:|---|
| calibration (upstream text, p256 montmul unopt core) | 0.998438 | ported |
| one-shot two-phase attempt | (does not verify; not an answer) | — |

No new answer is `< 0.88`; there is no new answer at all.

## 7. Non-regression (185 `official_accepted` rows)

Re-emitted with the final debug binary under `.bench/xcii39/spent-union.json`
(same 60-id disclose union as XCII.38) and compared with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=185
audit_entries_matching_rows=185
missing_from_audit=0 []
emitted_and_compared=185
MATCH=181
MISMATCH=4
EMIT_FAILED=0
cap.sh: group=1832259 rc=1 sampled_group_peak_rss_kb=206204 max_process_vmhwm_kb=185504
```

(`rc=1` is the script's mismatch exit, not an emit failure.) The four mismatches
are exactly the permitted p25519 identities; each emitted hash equals
`answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`
(verified programmatically):

| task | emitted = `answer_sha256_previous` |
|---|---|
| `arm.bignum_add_p25519…` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519…` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519…` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519…` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

## 8. Gates

```
$ tools/cap.sh 12G -- cargo test --offline
passed=953 failed=0 ignored=6

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile … 
cap.sh: group=1830986 rc=0 sampled_group_peak_rss_kb=1314884 max_process_vmhwm_kb=506952
```

New unit tests: the three `object_selection_tests` above.

## 9. Solver invocations

Zero. No emitted or experimental tactic invokes `CSAT_TAC`/`CSAT_PROVE`/
`CSAT_REFUTE` or a `BRIDGE_*` solver entry point. External/SAT solver
invocations: **0**.

## 10. Remaining obstruction per target

| tasks | obstruction |
|---|---|
| `MONTMUL/MONTSQR …_UNOPT_CORE`, `…_UNOPT` (p256, p384; and p521's four) | Object selection is fixed (scalar `.o` decoded, 175 steps). The single-pass simulation reaches the raw identity; the two-phase equality `2^256*t = a*b + p*((2^128+1)*m0 + 2^128*m1)` is not closed by a one-shot accumulator reduction. Needs the staged sign-magnitude certificate and the column→word / partial-multiple map (§4, XCII.38 §5 step 1). |
| `AMONTMUL …_UNOPT_CORE`, `…_UNOPT` (p256, p384) | additionally refused by the classifier as `montgomery-karatsuba-almost-unregistered`; needs the congruence tail after the above. |
| `AMONTSQR …_UNOPT_CORE`, `…_UNOPT` (p256, p384) | fail earlier: the postcondition does not parse (`unrecognised postcondition equality shape`). A parser gap, independent of the arithmetic. |
| the 20 optimised tasks | not attempted this cycle (out of scope). |

## 11. Files

Changed (tracked):
- `src/tools/emit.rs` — `declared_exec_constant`, `quoted_after`,
  `defined_elf_for`, `sublist_parent`, `resolve_mc_in_texts`,
  `object_for_declared`; `build_arm` resolves the object from the problem's
  declaration (legacy search only when the corpus has no declaration metadata);
  three `object_selection_tests`.

Not touched: `research/axis-a/**`, `src/tools/shape.rs`, `src/tools/derive.rs`,
`src/episteme/**`, `src/native/**`, `Cargo.*`, `TODO.md`, `README.md`, existing
receipts, `tools/*.ml`, the evaluator, the setup, held-out manifests. `.bench/**`
is git-ignored; no object file or benchmark artefact is committed.

## 12. Reproduction

```sh
ROOT=/mnt/1tb_kingston/Tekmerion; cd $ROOT
tools/cap.sh 12G -- cargo build --offline --bin emit

# Step 0: the declaration drives the object.
./target/debug/emit --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT \
  --mode answer --out /tmp/x.answer --spent \
  --spent-manifest .bench/xcii39/spent-union.json
# -> ROUTE_REASON reason=montgomery-karatsuba-no-vector-product   (scalar .o; 175 steps)

# unit tests
tools/cap.sh 12G -- cargo test --offline object_selection

# one experimental task (work dir is git-ignored)
cd .bench
python3 s2n-bignum-bench/retrieve-problem.py retrieve \
  --outputdir xcii39/wd_arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT \
  --name arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT
# write the answer, then:
cd s2n-bignum-bench
../../tools/cap.sh --timeout 900 12G -- python3 combine-answer-and-setup.py \
  ../xcii39/wd_arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT 1
../../tools/cap.sh --timeout 600 12G -- bash run-answers.sh <eval-…> 1

# gates
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# non-regression
tools/cap.sh 12G -- python3 .bench/xcii39/nonregress.py
```

The token measurement uses the layout-insensitive detector in
`src/tools/provenance.rs` (`token_overlap` / `token_span`) against
`.bench/s2n-bignum/arm/proofs/bignum_montmul_p256.ml`.
