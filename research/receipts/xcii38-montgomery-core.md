# XCII.38 — ARM non-`alt` Montgomery: generating the core derivation

- **Date:** 2026-12-03
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `8f1e6c3`.
- **Objective:** close the 40 ARM non-`alt` Montgomery tasks (Groups 1–3) by
  **proving the core statement inside the emitted answer** instead of deriving
  it from the benchmark's `CHEAT_TAC` core, then deriving every wrapper; and
  require the route to be structural (`lcs_coverage < 0.88`).
- **Result: no task accepted. The block is obstructed at the mechanism, not at
  the statement.** A generated proof reaches the exact raw postcondition for
  both the optimised and the unoptimised objects (§4), but cannot close the
  Montgomery arithmetic from the decoded program under the stated constraints
  (§5). Three concrete emitter defects in this area were exposed and two were
  fixed (§3). Nothing is claimed as proved, so the integrity rule is met
  vacuously: no emitted answer cites any `_CORE_CORRECT` — and after the fixes
  none of the 40 targets emits an answer at all (`emitted=0 total=40`). Gates
  are green and non-regression is clean (§7, §8).

The instruction "report it rather than accepting it" is followed literally:
there is no new `official_accepted` row in this cycle.

## 1. Inventory (derived from `research/axis-a/coverage.csv`, read only)

Guard-safe ARM `montmul`/`montsqr` rows on `p256`, `p384`, `p521` that are not
`official_accepted`:

| group | curve | tasks |
|---|---|---:|
| 1 | p256 (`montmul`, `montsqr`) | 16 |
| 2 | p384 (`montmul`, `montsqr`) | 16 |
| 3 | p521 (`montmul`, `montsqr`) | 8 |
| **total** | | **40** |

Each curve contributes, per operation: `_UNOPT_CORE_CORRECT`,
`_UNOPT_CORRECT`, `_CORE_CORRECT`, `_CORRECT` for `MONTMUL`/`MONTSQR`, plus the
four `AMONT{U,S}QR` variants (p256/p384 only). No id containing `25519`,
`p256k1`, `secp256k1`, or `sm2` was read; the emitter's guard is unchanged and
still refuses them before object lookup. No `_alt` or x86 object was touched.

## 2. Why the core must be generated

`research/receipts/xcii18-montgomery-nonalt.md` §9 records the defect: the six
non-`alt` "closes" were `ARM_SUB_LIST_OF_MC_TAC … <OP>_CORE_CORRECT`, and the
benchmark `setup.ml` proves that core theorem with `CHEAT_TAC` *before* the
timed proof, so `axioms_before = axioms_after` cannot see it. The same is true
of the entire chain the optimised core depends on: in
`.bench/ml_files/arm/bignum_montmul_p256.ml` the unopt core (`:40754`), the
equivalence (`:41200+`), the optimised core (`:41263`) and the wrapper
(`:41285`) are all `CHEAT_TAC`; the genuine proofs live only in
`.bench/s2n-bignum/arm/proofs/bignum_montmul_p256.ml`. The current emitter
refuses the route (`montgomery-core-theorem-cheated`), so no answer is emitted.

Two facts from the genuine upstream proof fix the shape of any acceptable
answer:

- The genuine **unopt core** is a direct 430-line simulation of the 176-
  instruction schoolbook object (`bignum_montmul_p256_base.o`).
- The genuine **optimised core is not a simulation**: it is induced from the
  unopt core by a two-step **program equivalence**
  (`BIGNUM_MONTMUL_P256_CORE_EQUIV1`, `_EQUIV2`, `_EQUIV`; upstream
  `:1606`, `:1642`, `:1727`). Quoting that text is forbidden by the brief.

So an acceptable answer must either (a) simulate the optimised object directly,
or (b) prove the unopt core and then re-derive the optimised core without
quoting upstream text.

## 3. Emitter findings (two defects; one fixed)

### 3.1 The core statements did not parse (`pc2`) — **fixed**

The `_CORE_CORRECT` queries quantify the entry pointer as `pc2`:

```
`!z x y a b pc2.
    nonoverlapping (word pc2,LENGTH bignum_montmul_p256_core_mc) (z,8 * 4)
```

`parse_nonoverlapping_at` and `parse_nonoverlapping_result_first_at` hard-coded
the literal `pc`, so every core query failed with
`cannot find nonoverlapping shape in query` **before decoding**. The list form
(`parse_nonoverlapping_list_at`) already consumed the whole `pc2` identifier.
The fix adds `eat_pc_register` and uses it at both sites:

```rust
fn eat_pc_register(c: &mut Cursor<'_>) -> Option<()> {
    c.eat_lit("pc")?;
    while matches!(c.peek(), Some(b) if b.is_ascii_alphanumeric() || b == b'_') { c.bump(); }
    Some(())
}
```

Unit test: `a_core_statement_with_a_pc2_entry_pointer_parses` (passes). After
the fix the core tasks parse, decode to the correct Karatsuba plan, and are
still refused as cheated — the integrity guard is intact:

```
$ ./target/debug/emit --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT …
ROUTE_REASON reason=montgomery idiom=montgomery-karatsuba op=mul almost=false \
  product=1..103 reduction=104..155 correction=156..203 rotation=None..None selects=0 …
ROUTE_REASON reason=montgomery-core-theorem-cheated idiom=montgomery-karatsuba op=mul limbs=4
REFUSED by structure: … the non-`_alt` Karatsuba Montgomery route … (reason=montgomery-core-theorem-cheated)
```

### 3.2 The `_UNOPT` tasks resolve to the **optimised** object — **not fixed; recorded**

`object_for` builds `bignum_{op}_{family}.o` and searches every subdirectory.
The unoptimised object is
`arm/p256/unopt/bignum_montmul_p256_base.o` (176 instructions, scalar
`mul`/`umulh`/`adds`/`adcs`), so the `_base` name is never matched. The
optimised `arm/p256/bignum_montmul_p256.o` (205 instructions, SLOTHY schedule)
is the only match. Therefore the emitter decodes the **wrong object** for every
`_UNOPT_*` task:

```
$ ./target/debug/emit --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_UNOPT_CORE_CORRECT …
ROUTE_REASON reason=montgomery idiom=montgomery-karatsuba op=mul almost=false \
  product=1..103 reduction=104..155 correction=156..203 …     # the 205-step optimised plan
```

This contradicts the brief's warning that `*_UNOPT_*` is "a different OBJECT …
confirm by decoding", and must be fixed (resolve the `_mc` symbol named in the
statement to its defining `.o`) before any `_UNOPT` route can be sound. It does
not affect the 40-task verdict because no route emits.

### 3.3 Montgomery statements fell through to a product route — **fixed**

With the core statements parseable, the eight `AMONTMUL` non-`alt` tasks
(`p256`, `p384`) revealed a second, pre-existing routing defect: a
`NatAMontMul` statement whose decoded Karatsuba plan is refused
(`montgomery-karatsuba-almost-unregistered`) fell through the `Some(Ok(plan))`
guard and matched the *product* route (`karatsuba_mul`). The emitter then wrote
an answer whose final tactic was the literal string `montmul: unknown
operation` (379 759 bytes, exit 0). It cannot typecheck, so it is not a false
acceptance, but the emitter must refuse, not emit.

The fix makes the Montgomery branch handle the refused plan explicitly before
any product route is considered:

```rust
} else if let Some(mont_plan) = &mont {
    let plan = match mont_plan {
        Ok(plan) => plan,
        Err(reason) => return Err(EmitError::Other(format!(
            "REFUSED by structure: {task:?} ({op}) is a Montgomery statement whose \
             decoded plan has no sound close (reason={reason})"))),
    };
    …
```

After the fix all 40 targets exit non-zero and write no answer:

```
emitted=0 total=40
```

(No accepted answer is a refused Montgomery plan, so this does not change any
of the 185 `official_accepted` emissions — §8.)

## 4. What a generated proof *does* reach

Each experiment is a fresh single-task work dir, `retrieve-problem.py`, a
hand-written tactic (`--mode answer` cannot yet emit one), then
`combine-answer-and-setup.py <dir> 1` and
`tools/cap.sh --timeout 600 12G -- bash run-answers.sh <evaldir> 1`. Every run
is one task, `-j1`, capped. `free -g` before the suite: **83 GB available**;
peak group RSS ≈ 1.1 GB, far below 12 G. `cap.sh` rc=0 on every run.

### 4.1 Optimised object (`bignum_montmul_p256_core_mc`, 204 instructions)

A single pass `ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_P256_CORE_EXEC <arith> (1--204)`
executes all 204 instructions (the log steps `s1 … s204`). After
`ENSURES_FINAL_STATE_TAC` the goal is the postcondition conjoined with the
frame; the frame is discharged by expanding the SIMD list and applying the
monotone rule:

```
CONJ_TAC THENL [ALL_TAC; REWRITE_TAC[MODIFIABLE_SIMD_REGS] THEN MONOTONE_MAYCHANGE_TAC]
```

(`MONOTONE_MAYCHANGE_TAC` alone fails because `MODIFIABLE_SIMD_REGS` is a
symbolic list not matched by the component subsumption; the `_alt` objects never
hit this because they write no SIMD register.)

The reduced goal (verbatim):

```
val (read (memory :> bytes64 z) s204) +
2 EXP 64 * val (read (memory :> bytes64 (word_add z (word 8))) s204) +
2 EXP 128 * val (read (memory :> bytes64 (word_add z (word 16))) s204) +
2 EXP 192 * val (read (memory :> bytes64 (word_add z (word 24))) s204) =
(inverse_mod p_256 (2 EXP 256) * a * b) MOD p_256
```

This is the raw accumulator postcondition the brief describes. **It cannot be
closed from the decoded program.** The product is computed in SIMD lanes
(`mul v16.4s`, `uaddlp`, `umlal`, `xtn`, `uzp1/uzp2`, `shl`) and moved into
scalar registers by `mov xN, vK.d[j]`; `ACCUMULATE_ARITH_TAC` tracks scalar
`val` relations only, so no accumulator fact links `a`/`b` to the stored words.
The scalar-Karatsuba relation does not exist in this object at all.

### 4.2 Unoptimised object (`bignum_montmul_p256_unopt_core_mc`, 175 instructions)

The same single-pass simulation reduces the goal to an exact identity in the
final correction's sums (verbatim):

```
val sum_s166 + 2 EXP 64 * val sum_s169 + 2 EXP 128 * val sum_s170 +
2 EXP 192 * val sum_s173 = (inverse_mod p_256 (2 EXP 256) * a * b) MOD p_256
```

The accumulator facts *do* connect these sums to the scalar product. The
attempt to derive the Montgomery congruence directly,

```
SUBGOAL_THEN `(2 EXP 256 * t == a * b) (mod p_256)` …
  ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DECARRY_RULE) …
  REAL_INTEGER_TAC
```

**fails** (`PROFILE … FAIL`, no residual printed). The reason is structural: the
correction overwrites the pre-reduction 5-word value `t` and its borrow carry,
so the single pass cannot state `t < 2*p` and `2^256 * t ≡ a*b`; those need the
reduction boundary preserved.

## 5. The remaining obstruction (why the route cannot be generated yet)

The missing component is a **Montgomery-reduction certificate driver** between
the product block and the correction block:

1. simulate `1..reduction_last`; name the 5-word `t` and the borrow carry from
   the accumulator facts at that boundary;
2. prove `t < 2*p` (`FLAG_FROM_CARRY_LT`) and `2^256 * t ≡ a*b (mod p)`
   (`DECARRY_RULE`, `REAL_INTEGER_TAC`);
3. simulate `correction_first..last`; prove `stored = t MOD p`
   (`EQUAL_FROM_CONGRUENT_MOD_MOD`, `MOD_CASES`);
4. combine with `INVERSE_MOD_RMUL_EQ`.

`shape::MontPlan` already exposes the three boundaries, but step 1 needs the
sum/carry names at the boundary and step 3 needs the correction's operand map —
both are the same column→word / reduction-interface data that
`xcii17-montgomery.md` §10 and `xcii18-montgomery-nonalt.md` §9 record as
missing. The almost-Montgomery (`AMONT*`) tails need a congruence variant of
step 3–4.

The optimised object needs a second component on top: a **SIMD Karatsuba
certificate** relating the lane partial products to `a*b`. Upstream avoids it
by equivalence, which is text we may not quote. Neither component exists in the
repository.

## 6. Provenance of the working routes (why they are not acceptable)

The only Montgomery routes that currently emit are ports. Measured with the
XCII.37 layout-insensitive detector (`research/receipts/xcii37-token-table.csv`):

| answer | `token_lcs` | `lcs_coverage` |
|---|---:|---:|
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | 361 | 1.000000 |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | 643 | 0.998447 |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | 1318 | 0.996221 |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | 356 | 1.000000 |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | 603 | 0.998344 |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | 1454 | 0.996573 |
| all six ARM `_alt` rows | — | 1.000000 |

Every one is ≥ 0.96, i.e. ≥ 0.88: they are ports, not structural arguments.
Under the brief's rule this is a defect of the mechanism, and is reported here
rather than accepted. There is **no** new answer whose `lcs_coverage` was
measured, because no new answer was emitted.

## 7. Gates

```
$ tools/cap.sh 12G -- cargo test --offline
passed=950 failed=0 ignored=6

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile … 
cap.sh: group=1767900 rc=0 sampled_group_peak_rss_kb=1467064 max_process_vmhwm_kb=525236
```

New unit test: `tools::emit::mul_slice_grammar_tests::a_core_statement_with_a_pc2_entry_pointer_parses … ok`.

## 8. Non-regression (185 `official_accepted` rows)

Re-emitted with the final debug binary under the disclosed spent union
(`.bench/xcii38/spent-union.json`, 60 ids) and compared with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=185
audit_entries_matching_rows=185
missing_from_audit=0 []
emitted_and_compared=185
MATCH=181
MISMATCH=4
EMIT_FAILED=0
cap.sh: group=1768603 rc=1 …        # rc=1 is the script's mismatch exit, not an emit failure
```

The four mismatches are exactly the permitted identities, and each emitted hash
equals `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json`:

| task | emitted (`got`) = `answer_sha256_previous` |
|---|---|
| `arm.bignum_add_p25519…` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519…` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519…` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519…` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

## 9. Solver invocations

Zero. None of the experimental tactics contains `CSAT_TAC`/`CSAT_PROVE`/
`CSAT_REFUTE` or a `BRIDGE_*` entry point; the hand-written bodies use only
`ARM_ACCSTEPS_TAC`, `MONOTONE_MAYCHANGE_TAC`, `BIGNUM_EXPAND_CONV`,
`ACCUMULATOR_*`, `DESUM`/`DECARRY`, `REAL_INTEGER_TAC`. No answer was emitted,
so no answer inline was produced either. External/SAT solver invocations: **0**.

## 10. Remaining obstruction per task

| tasks | obstruction |
|---|---|
| `_UNOPT_CORE_CORRECT`, `_UNOPT_CORRECT` (all 6 objects) | single-pass simulation reaches the raw identity but the correction overwrites `t`; needs the reduction-boundary certificate driver (§5 steps 1–4). Also the object must first be resolved correctly (§3.2). |
| `_CORE_CORRECT`, `_CORRECT` (all 6 objects) | additionally needs the SIMD Karatsuba certificate; the genuine upstream route is an equivalence we may not quote. |
| `AMONT*` (p256, p384) | needs the congruence variant of the correction/close after the above. |
| p521 (all 8) | the fold/rotate correction differs again (`orr #0xfffffffffffffe00`, `and #0x1ff`, 55-bit `extr/lsr`); same drivers plus the 521 fold. Not attempted — it would not change the blocked verdict. |

## 11. Files

Changed (tracked):
- `src/tools/emit.rs` — `eat_pc_register`; `parse_nonoverlapping_at` and
  `parse_nonoverlapping_result_first_at` accept `pc2`; the Montgomery branch
  refuses a recognised-but-refused plan instead of falling through to a product
  route; one unit test.
- `research/receipts/xcii38-montgomery-core.md` (this file).

Not touched: `research/axis-a/**` (the orchestrator lands the ledger),
`src/tools/shape.rs`, `src/tools/derive.rs`, `src/episteme/**`, `src/native/**`,
`Cargo.*`, `TODO.md`, `README.md`, existing receipts, any `tools/*.ml`, the
evaluator, the setup, held-out manifests, and `.bench/**` (git-ignored; no
object file or benchmark artefact is committed).

## 12. Reproduction

```sh
ROOT=/mnt/1tb_kingston/Tekmerion; cd $ROOT
tools/cap.sh 12G -- cargo build --offline --bin emit
# parser + route record + refusal
./target/debug/emit --task arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORE_CORRECT \
  --mode answer --out /tmp/x.answer --spent \
  --spent-manifest .bench/xcii38/spent-union.json
# every one of the 40 targets must refuse and write no answer
for t in $(python3 - <<'PY'
import csv
for r in csv.reader(open('research/axis-a/coverage.csv')):
    if len(r)>=5 and r[1]=='arm' and r[2] in ('montmul','montsqr') \
       and r[3] in ('p256','p384','p521') and r[4]!='official_accepted': print(r[0])
PY
); do ./target/debug/emit --task "$t" --mode answer --out /tmp/z.answer \
  --spent --spent-manifest .bench/xcii38/spent-union.json; done   # all non-zero
# gates
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# non-regression
python3 .bench/xcii38/nonregress.py
```

The experiment work dirs (`.bench/xcii38/exp1`, `exp2`, `exp_alt`) and every
`eval-*` directory are git-ignored and not committed. They are reproducible
from §4: each is `retrieve-problem.py`, the hand-written `answer.txt` shown
there, `combine-answer-and-setup.py`, and one capped `run-answers.sh` run.
