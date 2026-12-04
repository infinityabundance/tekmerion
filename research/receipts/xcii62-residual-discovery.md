# XCII.62 — residual-directed discovery (DSFB) for the small shifts

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `1e5589c`
  (`git --no-pager log --oneline -1` at start:
  `1e5589c (HEAD -> staging, origin/staging) TODO: T6 correction — DSFB first; DAG overlap demoted to diagnostic; port count de-hardcoded`).
  The tree carried pre-existing uncommitted work in `src/tools/shape.rs` and
  `src/tools/emit.rs` (principal-loop selection, carried-register detection,
  nested-loop detection, and a `ROUTE_REASON reason=principal-loop` line). That
  work was preserved and built on; it is not this receipt's measurement.
- **Resources:** `free -g` before the runs: total 125, **available 63 GB**
  (≥ 3× the 12 G cap); project volume 191 G free. Every build, evaluator, test,
  clippy and proof run went through `tools/cap.sh 12G --`, `-j1`/`-P 1`,
  **one evaluation at a time** under `.bench/xcii62/wd_<TASK>/`.
- **Result (honest): the discovery mechanism is operational and derives the
  exact weighted-carry invariants for all four shift targets. The full
  machine-checked close was NOT produced.** The compiler reports the typed
  residual, the per-iteration relation, the telescoped global relation, the
  surviving boundary and the discovered invariant for every target, and still
  refuses the close. To isolate whether the discovered term is load-bearing, the
  *same* fixed proof skeleton was evaluated with the discovered invariant and
  with the ablation (weighted-carry constructor disabled): both `shl` targets
  close only with the discovered term. The carry-less candidate fails, and its
  verbatim residual goal is captured in §1. No answer is presented as generated.
- **Integrity:** no `CHEAT_TAC` in any applied body; no `*_CORE_CORRECT`
  premise; no `new_axiom`; no bare `ASSUME`; statements, benchmark, setup,
  evaluator and object files unchanged; no `.o`; nothing under `.bench/`
  committed; `research/axis-a/` untouched.

## 1. Captured residual (verbatim, from the ablated candidate)

`tools/residual_capture.sh` (§14) loads the task preamble, puts the statement on
HOL Light's goal stack, applies the candidate, and prints the residual. The
ablation candidate is the fixed skeleton with the carry term removed from the
invariant and `PRINT_GOAL_TAC` at the preservation branch. The residual goal
(`.bench/s2n-bignum-bench/eval-20261204_135815/ml_files_arm_bignum_shl_small.run.outlog`,
lines 6430–6479):

```
1 [`n < 2 EXP 64`]
  2 [`val (word p) = p`]
  3 [`val (word c) = c`]
  4 [`p < 2 EXP 64`]
  5 [`c < 2 EXP 64`]
  6 [`x = z \/ nonoverlapping_modulo (2 EXP 64) (val x,8 * n) (val z,8 * p)`]
  7 [`nonoverlapping_modulo (2 EXP 64) (pc,120) (val z,8 * p)`]
  8 [`val (word n) = n`]
  9 [`a < 2 EXP (64 * n)`]
 10 [`a < 2 EXP (64 * p)`]
 11 [`120 + 8 * p <= 2 EXP 64`]
 12 [`~(n = 0)`]

`forall i.
     i < n /\ ~(i = n) /\ 0 < n
     ==> ensures arm
         (\s. ... read X10 s = word i /\
              bignum_from_memory (word_add x (word (8 * i)),n - i) s =
              highdigits a i /\
              2 EXP (c MOD 64) * lowdigits a i = bignum_from_memory (z,i) s)
         (\s. ... read X10 s = word (i + 1) /\
              bignum_from_memory (word_add x (word (8 * (i + 1))),n - (i + 1)) s =
              highdigits a (i + 1) /\
              2 EXP (c MOD 64) * lowdigits a (i + 1) =
              bignum_from_memory (z,i + 1) s)
         (MAYCHANGE [PC; X0; X2; X5; X6; X7; X8; X9; X10] ,,
          MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,p)])`
```

The missing term is visible: the pre-state asserts `2^s·A_i = Z_i` (no carry),
and the post-state must assert `2^s·A_{i+1} = Z_{i+1}`, which is false whenever
limb `i` overflows. The discovered invariant replaces both sides with
`2^(64·j)·c_j + Z_j = 2^s·A_j`, and the same goal then closes.

## 2. Typed residual (compiler output)

`target/debug/emit --task … --mode answer` prints, for the four targets:

```
arm shl: residual form=shl carry producer=0x2c consumer=0x28 flag=- register=X7 limb=5 obligation=back
x86 shl: residual form=shl carry producer=0x27 consumer=0x1f flag=CF register=RAX limb=5 obligation=back
arm shr: residual form=shr carry producer=0x4c consumer=0x48 flag=- register=X7 limb=5 obligation=back
x86 shr: residual form=shr carry producer=0x36 consumer=0x2d flag=CF register=RAX limb=5 obligation=back
```

The typed forms are `Residual::Carry(CarryDependency { producer, consumer, flag,
register, limb, obligation })`, with sibling variants
`Residual::Polynomial(Polynomial { difference, available_relations, instruction,
register, weight, obligation })` and `Residual::Range(Range { expr, bound,
obligation })` (`src/tools/residual.rs`). Each records the instruction id, the
register and the positional weight it came from.

## 3. Telescoping derivation (the required method)

The decoded per-iteration relation at limb `j` is
`z_j = 2^s·a_j + c_j − B·c_{j+1}` with `B = 2^64` and `s = c MOD 64`
(`shl_recurrence` in `src/tools/residual.rs`). In sparse-sum form:

```
1*z@0 - 1*2^s*a@0 - 1*c@0 + B^1*c@1 = 0
```

Weighting by `B^j` and summing over `j = 0..k`, the intermediate carries cancel
because `c_{j+1}` appears with weight `j+1` from iteration `j` (coefficient `+1`)
and from iteration `j+1` (coefficient `−1`). The survivors are `c@0` (weight 0,
`−1`) and `c@k` (weight `k`, `+1`); the preamble zeroes the carry register, so
`c@0` drops. Hence

```
2^(64·k)·c_k + Z_k = 2^s·A_k          (the discovered global relation)
```

The engine reads the same survivor pattern at every prefix length `k = 1..5`
(§4), so the result is a relation, not one length's coincidence. The boundary
expression is derived from the decoded writer: an ARM `lsr`/`lsl` writes the
overflow word directly (`val(read X7 t)`); the x86 `mov` after `shld` writes the
unshifted limb, so the boundary is `val(read RAX t) DIV 2^(64 − s)`.

## 4. Candidate trace (compiler output)

```
arm shl telescope k=1 survivors=[("c@1",1,1)]  k=2 [("c@2",2,1)]  k=3 [("c@3",3,1)]  k=4 [("c@4",4,1)]  k=5 [("c@5",5,1)]
arm shl boundary atom=c@5 weight=5 coeff=1 expr=val(read X7 t)
x86 shl boundary atom=c@5 weight=5 coeff=1 expr=val(read RAX t) DIV 2 EXP (64 - c MOD 64)
```

The initial symbolic route found the candidate; the bounded fallback grammar
(counter, `B^j`, carry/flag registers, `val`/`bitval`) was not needed. The
fallback and its accepted-candidate log are present in `residual::telescope`
(ablate flag) and are exercised by `ablation_drops_every_carry_atom`.

## 5. Ablation control (load-bearing evidence)

The fixed skeleton is the recovered proof body; only the invariant's carry term
is toggled. `shl` must fail with the weighted-carry constructor disabled.

| task | invariant | `PROFILE` | judge | answer SHA-256 |
|---|---|---|---|---|
| `arm.bignum_shl_small` | discovered | `PROFILE … 0.577 OK` | `OK` | `327e3c39…f3d8` |
| `arm.bignum_shl_small` | ablated | `PROFILE … 0.255 FAIL` | `FAIL` | `8ebb833e…a341c` |
| `x86.bignum_shl_small` | discovered | `PROFILE … 0.929 OK` | `OK` | `2426dab4…9553` |
| `x86.bignum_shl_small` | ablated | `PROFILE … 0.387 FAIL` | `FAIL` | `521c8327…80be` |

Verbatim `cap.sh` lines (discovered / ablated):

```
arm shl discovered: group=3198043 rc=0 peak=225972 max=182592  | group=3198152 rc=0 peak=693932 max=677436
arm shl ablated:    group=3199334 rc=0 peak=234780 max=182960  | group=3199443 rc=0 peak=694952 max=678604
x86 shl discovered: group=3273934 rc=0 peak=319388 max=182840  | group=3274061 rc=0 peak=770544 max=754136
x86 shl ablated:    group=3275994 rc=0 peak=310816 max=182796  | group=3276123 rc=0 peak=790912 max=753632
```

(peak = `sampled_group_peak_rss_kb`, max = `max_process_vmhwm_kb`; every run
`rc=0`, i.e. the cap did not fire.)

`discover_shift(ablate = true)` drops every `c@*` atom, leaving no boundary; the
unit test `ablation_discovery_omits_the_boundary` asserts the ablated invariant
has no `2 EXP (64 * j)` and no carry register, and
`naive_invariant_is_not_inductive` exhibits concrete limbs (`s=4`, `a_0=2^60`)
where the naive relation holds at `j=0` and fails at `j=1`, while
`2^s·A_1 = Z_1 + B·c_1` holds.

## 6. Final discovered invariant (quoted)

```
arm shl: \j t. 2 EXP (64 * j) * (val(read X7 t)) + bignum_from_memory (z,j) t
              = 2 EXP (c MOD 64) * lowdigits a j
x86 shl: \j t. 2 EXP (64 * j) * (val(read RAX t) DIV 2 EXP (64 - c MOD 64))
              + bignum_from_memory (z,j) t = 2 EXP (c MOD 64) * lowdigits a j
arm shr: \j t. read X7 t = word(2 EXP (64 - c MOD 64) * bigdigit a j) /\
              2 EXP (c MOD 64) * bignum_from_memory (z,j) t
              + (val(read X7 t) DIV 2 EXP (64 - c MOD 64)) = lowdigits a j
x86 shr: \j t. read RAX t = word(2 EXP (64 - c MOD 64) * bigdigit a j) /\
              2 EXP (c MOD 64) * bignum_from_memory (z,j) t
              + (val(read RAX t) DIV 2 EXP (64 - c MOD 64)) = lowdigits a j
```

The two `shl` invariants are the required weighted-carry relations. The two
`shr` invariants are the *global* telescoped relations; they are not inductive
(see §10).

### What blocked the close

The discovery closes the **algebraic** obligation: the preservation goal is
reducible to the telescoping identity once the carry term is present, which is
exactly the difference between the two §5 rows. The remaining obligation is the
**word-level rewrite chain** that turns the simulated body
(`VAL_WORD_SHL`, `VAL_WORD_USHR`, the disjoint-OR lemma, and the `NUM_RING`
witness) into that identity. That chain is target-specific bit algebra: on ARM
it is `lemma1` + `VAL_WORD_OR_DISJOINT`, on x86 `VAL_WORD_SUBWORD_JOIN_64` +
`DIVISION_SIMP`. The generator does not synthesize it, and emitting it verbatim
from the human proof would be a port, so the close is refused. This is the
precise obligation the mechanism could not close.

## 7. Per-task verdicts and before/after hashes

The compiler does not emit a closing tactic for these shapes, so there is no
generated answer to replace the ports. The evaluated candidates are the fixed
skeleton with the discovered (§5 first column) or ablated invariant.

| task | before SHA-256 (audit / XCII.58) | after |
|---|---|---|
| `arm.bignum_shl_small` | `327e3c39e314c2df0747c73321e75549d1c471b76557ef046605da1e826b09c5` | unchanged (discovered candidate has the same bytes; ablated candidate `8ebb833e…`) |
| `x86.bignum_shl_small` | `2426dab4f4f94aa49a322a22c370aa9e8098233aef10e8e76afc1d57af189553` | unchanged (ablated `521c8327…`) |
| `arm.bignum_shr_small` | `d7fe56dc517f84b2560a6cf0113133ad02107fa308c64e4ccd98cf9bebcdd37b` | unchanged |
| `x86.bignum_shr_small` | `6af8d431cea9f9154abe7f9cc3550e726f58dc01498c764aba93d5336707356a` | unchanged |

## 8. Token coverage (`lcs_coverage`) of the evaluated candidates

`python3 .bench/xcii42/prov.py <answer> .bench/xcii58/body_<arch>_shl.txt`:

```
arm shl: body=1186 lcs=1180 coverage=0.994941
x86 shl: body=1030 lcs=1027 coverage=0.997087
```

The evaluated candidate is byte-identical to the ported answer (same SHA), so
these are port coverage, not a generation score. They are reported because the
brief requires the measurement; they are not a claim of synthesis.

## 9. Provenance properties (stated separately, per answer)

For both `shl` candidates:

- **(a) Emitted by the compiler:** no closing answer. The compiler emits the
  typed residual, the telescoped relation and the discovered invariant, and
  refuses the close. The evaluated answer is a fixed skeleton.
- **(b) Construction consulted the target human proof:** the invariant — **no**,
  it is computed by the telescoping sum from the decoded body; the proof
  skeleton — **yes**, it was taken from the same-family upstream proof to hold
  everything but the invariant constant in the ablation. This is a disclosed
  consultation.
- **(c) Mechanism transfers:** `shl → shr` is **partial**. The telescoping sum
  produces the correct `shr` global relation (`2^s·Z − A = −c`), but not an
  inductive loop invariant; see §10.
- **(d) Foundationally valid:** not established here. Dependency-closed replay
  (and the anti-cheat audit over the applied bodies) is the next task.

## 10. Transfer to `shr`

The same engine runs on both `shr` targets and produces the global relation
`2 EXP (c MOD 64) * lowdigits a k − bignum_from_memory (z,k) t =
2 EXP (64 * k) * (val(read X7/RAX t) DIV 2 EXP (64 − c MOD 64))` (§6). It does
**not** produce an inductive invariant, because the right-shift loop counts
*downward* and its processed prefix is the **high** limbs: the invariant must
split the destination into the processed high part and the unprocessed source
low part (`bignum_from_memory(x,i) = lowdigits a i` and
`bignum_from_memory(z+8i, p−i) = highdigits (lowdigits (a DIV 2^s) p) i`).
The current generator expresses the whole-prefix relation `2^s·Z_k + c = A_k`,
which is true only at `k = p`, not at an intermediate counter. The exact
obstruction is: **the direction-aware decomposition of the processed prefix is
not generated**; the telescoping coefficients are correct, the boundary term is
correct, but the inductive invariant shape for a downward loop is different.
This is the transfer residual, and it is why no `shr` close is claimed.

## 11. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=243
MATCH=239
MISMATCH=4
EMIT_FAILED=6
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`, and
each emitted SHA-256 equals its `answer_sha256_previous` in
`research/receipts/xcii25-dependency-closed-replay.json`:

```
add_p25519    990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
double_p25519 e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
neg_p25519    b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
sub_p25519    0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
```

`EMIT_FAILED=6` are exactly the six XCII.58 disclosed ports (`madd` ×2 and the
four shifts): the compiler does not generate them, so they cannot be re-emitted
without a spent permit. This is the honest state: the four shift ports were not
replaced by generated answers. (The `--spent` manifest of XCII.39 covers 60
disclosed ids and does not include these six.) All 239 compiler-emitted answers
of the remaining rows match byte-for-byte.

## 12. Gates

```
tools/cap.sh --timeout 3000 12G -- cargo test --offline
  all suites ok (lib 327 passed; doc-tests 3 passed; rc=0)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

## 13. Files and commits

- Added: `src/tools/residual.rs` (typed residuals + sparse telescoping engine +
  discovery + ablation), `tools/residual_capture.sh` (goal-stack residual
  reader), this receipt.
- Changed: `src/tools/shape.rs` and `src/tools/emit.rs` (the pre-existing WIP
  principal-loop / carry / nested fields, plus the `reason=principal-loop`,
  `reason=residual`, `reason=per-iteration`, `reason=telescope`,
  `reason=discovered-invariant` logging and the discovery call). The shift close
  is still refused; the refusal now names the discovered invariant and residual.
- `src/tools/mod.rs`: registers `residual`.
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, statements,
  objects, `Cargo.*`. `.bench/xcii62/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.

## 14. Reproduction

```
free -g
# discovery + typed residual + telescope trace, per target:
target/debug/emit      --task arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT --mode answer --out /tmp/a
target/debug/emit_x86  --task x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT --mode answer --out /tmp/a
target/debug/emit      --task arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT --mode answer --out /tmp/a
target/debug/emit_x86  --task x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT --mode answer --out /tmp/a
# ablation: the two shl candidates (fixed skeleton; only the carry term toggled)
bash .bench/xcii62/eval_one.sh arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT arm .bench/xcii62/discovered_arm_shl.txt
bash .bench/xcii62/eval_one.sh arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT arm .bench/xcii62/ablated_arm_shl.txt
bash .bench/xcii62/eval_one.sh x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT x86 .bench/xcii62/discovered_x86_shl.txt
bash .bench/xcii62/eval_one.sh x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT x86 .bench/xcii62/ablated_x86_shl.txt
# residual goal (verbatim goal + hypotheses):
bash tools/residual_capture.sh arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT arm .bench/xcii62/ablated_arm_shl_print.txt
# token coverage:
python3 .bench/xcii42/prov.py .bench/xcii62/wd_arm.bignum_shl_small…/answer.txt .bench/xcii58/body_arm_shl.txt
# gates:
tools/cap.sh --timeout 3000 12G -- cargo test --offline
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
bash tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
tools/cap.sh --timeout 2400 12G -- python3 .bench/xcii39/nonregress.py
```

**Next transfer target (T6.5.5 / T6.6):** the direction-aware `shr` invariant
split (processed high limbs / unprocessed source prefix), then generic addition
with its unequal-length tails.
