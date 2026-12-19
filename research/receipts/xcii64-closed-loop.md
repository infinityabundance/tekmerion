# XCII.64 — residual feedback loop, direction-aware extraction, and word-level lowering

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `6db97bd`
  (`git --no-pager log --oneline -1` at start:
  `6db97bd (HEAD -> staging, origin/staging) XCII.62: residual-directed discovery ...`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 64 GB**
  (≥ 3× the 12 G cap); project volume 188 G free. Every build, test, clippy,
  sweep and HOL run went through `tools/cap.sh 12G --`, `-j1`, one at a time.
- **Result (honest).** Defects A–E are fixed and each has a test. The
  word-level lowering synthesiser is implemented, is exercised on all four
  targets, and its empty-index control refuses the close. **No generated
  closing answer was produced for any of the four tasks.** The structural close
  for the shift families is still not registered in `emit`; `build_short` still
  refuses at close with the discovered invariant named. The four target
  answers remain the XCII.58 ports (hashes unchanged), so the primary acceptance
  criterion — `shl` generated-and-accepted — is **not met**. This receipt
  records the mechanism and the exact remaining obligation rather than
  relabelling the port.

## 1. Defects A–E: fixes and their tests

All fixes are in `src/tools/residual.rs` (plus `src/tools/closed_loop.rs`,
`src/tools/lowering.rs`, the call site in `src/tools/emit.rs`).

### A. The recurrence is now derived, not supplied

`shl_recurrence` is no longer used by discovery. `extract_body` symbolises every
instruction in the decoded principal-loop body (`symbolise_body`, a small
register-transfer interpreter over `Step`), reads out one equation per value
instruction, and builds the per-iteration relation from the instruction
semantics: the load names the limb, `lsl`/`lsr`/`shld`/`shrd` split low/high,
`orr` is addition under a disjointness hypothesis, `and`/`csetm` is the mask
guard. `discover_shift` calls `extract_body(input.body, ...)` and telescopes
`BodyModel::recurrence`.

Tests (all pass, `cargo test --offline --lib tools::residual`):

- `extractor_reproduces_arm_shl_recurrence` — from the ARM body
  (`ldr x9; lsl x6; orr x6,x6,x7; lsr x7; str`) the extractor's terms equal
  `shl_recurrence(j, true)` for `j = 0..3`; the equations mention `a@j`,
  `DIV 2^(64-s)` and `OR`.
- `extractor_reproduces_x86_shl_recurrence` — from the x86 body
  (`mov r10,[..]; mov r8,r10; shld r10,rax,cl; mov [..],r10; mov rax,r8`)
  the carry atoms are `c@j DIV 2 EXP (64 - s)` (the raw carried register's high
  part), not `c@j`.
- `masking_step_adds_the_mask_guard` — adding `and x7,x7,x8` produces a
  `bitval` guard and one extra read-out equation (`mask*…`), i.e. the extra
  masking term.

### B. The feedback loop is closed (mechanism) and bounded

`src/tools/closed_loop.rs` implements attempt → capture-verbatim-residual →
refine → retry, bounded (`max_iterations`, normally 3). Each attempt records
iteration, candidate, verbatim residual and outcome in a `Trajectory`;
`residual_driven` is true only when a captured residual produced the final
candidate. `residual::refine_from_residual` is the bridge that feeds the
residual into `discover_shift`.

Tests:

- `tools::closed_loop::tests::iteration_one_fails_and_two_closes` — iteration 1
  fails with a residual, iteration 2 closes, `residual_driven = true`.
- `tools::residual::tests::closed_loop_refines_from_a_captured_residual` — the
  refine closure calls `refine_from_residual`; iteration 1 (naive) fails with a
  destination/limb residual, iteration 2 (carry) closes. The trajectory is
  recorded in `research/fixtures/xcii64/trajectory_arm_shl.md`.
- `the_loop_is_bounded`, `first_attempt_close_is_not_residual_driven`,
  `no_refinement_stops_the_loop`.

This proves the loop wiring. It does **not** claim a kernel close: the `Prover`
in the unit tests is a fake. The real kernel evidence is the two-candidate run
in XCII.62 (§1 of that receipt): ablated FAIL → discovered OK, with the
discovered candidate being a fixed skeleton, not generated.

### C. Nonzero initial carry is rendered

The formatter now reads whether a weight-0 boundary survived (`has_initial`)
and emits it: left shift renders `Z_j + B^j·c_j = 2^s·A_j + c_0`; right shift
renders `2^s·Z_j + r_0 = A_j + B^j·r_j`. `initial` is chosen from the sum, not
from the preamble flag.

Test `nonzero_initial_carry_is_rendered`: with `carry_in_zero = false` the
left-shift invariant contains `+ c_0` and the relation contains `- c_0`; the
`j = 0, c_0 = 1` counterexample is checked numerically (`0 + 1 = 0 + 1`, and the
naive `0 + 1 = 0` is rejected).

### D. Right shift has its own recurrence and its own processed region

`ShiftDirection` and `BodyModel` are direction-aware. The right shift's
recurrence is `2^s·z_j − a_j + r_j − B·r_(j+1) = 0` — a propagated
**remainder/underflow**, not the left shift's overflow carry. The processed
region is the **high** limbs (counter descending), the input truncation is the
top-limb remainder `r_0`, and the output truncation is the returned remainder.
`CarryForm` distinguishes `Direct` (ARM `lsr`), `HighPart` (x86 `shld` raw
limb), `LowPart` (ARM `lsl` promoted low part) and `RawLimb` (x86 `shrd` raw
limb). Direction is read from the decoded store's shift half, not from a
formatting branch.

Tests `right_shift_has_its_own_recurrence_and_region` and
`direction_is_read_from_the_body_not_a_branch`: the ARM/x86 `shr` bodies
produce the remainder recurrence (no `c@` atom), the processed region is
`descending`, and forcing the wrong direction on a body is refused.

The known obstruction remains: the *inductive* right-shift invariant must split
the destination into processed high part and unprocessed source low part. The
generator produces the direction-aware recurrence, the boundary terms and the
telescoped relation, but not that split invariant. This is the precise reason
no `shr` close is claimed.

### E. DSFB (residual-directed discovery) vs baseline

`ShiftInput::baseline` keeps the same arithmetic relationships and candidate
grammar but refuses to consume the residual: it reports the naive invariant
while still printing the telescoped relation. `TEKMERION_DSFB_BASELINE=1`
selects it from the CLI.

Test `baseline_does_not_consume_the_residual`: the baseline candidate omits
`val(read X7 t)` and `2 EXP (64 * j)`, equals the ablated candidate, differs from
the DSFB candidate, and still sees the relation.

Reported comparison: at the candidate level, residual interpretation **does**
change the candidate. At the kernel level, XCII.62 measured the naive candidate
`FAIL` and the carry candidate `OK` (PROFILE 0.255 vs 0.577). That kernel change
is real, but the `OK` candidate was the fixed skeleton; the added value of DSFB
over a structural baseline is therefore **not yet isolated** by a generated
close. This is reported as a negative/partial result, not a win.

## 2. Word-level lowering synthesiser

`src/tools/lowering.rs`. A goal is a set of head symbols plus the assumptions
present and a polynomial flag. Lemmas are indexed by the head they rewrite
(`VAL_WORD_SHL`, `VAL_WORD_USHR`, `VAL_WORD_OR_DISJOINT`,
`VAL_WORD_SUBWORD_JOIN_64`, `VAL_WORD_MUL`, `VAL_WORD_TMUL`, `VAL_WORD_LE`,
`VAL_WORD_LT`, ...). The search is a bounded DFS (`max_depth = 8`,
`max_attempts = 256`) with a progress measure: each step must reduce the number
of non-integer heads, and revisiting a head set is a cycle. Side conditions
(e.g. `disjoint` for the OR) must already be present. The search is untrusted;
the emitted sequence is handed to a kernel rewrite/simp tactic, which checks it.

Selected sequences, printed by `emit` (`ROUTE_REASON reason=lowering …`):

```
arm shl: depth=2 attempts=2 lemmas=["VAL_WORD_OR_DISJOINT", "VAL_WORD_SHL", "NUM_RING"]
x86 shl: depth=2 attempts=2 lemmas=["VAL_WORD_OR_DISJOINT", "VAL_WORD_SHL", "NUM_RING"]
arm shr: depth=2 attempts=2 lemmas=["VAL_WORD_OR_DISJOINT", "VAL_WORD_USHR", "NUM_RING"]
x86 shr: depth=2 attempts=2 lemmas=["VAL_WORD_OR_DISJOINT", "VAL_WORD_USHR", "NUM_RING"]
```

Step detail (arm shl):

```
ROUTE_REASON reason=lowering-step form=shl lemma=VAL_WORD_OR_DISJOINT head=word_or produces=["+"]
ROUTE_REASON reason=lowering-step form=shl lemma=VAL_WORD_SHL head=word_shl produces=["MOD", "EXP", "*"]
ROUTE_REASON reason=lowering-step form=shl lemma=NUM_RING head== produces=[]
```

**Control (load-bearing).** `TEKMERION_EMPTY_LEMMA_INDEX=1` empties the index:

```
TEKMERION_EMPTY_LEMMA_INDEX=1 target/debug/emit --task arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT --mode answer --out /tmp/a
shift lowering (shl) refused: lowering: empty lemma index (control)
```

With the index emptied the close path is refused. Tests:
`synthesises_the_shift_lowering_chain`,
`synthesises_the_right_shift_lowering_chain`,
`synthesises_truncated_multiply_and_join`, `control_empty_index_fails`,
`control_missing_side_condition_fails`, `bounded_depth_is_respected`,
`prelude_index_only_indexes_available_lemmas`.

The synthesiser is designed for the family (shifts, OR/join, truncated
multiply-by-power-of-two and bounds), not only the four targets. **Caveat:** it
is load-bearing in the discovery/attestation path (no plan → refusal) and in its
tests; it is not yet load-bearing inside a *kernel close*, because no closing
tactic is emitted for these shapes.

## 3. Per-task verdicts

`emit` was run per task into `.bench/xcii64/wd_<TASK>/` (git-ignored). All four
refuse at close; all four print the discovered invariant and the lowering
sequence. Before hashes are the disclosed ports (XCII.58 / XCII.62); after is
unchanged because no generated answer replaced them.

| task | before SHA-256 (port) | after | emit |
|---|---|---|---|
| `arm.bignum_shl_small` | `327e3c39e314c2df0747c73321e75549d1c471b76557ef046605da1e826b09c5` | unchanged | REFUSED at close |
| `x86.bignum_shl_small` | `2426dab4f4f94aa49a322a22c370aa9e8098233aef10e8e76afc1d57af189553` | unchanged | REFUSED at close |
| `arm.bignum_shr_small` | `d7fe56dc517f84b2560a6cf0113133ad02107fa308c64e4ccd98cf9bebcdd37b` | unchanged | REFUSED at close |
| `x86.bignum_shr_small` | `6af8d431cea9f9154abe7f9cc3550e726f58dc01498c764aba93d5336707356a` | unchanged | REFUSED at close |

Real ARM `shl` residual capture (this session, `tools/residual_capture.sh`):

```
tools/cap.sh --timeout 2300 12G -- bash tools/residual_capture.sh \
  arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT arm .bench/xcii62/ablated_arm_shl.txt
===TACTIC EXCEPTION===
===RESIDUAL===
1 subgoal (1 total)
`forall p z n x a c pc. nonoverlapping (word pc,120) (z,8 * val p) /\
   (x = z \/ nonoverlapping (x,8 * val n) (z,8 * val p)) ==> ensures arm ...`
===END===
cap.sh: group=3317741 rc=0 ...  |  cap.sh: group=3317261 rc=0 peak=726260 max=684492
```

The candidate raises before leaving the inner obligation on the stack, so this
capture exposes the top-level goal; the inner post-state residual remains the
one already receipted verbatim in XCII.62 §1 (`.run.outlog` 6430–6479). The
discovered invariants printed per task are:

```
arm shl: \j t. 2 EXP (64 * j) * (val(read X7 t)) + bignum_from_memory (z,j) t = 2 EXP (c MOD 64) * lowdigits a j
x86 shl: \j t. 2 EXP (64 * j) * (val(read RAX t) DIV 2 EXP (64 - c MOD 64)) + bignum_from_memory (z,j) t = 2 EXP (c MOD 64) * lowdigits a j
arm shr: \j t. 2 EXP (c MOD 64) * bignum_from_memory (z,j) t + r_0 = lowdigits a j + 2 EXP (64 * j) * (val(read X7 t) DIV 2 EXP (64 - c MOD 64))
x86 shr: \j t. 2 EXP (c MOD 64) * bignum_from_memory (z,j) t + r_0 = lowdigits a j + 2 EXP (64 * j) * (val(read RAX t) MOD 2 EXP (c MOD 64))
```

The `x86 shl` boundary is `val(RAX) DIV 2^(64-s)` (`HighPart`); the `x86 shr`
remainder is `val(RAX) MOD 2^s` (`RawLimb`). Both are read from the decoded
`shld`/`shrd`+`mov` semantics, not from a mnemonic switch.

## 4. Token coverage

There is no generated answer, so there is no generation score. The only
coverage figures available are XCII.62 port coverage (the evaluated candidate is
byte-identical to the port):

```
arm shl: body=1186 lcs=1180 coverage=0.994941
x86 shl: body=1030 lcs=1027 coverage=0.997087
```

These are port coverage, not synthesis, and are not a claim of generation.

## 5. Provenance properties (per answer, stated separately)

No answer is presented as generated. For each of the four targets:

- **(a) Emitted by the compiler:** no. `emit` prints the typed residual, the
  extracted recurrence, the telescoped relation, the discovered invariant and
  the lowering sequence, then refuses at close (structural close unregistered).
- **(b) Construction consulted the target human proof:** no upstream body was
  emitted or read by this task. The recurrence is read from the decoded object
  bytes via `extract_body`; the lowering chain is synthesized from the lemma
  index. The pre-existing ports remain on disk but were not used.
- **(c) Transfer evidence:** `shl → shr` extraction transfers: the
  direction-aware recurrence, processed region and boundary forms are derived
  for both ARM and x86. The inductive `shr` invariant split is not generated;
  the transfer is partial.
- **(d) Foundational validity:** not established. Dependency-closed replay and
  the anti-cheat audit over an applied body are a later task (there is no new
  applied body).

## 6. Remaining obligation (the blocker, verbatim)

`emit`'s refusal names it exactly:

```
REFUSED at close: "arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT" (shl)
discovered invariant=\j t. 2 EXP (64 * j) * (val(read X7 t)) + bignum_from_memory (z,j) t
  = 2 EXP (c MOD 64) * lowdigits a j
residual=carry producer=0x2c consumer=0x28 flag=- register=X7 limb=5 obligation=back;
no structural close is registered - needs a per-limb left shift carrying the
cross-limb overflow and the top-overflow return
```

The word-to-integer lowering chain is now synthesized (lemma names, depth,
attempts, control). What is missing is the **surrounding generated proof plan**
for the shift families: the principal-loop induction, the clamping/`MIN n p`
prelude, the `n = 0`, `p = n`, `p = n + 1` cases, and the zero-fill tail loop.
Those are the parts a generated close still needs; without them the synthesiser
has no tactic context in which to apply its sequence. Emitting the XCII.58
skeleton to obtain that context would be a port, so it was not done.

## 7. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 2900 12G -- python3 .bench/xcii39/nonregress.py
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

`EMIT_FAILED=6` are exactly the six disclosed ports (`madd` ×2 and the four
shifts). They are reported, not hidden; the four shift refusals now name the
discovered invariant. All 239 compiler-emitted answers match byte-for-byte.

## 8. Gates

```
tools/cap.sh --timeout 2900 12G -- cargo test --offline
  rc=0; lib 347 passed; all integration suites ok

tools/cap.sh --timeout 1700 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile ...; rc=0

tools/cap.sh 12G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

## 9. Files and commit

- Added: `src/tools/lowering.rs` (goal-directed word-to-integer lowering
  synthesiser), `src/tools/closed_loop.rs` (bounded residual feedback loop),
  `research/fixtures/xcii64/trajectory_arm_shl.md`, this receipt.
- Changed: `src/tools/residual.rs` (symbolic body extractor, direction-aware
  recurrence, boundary formatter, baseline flag, `refine_from_residual`),
  `src/tools/emit.rs` (loop body passed to the extractor, last-write carry
  detection, lowering synthesis logging and control), `src/tools/config.rs` and
  `tests/tools_freeze.rs` (declare `TEKMERION_DSFB_BASELINE` and
  `TEKMERION_EMPTY_LEMMA_INDEX`).
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, statements,
  objects, `Cargo.*`. `.bench/xcii64/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.

## 10. Next transfer target

Generic addition/subtraction: the extracted carry recurrence already covers the
per-limb carry chain; the missing piece is the unequal-length high-limb tails
and their exit PCs. This is the T6.5.5 / T6.6.3 target, and it is the natural
place for the lowering synthesiser's bounds rules (`VAL_WORD_LE`/`VAL_WORD_LT`)
to become load-bearing in a generated close.
