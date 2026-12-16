# XCII.696 — A11 statement-evaluator refinement progress: masked/wrapping arithmetic and model correspondence

Task **T11.108.2**, receipt **XCII.696**. Repository `/mnt/1tb_kingston/Tekmerion`,
branch `staging`, base `1bb0487dd7ccb32a940673a07dd41d47f64ed4ca` (the dispatched
HEAD; no commit, push, tag, merge, branch switch, or publish was made). No locked
human proof tree or `.bench/ml_files` path was opened, and no chmod was performed.

State line from `sh tools/receipt_state.sh` at write time:

```text
base=1bb0487dd7ccb32a940673a07dd41d47f64ed4ca branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

**Outcome in one line:** a new Lean file `verification/tnps/EvalRefinement.lean`
defines a faithful model of the Rust `mask`/`u64` wrapping arithmetic and
`Term::eval`/`eval_inner`/`eval_bits` from `src/native/logic.rs`, and proves with
no unfinished proofs and no axioms beyond Lean's `propext`/`Quot.sound` the
mask/wrapping identities and the model-level evaluator iff
`evalR env t = some (.bool true) ↔ Tnps.eval ρ (toTnps t) = some (.bool true)`
for well-typed modelled terms under a total matching environment. This materially
reduces **A11 / N6**; the actual Rust code is not extracted, so the connection
from `src/native/logic.rs` to the Lean model remains the explicit modelling
assumption `RustEvalRefinesModel` stated below. Unconditional Rust⇒Lean
refinement (G3) is **not** claimed.

## 1. Scope, resource record, and no-overclaim line

- All Lean build/check invocations ran through `tools/cap.sh --timeout 1200 6G --`
  with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/sessions.jsonl`.
  The final clean build chain (`G1`, `Tnps`, `EvalRefinement`) is recorded in that
  ledger (3 sessions, all `rc=0`); no cap fired.
- Before the build, `sh tools/mem_guard.sh --cap 6G` reported:

```text
mem_guard: available_gb=27 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=9 chosen_gb=6 verdict=allow reason=ok
               total        used        free      shared  buff/cache   available
Mem:             125          97          21           0           7          27
Swap:            125         125           0
```

- Earlier compile iterations were also run one at a time under `tools/cap.sh`
  with cap `6G` before the ledger environment variable was enabled; those
  iterations are not in the ledger. The final clean chain was rerun with the
  ledger set, and the footer is generated from that ledger by
  `tools/session_budget.py`.
- Cap was never raised. No cargo command was run. Scratch `.olean` files live only
  under git-ignored `.bench/xcii696/oleans`; no `.olean` was placed in
  `verification/tnps`.
- Unconditional Rust⇒Lean refinement is **not** claimed. What is proved is about
  the formal model in `EvalRefinement.lean`; the unproved bridge from executing
  Rust to the model is named explicitly in §5.

## 2. New/changed files

| path | change |
|---|---|
| `verification/tnps/EvalRefinement.lean` | new; 588 lines; Lean 4.29.1 core-only, imports `Tnps` (and hence `G1`) |
| `research/receipts/xcii696-rust-refinement-progress.md` | this receipt (new) |

No existing Lean file, Rust source file, test, `TODO.md`, decision record,
historical receipt, coverage CSV, ledger, `README.md`, or `CHANGELOG.md` was
modified.

## 3. Lean definitions and exact theorem statements

New definitions in `verification/tnps/EvalRefinement.lean`:

```lean
def maskRust (v w : Nat) : Nat :=
  if w = 64 then v else v % 2 ^ w

def wrapAdd (a b : Nat) : Nat := (a + b) % 2 ^ 64

def wrapSub (a b : Nat) : Nat := (a + 2 ^ 64 - b) % 2 ^ 64

inductive RValue where
  | bool (b : Bool)
  | bits (v : Nat)

inductive RTerm where
  | bool (b : Bool)
  | not (t : RTerm)
  | eq (w : Nat) (l r : RTerm)
  | var (w : Nat) (x : Nat)
  | const (w : Nat) (v : Nat)
  | add (w : Nat) (l r : RTerm)
  | sub (w : Nat) (l r : RTerm)

def rsort : RTerm → Ty
def rwidth? (t : RTerm) : Option Nat

-- RValid mirrors Term::validate (logic.rs:171-230):
-- widths 1..=64, const fits width, binary children have the same width.

def RTerm.toTnps : RTerm → Term
def RValue.toValue : RValue → Value
def Value.toRValue : Value → RValue

abbrev REnv := Nat → Option Nat

def EnvMatches (env : REnv) (ρ : Nat → Nat) : Prop :=
  ∀ x v, env x = some v → v < 2 ^ 64 ∧ ρ x = v

def EnvMatchesTotal (env : REnv) (ρ : Nat → Nat) : Prop :=
  ∀ x, ∃ v, env x = some v ∧ v < 2 ^ 64 ∧ ρ x = v

mutual
def evalR (env : REnv) : RTerm → Option RValue
def evalBits (env : REnv) (w : Nat) (t : RTerm) : Option Nat
end
```

`evalR` mirrors `Term::eval_inner` (`src/native/logic.rs:316-350`) and `evalBits`
mirrors `Term::eval_bits` (`src/native/logic.rs:352-360`): `Var` looks up the
environment and masks, `Const` masks, `Eq`/`Add`/`Sub` evaluate both operands
through `evalBits`, `Add`/`Sub` use `wrapAdd`/`wrapSub` then `maskRust`, and
errors (unbound variable, sort mismatch) are `none`. Variable names are the
`Ale04.nameNat`-encoded `Nat`s, so the model starts after the name translation
(A10).

### Arithmetic theorem statements (verbatim)

```lean
theorem maskRust_eq_mod {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w = v % 2 ^ w

theorem maskRust_lt_64 {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w < 2 ^ 64

theorem maskRust_lt_width {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w < 2 ^ w

theorem maskRust_add (n a b : Nat) (hn64 : n ≤ 64) :
    maskRust (wrapAdd a b) n = (a + b) % 2 ^ n

theorem maskRust_sub (n a b : Nat) (hn64 : n ≤ 64)
    (hb : b < 2 ^ n) :
    maskRust (wrapSub a b) n = (a + 2 ^ n - b) % 2 ^ n

theorem maskRust_add_mod (n a b : Nat) (hn64 : n ≤ 64) :
    maskRust (wrapAdd a b) n =
      ((a % 2 ^ n) + (b % 2 ^ n)) % 2 ^ n
```

`maskRust_add` also holds for `1 ≤ n ≤ 64`; the statement is slightly stronger
(it includes `n = 0`, where both sides are `0`). `maskRust_sub` holds under
`1 ≤ n ≤ 64` as requested; its hypothesis `hb : b < 2^n` is exactly the invariant
needed for the operand returned by `evalBits` (and the Rust operand is itself
width-masked). The additive/subtractive identities for arbitrary `Nat` operands
follow from these lemmas via `Nat.mod_mod_of_dvd` and `Nat.pow_dvd_pow`; see the
proofs in the file.

### Structural theorem statements (verbatim)

```lean
theorem RValid.toHasType {t : RTerm} (h : RValid t) :
    HasType (RTerm.toTnps t) (rsort t)

theorem evalBits_some (env : REnv) (w : Nat) (t : RTerm) (a : Nat)
    (h : evalBits env w t = some a) :
    ∃ v, evalR env t = some (.bits v) ∧ a = maskRust v w

theorem eval_bits_lt {ρ : Nat → Nat} {t : Term} {w v : Nat}
    (ht : HasType t (.bitvec w)) (he : eval ρ t = some (.bits v)) :
    v < 2 ^ w

theorem evalR_corresponds (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatches env ρ) {t : RTerm} (h : RValid t) :
    ∀ rv, evalR env t = some rv →
      eval ρ (RTerm.toTnps t) = some (RValue.toValue rv)

theorem EnvMatchesTotal.toEnvMatches {env : REnv} {ρ : Nat → Nat}
    (h : EnvMatchesTotal env ρ) : EnvMatches env ρ

theorem evalR_some_sorted (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    match rsort t with
    | Ty.bool => ∃ b, evalR env t = some (.bool b)
    | Ty.bitvec _ => ∃ v, evalR env t = some (.bits v)

theorem Tnps_eval_to_evalR (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    ∀ v, eval ρ (RTerm.toTnps t) = some v →
      evalR env t = some (Value.toRValue v)

theorem evalR_true_to_Tnps (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatches env ρ) {t : RTerm} (h : RValid t)
    (he : evalR env t = some (.bool true)) :
    eval ρ (RTerm.toTnps t) = some (.bool true)

theorem evalR_bool_true_iff (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    evalR env t = some (.bool true) ↔
      eval ρ (RTerm.toTnps t) = some (.bool true)
```

`evalR_corresponds` covers every constructor of the model: `Bool`/`Not`/`Eq`/
`Var`/`Const`/`Add`/`Sub`, including `Var` lookup plus masking, `Const` masking,
`Eq` via `evalBits` masking equal to the already-width-bounded `Tnps.eval` child
value, and `Add`/`Sub` via `maskRust_add`/`maskRust_sub`. `Tnps_eval_to_evalR`
plus `evalR_corresponds` gives the full model-level correspondence for total
environments.

## 4. Lean compile commands, verbatim outputs, and axiom check

Working directory for all three commands is the repository root; each command
runs the pinned Lean 4.29.1 core toolchain under the 6G cap with the ledger env.
No source-tree `.olean` is produced.

Prerequisite 1 — compile `G1.lean` to scratch `.olean`:

```text
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/sessions.jsonl \
  tools/cap.sh --timeout 1200 6G -- sh -c 'cd verification/tnps && \
  /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean \
  -o /mnt/1tb_kingston/Tekmerion/.bench/xcii696/oleans/G1.olean G1.lean'
```

Verbatim output:

```text
'G1.encWord_inj' depends on axioms: [propext, Quot.sound]
'G1.sat_andC' depends on axioms: [propext]
'G1.sat_xorC' depends on axioms: [propext]
'G1.sat_xnorC' depends on axioms: [propext]
'G1.sat_muxC' depends on axioms: [propext]
'G1.sat_majC' depends on axioms: [propext]
'G1.extend_andC' depends on axioms: [propext]
'G1.blastEq_sound' depends on axioms: [propext, Quot.sound]
'G1.blastEq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastEq_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.addGates_sat' depends on axioms: [propext, Quot.sound]
'G1.addGo_facts' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_sound' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastSub_sound' depends on axioms: [propext, Quot.sound]
'G1.blastSub_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.eq_sound' depends on axioms: [propext, Quot.sound]
'G1.eq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.sat_andNC' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encW_bits_prim' depends on axioms: [propext, Quot.sound]
'G1.encW_sound' depends on axioms: [propext, Quot.sound]
'G1.encW_complete' depends on axioms: [propext, Quot.sound]
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
cap.sh: group=4115016 rc=0 sampled_group_peak_rss_kb=740492 max_process_vmhwm_kb=740808 elapsed_s=1.997
```

Prerequisite 2 — compile `Tnps.lean` against scratch `G1.olean`:

```text
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/sessions.jsonl \
  tools/cap.sh --timeout 1200 6G -- sh -c 'cd verification/tnps && \
  LEAN_PATH=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/oleans \
  /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean \
  -o /mnt/1tb_kingston/Tekmerion/.bench/xcii696/oleans/Tnps.olean Tnps.lean'
```

Verbatim output:

```text
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
cap.sh: group=4115100 rc=0 sampled_group_peak_rss_kb=540016 max_process_vmhwm_kb=540176 elapsed_s=0.882
```

The new file compile — the decisive command:

```text
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/sessions.jsonl \
  tools/cap.sh --timeout 1200 6G -- sh -c 'cd verification/tnps && \
  LEAN_PATH=/mnt/1tb_kingston/Tekmerion/.bench/xcii696/oleans \
  /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean \
  -o /mnt/1tb_kingston/Tekmerion/.bench/xcii696/oleans/EvalRefinement.olean EvalRefinement.lean'
```

Verbatim output (exit 0, no warnings, axioms only `propext` and `Quot.sound`; no
`sorryAx`):

```text
'EvalRefinement.maskRust_eq_mod' depends on axioms: [propext]
'EvalRefinement.maskRust_add' depends on axioms: [propext]
'EvalRefinement.maskRust_sub' depends on axioms: [propext, Quot.sound]
'EvalRefinement.RValid.toHasType' does not depend on any axioms
'EvalRefinement.evalR_corresponds' depends on axioms: [propext, Quot.sound]
'EvalRefinement.evalR_some_sorted' depends on axioms: [propext, Quot.sound]
'EvalRefinement.Tnps_eval_to_evalR' depends on axioms: [propext, Quot.sound]
'EvalRefinement.evalR_bool_true_iff' depends on axioms: [propext, Quot.sound]
cap.sh: group=4115166 rc=0 sampled_group_peak_rss_kb=489004 max_process_vmhwm_kb=495300 elapsed_s=0.925
```

Hygiene check on the new file:

```text
$ grep -nE '\bsorry\b|\badmit\b|\baxiom\b|\bnative_decide\b|\bunsafe\b' verification/tnps/EvalRefinement.lean
(no output)
```

The `#print axioms` commands are embedded at the end of the Lean file, as in the
existing `verification/tnps` files; they report only the standard Lean kernel
axioms (`propext`, `Quot.sound`) and never `sorryAx` or any custom axiom.

## 5. What A11/N6 is reduced by, and what remains assumed

### Discharged in the Lean model

1. **Mask/wrapping arithmetic (A11 arithmetic core).** `maskRust_eq_mod`,
   `maskRust_lt_64`, `maskRust_lt_width`, `maskRust_add`, `maskRust_sub`, and
   `maskRust_add_mod` prove that Rust's `mask` and `wrapping_add`/`wrapping_sub`
   at widths `1..=64` agree with `Tnps.eval`'s `% 2^n` formulas, including the
   `width = 64` identity case and the sub identity with `b < 2^n`.
2. **Structural evaluator correspondence.** `RValid` mirrors
   `Term::validate`; `RValid.toHasType` transports well-typedness to `Tnps`;
   `evalR_corresponds` proves every successful model evaluation matches
   `Tnps.eval` (including `Var` lookup/masking, `Const` masking, `Not`, `Eq`,
   `Add`, `Sub`); `evalR_some_sorted` and `Tnps_eval_to_evalR` prove the converse
   under a total environment; `evalR_bool_true_iff` gives the exact model-level
   statement
   `evalR env t = some (.bool true) ↔ eval ρ (toTnps t) = some (.bool true)`
   for well-typed modelled terms under `EnvMatchesTotal env ρ`.
3. **Well-typedness/width side conditions.** `RValid` enforces `1 ≤ w ≤ 64` and
   const-fits-width `v < 2^w`, matching Rust `check_width` and `Term::validate`.

### Remaining assumptions / exact missing step

- **`RustEvalRefinesModel` (the explicit modelling assumption).** The Lean
  theorem is about `RTerm`/`evalR` mirroring `src/native/logic.rs`; the executing
  Rust functions are not extracted or interpreted. The remaining bridge is:
  for every well-typed Rust `Term t` and `BTreeMap<String,u64>` environment `env`,
  after mapping variable names by `Ale04.nameNat` and representing `u64` by
  `< 2^64` `Nat`s, the result of `Term::eval(env, t)` (with `Term::validate`
  succeeding) is `Value::Bool(true)` iff `evalR` on the translated model term
  with the translated environment is `some (.bool true)`. This is a code-to-model
  refinement obligation (a named remainder of A11/N6 and G3); it is **not**
  proved here and no extraction is claimed. The Rust runtime/compiler/`u64`
  machine semantics trust boundary (A8) and name-encoding equality (A10) are
  likewise assumed, with `Ale04.nameNat_injective` already proved in
  `verification/tnps/Ale04.lean:112`.
- **Smaller named obligations checked, not newly proved here.** Existing Lean
  presents `Ale04.nameNat_injective` (`Ale04.lean:112`) and canonical term
  parser/render correspondence `G2More.parseTerm_sound` (`G2More.lean:659`) and
  `G2More.parseTerm_render` (`G2More.lean:686`), plus
  `parseTerm_render_raw` (`G2More.lean:1822`). These are about the Lean `G2More`
  parser/render, not a new byte-level refinement of Rust `Term::parse`/`render`;
  that Rust↔Lean parser/grammar refinement remains open (part of G2/G3, A2/A3).
- **Other A1–A11/G3 steps remain open:** byte/text encoding (A1), certificate
  grammar/canonicality (A2), LRAT canonical grammar (A3), premise order (A4),
  production bit-blaster refinement (A5), digest/SHA-256 agreement (A6), LRAT
  semantic checker match (A7), Rust runtime/arithmetic trust boundary (A8),
  trusted I/O and statement binding (A9), full name/parser refinement (A10),
  and the executable code-to-model/checker refinement (G3). This task does not
  prove G3 or claim unconditional Rust⇒Lean refinement. The three XCII.651
  divergences were not touched.

## 6. Reproducibility notes

- The compile recipe matches the existing two-step core-only practice:
  compile `G1.lean` to a scratch `.olean`, compile `Tnps.lean` with
  `LEAN_PATH` pointing at the scratch directory, then compile
  `EvalRefinement.lean` with the same `LEAN_PATH`. No `.olean` is committed.
- The file imports only `Tnps` (which imports `G1`); it uses no mathlib, lake, or
  network.
- The new file contains no unfinished proof, no user axiom declaration, no
  unsafe definition, and no native evaluation shortcut; the embedded
  `#print axioms` checks are reproduced in §4.
- The harness session footer below is generated by
  `python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii696/sessions.jsonl --receipt research/receipts/xcii696-rust-refinement-progress.md`.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=3 elapsed_s=3.804 max_session_s=1.997 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
