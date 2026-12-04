# XCII.70 — Typed proof-obligation IR; shift assembly lowered onto it (byte-identical); add/sub multi-exit lowering (mechanism, obstruction)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `89f9516`
  (`git --no-pager log --oneline -1` at start:
  `89f9516 (HEAD -> staging, origin/staging) XCII.69: real-kernel residual loop (T7.1/T7.3/T7.4/T7.5)`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 47 GB** (≥ 3× the
  12 G cap); project volume 179 G free. Every build, test, gate and run went through
  `tools/cap.sh 12G --`, one at a time.
- **Result (honest).**
  - **The typed IR exists** (`src/tools/proof_ir.rs`): all ten `ProofObligation`
    variants, each carrying data (phase, relation, boundary terms, memory region),
    plus the symbolic `Bound`/`PhaseSum`/`Relation` vocabulary and a checked
    `compose_phases`.
  - **The shift family is lowered onto it.** One `assemble_shift` mechanism takes
    the plan + the discovered relation + the obligation list and renders the
    tactic; `shl` and `shr` differ only in the relation and the direction-derived
    obligations. The four answers are **byte-identical** (`cmp`) to the accepted
    XCII.67 bytes, so the evaluator verdict is unchanged (`OK`).
  - **`emit.rs` shrinks by 1,414 lines overall** (22,844 → 21,430); the shift
    surface in `emit.rs` drops from 1,975 to 279 lines (discovery + dispatch). The
    renderers and the shared assembler live in `src/tools/shift_ir.rs` (1,900).
    The total shift-path source is +204 because the typed lowering is new; the raw
    numbers are in §3.
  - **Add/sub: the multi-exit lowering is built and checked, but no answer is
    emitted.** Each phase is a symbolic sum with symbolic bounds, the branch-path
    phases compose through a checked boundary (no boundary failure), and each
    stated exit becomes a `LoopExit` obligation. The multi-exit inductive-step
    body — the per-phase carry/borrow recurrence discharged over the symbolic
    bounds — is **not emitted**. All four non-Windows tasks refuse at that exact
    obligation; none is closed. **No add/sub answer hash exists.**
  - **Non-regression:** 249 accepted rows, `MATCH=243`, `MISMATCH=4` (the four
    p25519 identities, each `got` = its `answer_sha256_previous`), `EMIT_FAILED=2`
    (`madd` ×2). No shift row moved.

## 1. The IR (T7.7.1–T7.7.2)

`src/tools/proof_ir.rs`. The obligation enum (each variant carries structure, not
a preformatted string):

```rust
pub enum ProofObligation {
    Initialization { phase: Phase, establishes: Relation, region: MemoryRegion },
    InductiveStep { phase: Phase, invariant: Relation, index: Bound },
    LoopExit { exit_pc: String, phase: Phase, postcondition: Relation, padding: bool },
    CarryConservation { index: Bound, carry: String, weight: Weight },
    BorrowConservation { index: Bound, borrow: String, weight: Weight },
    RangePreservation { value: ValueRef, bound: Bound },
    ModularReduction { value: ValueRef, modulus: String },
    MemoryFrame { region: MemoryRegion, preserved: Relation },
    CrossLimbRecombination { low: ValueRef, high: ValueRef, shift: String, join: String },
    RelationalEquivalence { lhs: Relation, rhs: Relation, modulus: Option<String> },
}
```

Supporting data: `Phase` (Preamble/Main/Tail/Padding/Indexed), `Bound`
(`Zero`/`Var`/`Min`/`Sub`/`Add`/`Succ`, rendered symbolically), `Weight`
(`One`/`Pow64`/`Pow64Index`/`Exp`/`Underflow`), `ValueRef`
(`Limb`/`Carried`/`LowDigits`/`HighDigits`/`Memory`/`Const`), `Relation`
(`kind`, `terms`, `boundary`, `initial`), `PhaseSum { phase, index, lower, upper,
relation }`, and `MemoryRegion { base, length, stride }`. The lowering chain is
Machine Semantic IR (`shape::LoopPlan`/`derive::Step`) → Arithmetic Relation IR
(`Relation`/`LimbTerm`/`Bound`/`PhaseSum`) → Proof Obligation IR
(`ProofObligation`) → rendering. Purpose-built Rust; no MLIR dependency.

Unit tests (4, all green): `phase_sums_compose_when_bounds_are_contiguous`,
`phase_sums_reject_a_gapped_boundary`, `every_obligation_carries_a_tag_and_data`,
`bound_renders_symbolic_min_and_sub`.

## 2. The shared shift assembly (T7.7.3)

`src/tools/shift_ir.rs`. `ShiftInputs::collect` extracts the statement/argument
operands once (the ~40-line prologue the four old functions each repeated).
`build_shift_close` lowers the plan to a `proof_ir::Relation` and a
`Vec<ProofObligation>`: left shift → `AdditiveConservation` + `CarryConservation`
+ `ModularReduction`; right shift → `CrossLimbRecombination` + `ModularReduction`;
both carry `Initialization`, `InductiveStep`, `RangePreservation`, `MemoryFrame`,
`LoopExit`. It refuses if the relation was not discovered. `assemble_shift` is the
single entry; it builds the close and renders by `direction` × `arch`. The right
renderers refuse if the direction-derived `CrossLimbRecombination` obligation is
absent, so the obligation list is load-bearing, not decorative.

No path branches on a task name/routine/family/field constant: the only branches
are `direction` and `arch`, as before. `tests/ix89/structure_routing_contract.sh`
is green (`ROUTE_CONTRACT_OK`).

## 3. Line-count measurement (actual)

| item | before | after |
|---|---:|---:|
| `src/tools/emit.rs` (whole file) | 22,844 | 21,430 (**−1,414**) |
| shift surface in `emit.rs` (discovery + dispatch) | 1,975 | 279 (**−1,696**) |
| `src/tools/shift_ir.rs` (renderers + shared assembler) | — | 1,900 |
| `src/tools/proof_ir.rs` (typed vocabulary) | — | 606 |
| shift path total (`emit.rs` surface + `shift_ir.rs`) | 1,975 | 2,179 (+204) |

Reading: the duplicated prologue (4×) and the old `shr` dispatch block were
removed from the four functions; the typed lowering (relation + obligation
construction + the shared assembler, ~300 lines) is new, which is why the *total*
shift source is +204 while the `emit.rs` surface the review flagged is down 1,696.
The four proof bodies remain per-(direction, arch): they are different proofs
(ARM `word_or` disjoint vs x86 `subword` join; left vs right direction), so a
literal template merge would not be a reduction. The shared *mechanism* and the
amortised IR are the deliverable.

## 4. Byte-identical shift answers

Re-emitted with the refactored binary, compared with `cmp` against the pre-change
bytes, SHA-256 confirmed:

| task | answer SHA-256 | `cmp` |
|---|---|---|
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | identical |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | identical |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | `148a9c817a79605241bbeed93f8fdc43d7c760381e9e81377a498d9ffb058c90` | identical |
| `x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | `44e8c89d7e2f2133b29d93ae887de616c2fd8013b0baa720739981aedc937188` | identical |

These exact bytes were judged `OK` by the evaluator in XCII.65/XCII.67; since the
bytes are unchanged they were not re-judged. `cap.sh` lines (emit; rc=0):

```
arm shl  group=3623725 rc=0 sampled_group_peak_rss_kb=148308 max_process_vmhwm_kb=150868
x86 shl  group=3623784 rc=0 sampled_group_peak_rss_kb=146616 max_process_vmhwm_kb=186740
arm shr  group=3623845 rc=0 sampled_group_peak_rss_kb=151352 max_process_vmhwm_kb=153508
x86 shr  group=3623898 rc=0 sampled_group_peak_rss_kb=156176 max_process_vmhwm_kb=159096
```

## 5. The phase-sum representation with symbolic bounds (T7.6.1–T7.6.2)

`lower_arith_close` in `emit.rs`: each branch path (from
`residual::split_arith_paths`) becomes a `Vec<PhaseSum>`. The bounds come from the
plan's phase shapes and the statement's length variables `m`, `n`, `p` — never a
concrete per-phase index:

| phase shape | bound `[lower, upper)` |
|---|---|
| loads both `a`,`b` (principal) | `[0, MIN(m,n))` |
| loads `a` only (a-tail) | `[MIN(m,n), m)` |
| loads `b` only (b-tail) | `[MIN(m,n), n)` |
| loads neither (pad) | `[previous upper, p)` |

Each `PhaseSum.relation` carries the per-limb recurrence
`-z[j] + a[j] + b[j] + c[j] - B·c[j+1] = 0` (add) or the borrow analogue,
with `a`/`b`/`z` taken from the statement's own value identifiers.

## 6. Boundary composition (T7.6.2)

`proof_ir::compose_phases` checks, for each adjacent pair in a path, that
`outgoing_i == incoming_{i+1}` (structural `Bound` equality) and that the carried
boundary variable matches, then emits a `RelationalEquivalence` obligation. On a
gap it returns the `BoundaryMismatch` (phase, expected, found) and the emitter
refuses with `REFUSED at boundary: …`. For all four add/sub tasks the composition
succeeds (no boundary failure); the seam obligations are emitted.

## 7. The multi-exit obligations (T7.6.3)

Each exit in the statement's disjunctive PC set becomes a `LoopExit` obligation
with its own postcondition (`bignum_from_memory(z,p)` plus the `B^p·c_p` carry
return, or the borrow analogue), including the padding tail (`padding: true`).
Observed obligation counts:

| task | obligations | composition seams | exits |
|---|---:|---:|---|
| `arm.bignum_add` | 7 | 4 | `0x68`, `0xb8`, `0xdc pad` |
| `x86.bignum_add` | 7 | 4 | `0x5c`, `0x9e`, `0xb4` |
| `arm.bignum_sub` | 7 | 4 | `0x68`, `0xb8`, `0xd4` |
| `x86.bignum_sub` | 7 | 5 (3 paths) | `0x65`, `0xa5` |

## 8. Add/sub verdicts and the exact failing obligation

None closes. The refusal (identical shape for all four) is now an IR statement,
not a generic message. Verbatim, `arm.bignum_add`:

```
ROUTE_REASON reason=arith-obligations form=add count=7
  tags=["relational-equivalence","relational-equivalence","relational-equivalence",
        "relational-equivalence","loop-exit","loop-exit","loop-exit"]
  exits=[pc + 0x68; pc + 0xb8; pc + 0xdc pad]
REFUSED at close: "arm.bignum_add.BIGNUM_ADD_CORRECT" … lowered 7 proof obligation(s)
  … over 2 branch path(s) … - the phase sums and their boundary composition are
  built and checked, but the multi-exit inductive-step body (the per-phase
  carry/borrow recurrence discharged over the symbolic bounds) is not yet emitted;
  the first undispatched obligation is InductiveStep(main)…
```

**The exact failing obligation is `InductiveStep` over each path's phase sums**
(the per-phase body proof), followed by the three `LoopExit` postconditions it
would establish. Discharging it needs a body proof: the body
must show that the register-level `adcs`/`adc` (or `sbcs`/`sbc`) step preserves
the recurrence `-z[j] + a[j] + b[j] + c[j] - B·c[j+1] = 0` and threads the carry
flag as `B·bitval CF`; this is a word-level obligation already reachable by the
lowering catalogue (`VAL_WORD_LE`/`VAL_WORD_LT`, `VAL_WORD_MUL`), but it is not
indexed into a `*_STEPS_TAC` body for these slices. No answer SHA-256 exists.

### Trajectory (real-kernel loop, XCII.69 `residual_loop`)

```
./target/debug/residual_loop --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm \
  --source a --dest z --count k \
  --conjunct-names memory,frame,counter,highdigits --enable memory,counter \
  --out-dir .bench/xcii70/loop_add --max-iterations 2
rc=1
residual_loop: full emit failed: … ROUTE_REASON reason=arith-obligations … REFUSED at close
```

The loop stops **before any kernel attempt** because the full emit refuses; there
is no captured residual to refine, so no exit obligation can be iterated yet. This
is the XCII.67/XCII.69 blocker, now surfaced through the IR.

## 9. Provenance properties (per answer, stated separately)

No **new** answer was produced (the four shifts are byte-identical to the
previously accepted answers; add/sub produced none). For the shifts:

- **Emitted by the compiler:** yes — `emit --mode answer` / `emit_x86 --mode
  answer`; bytes equal the accepted XCII.65/XCII.67 answers.
- **What was consulted:** the decoded plan, the discovered shift relation, the
  lowering catalogue, and the statement's own lowdigits/highdigits expressions. No
  upstream proof body was read into the emitted answer; the human `bignum_add.ml`
  proof was consulted only to understand the Part-B target and is not emitted.
- **Transfer:** the shift renderers now share one `assemble_shift` + IR; add/sub
  reuse the same `proof_ir` vocabulary and the same `compose_phases` boundary
  check.
- **Foundational validity:** unchanged bytes; the previously accepted replay
  stands. A fresh replay in the genuine `stamp3` session is the next verification
  step (not run here).

## 10. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 2900 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=2
```

The four mismatches are exactly the p25519 identities, each `got` equal to its
`answer_sha256_previous` in `xcii25-dependency-closed-replay.json`:

| task | got (= previous) |
|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

`EMIT_FAILED=2` is `arm.bignum_madd` and `x86.bignum_madd` only.

## 11. Gates (actual)

```
tools/cap.sh 12G -- cargo test --offline
  rc=0; all suites ok (4 new proof_ir tests pass)
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile; rc=0
tools/cap.sh 12G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

## 12. Files and commit

- Added: `src/tools/proof_ir.rs` (typed IR), `src/tools/shift_ir.rs` (shared shift
  assembly + renderers), this receipt.
- Changed: `src/tools/mod.rs` (module wiring), `src/tools/emit.rs`
  (`ShiftInputs`/`assemble_shift` call, multi-phase lowering
  `arith_phase_operands`/`lower_arith_close`, helper visibility).
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii70/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.
- Commit on `staging`: `XCII.70: typed proof-obligation IR; shared shift assembly
  (byte-identical); add/sub multi-exit lowering`.

## 13. Next target

The multi-exit inductive-step body: discharge the `InductiveStep` obligation for
each phase sum (the `adcs`/`sbc` body recurrence over symbolic `j`) and the three
`LoopExit` postconditions. Then `madd` (two-word carry) and `cmul` (multi-exit +
two-word accumulator) reuse the same `PhaseSum`/`compose_phases`/`LoopExit`
lowering. The `_WINDOWS` variants remain out of scope: they need the
verification-region concept (the declared epilogue entry, XCII.67 §9), not an
offset patch.
