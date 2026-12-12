# XCII.537 — typed induction-obligation routing for the generated cmadd tactic (T11.91.4)

This receipt records the T11.91.4 work: the induction premises of the generated
`ENSURES_WHILE_PADOWN_TAC` chain are selected by **identity**, not by the next
`ALL_TAC` slot. The concrete defect it fixes is the one in
`research/receipts/xcii526-cmadd-tail-terminal.md` §9: a transformation intended
for the **exit** obligation was applied to the **initialisation** premise
(the first post-`ASM_ARITH_TAC` `ALL_TAC`), raising 5 subgoals to 7 without
touching the exit.

Everything below is derived from the files, the command output, or the
git-ignored artefacts under `.bench/xcii537/`. No number is hand-typed beyond
the file/command it names.

---

## 1. The typed router

New module `src/tools/arith_derive/induction.rs` (re-exported through
`arith_derive`, so the generated tactic uses it without a positional lookup):

```text
pub enum BoundaryCondition { NonZeroCount { count }, ZeroTrip { count }, SingleTrip { count } }

pub enum InductionObligation {
    Initialisation,
    Preservation,
    BackEdge,
    Exit,
    Termination,
    BoundaryCase(BoundaryCondition),
}
```

The selector is fail-closed:

* `select_obligation(&[InductionObligation], &InductionObligation) ->
  Result<usize, ObligationRouteError>` — returns the branch position only when
  the target occurs **exactly once**; `NotFound` and `Ambiguous` are typed
  refusals, never defaults.
* `route_obligation(...)` — places a transformation at the unique target and a
  default in every other slot, preserving the tactic's own subgoal order;
  refuses on a missing/ambiguous target.
* `identify_obligation(&InductionContext, &ObligationState)` — classifies a
  subgoal from its **pre/post program counters** (`final_state`,
  `entry_pc/head_pc/test_pc/exit_pc`), never from its index; an empty or
  overlapping match is `ObligationRouteError::Unsupported`.
* `padown_obligations(count)` — the decoded contract of
  `ENSURES_WHILE_PADOWN_TAC`, in the order the tactic emits its premises:

  ```text
  [BoundaryCase(NonZeroCount count), Initialisation, Preservation, BackEdge, Exit]
  ```

## 2. Use in `cmadd_principal_answer_tactic` (`src/tools/emit.rs`)

The principal `THENL` list is now built by identity:

```rust
let obligations = arith_derive::padown_obligations(&format!("MIN {p} {n} - 1"));
let (exit_index, mut branches) = arith_derive::route_obligation(
    &obligations,
    &arith_derive::InductionObligation::Exit,
    &exit_tactic,
    "ALL_TAC",
)?;
for (index, obligation) in obligations.iter().enumerate() {
    if obligation.is_boundary() && index != exit_index {
        branches[index] = "ASM_ARITH_TAC".to_string();
    }
}
```

A new `cmadd_exit_obligation_tactic` builds the exit transformation — the
decoded tail loop `ENSURES_WHILE_PADOWN_TAC` over the remaining
`p - MIN p n` limbs, with the carried identity
`bignum_from_memory (word z,p) s + 2^(64*(p-i)) * bitval (read CF s) = d + c*a`
— and is wrapped fail-closed:

```text
(fun g -> try
   (ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75` `…`
    THEN REPEAT CONJ_TAC THENL [ ALL_TAC ; … ]) g
 with e -> (print_string ("CMADD_EXIT_ROUTE_REFUSED: " ^ Printexc.to_string e ^ "\n");
            ALL_TAC g))
```

If the tail phase cannot be identified, or the exit obligation is absent or
ambiguous in the generated context, the branch is left untouched and the
refusal is printed (`ROUTE_REASON reason=induction-exit-refused detail=…`).

The emitted routing fragment (`.bench/xcii537/cmadd.answer`, sha256
`e42ff48c8bcc658dc6b137752c2bd3c4aae703ee94cddd97525c21378b95d68a`, 3423 B,
`MESON` occurrences = **0**):

```text
ENSURES_WHILE_PADOWN_TAC `MIN p n - 1` `0` `pc + 0x2d` `pc + 0x4e` `…principal invariant…`
THEN REPEAT CONJ_TAC THENL [ ASM_ARITH_TAC ; ALL_TAC ; ALL_TAC ; ALL_TAC ; (fun g -> try
  (ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75` `…tail invariant…` …) g
  with e -> (print_string ("CMADD_EXIT_ROUTE_REFUSED: " …); ALL_TAC g)) ]
```

The exit transformation is the **fifth** (last) branch, i.e. `Exit`, and the
initialisation branch (second) is `ALL_TAC`.

## 3. Negative controls (tests)

Unit tests (`src/tools/arith_derive/induction.rs`, run under `cargo test --lib`):

```text
test tools::arith_derive::induction::tests::the_padown_contract_names_the_exit_last ... ok
test tools::arith_derive::induction::tests::a_permuted_context_still_routes_to_the_exit ... ok
test tools::arith_derive::induction::tests::a_missing_obligation_is_refused ... ok
test tools::arith_derive::induction::tests::an_ambiguous_obligation_is_refused ... ok
test tools::arith_derive::induction::tests::the_proof_state_identifies_each_premise_by_content ... ok
test tools::arith_derive::induction::tests::an_unidentifiable_proof_state_is_refused ... ok
```

Integration tests (`tests/tools_arith_derive.rs`):

```text
test the_induction_router_targets_the_exit_by_identity_under_permutation ... ok
test the_induction_router_refuses_a_missing_or_ambiguous_obligation ... ok
test the_induction_proof_state_identifies_the_exit_by_content ... ok
test the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front ... ok
```

The live cmadd test now asserts the routing itself:

```rust
answer.contains("THENL [ ASM_ARITH_TAC ; ALL_TAC ; ALL_TAC ; ALL_TAC ; (fun g -> try")
&& !answer.contains("THENL [ ASM_ARITH_TAC ; (fun g -> try")
&& answer.contains("ENSURES_WHILE_PADOWN_TAC `(p - MIN p n) - 1` `0` `pc + 0x6b` `pc + 0x75`")
&& answer.contains("CMADD_EXIT_ROUTE_REFUSED")
```

The permuted / ambiguous / missing controls are the negative controls requested
by T11.91.4: a mis-routed obligation is refused, not applied.

## 4. The single capped kernel run

Safety gate before the run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          21          94           0          11         104
$ grep -o MESON .bench/xcii537/cmadd.answer | wc -l
0
$ sha256sum .bench/xcii537/cmadd.answer
e42ff48c8bcc658dc6b137752c2bd3c4aae703ee94cddd97525c21378b95d68a
```

The first two invocations did **not** execute the kernel (each was a
pre-flight failure, rc=2 / rc=127, no proof search): the first was a generator
parse error (an extra `]`, since fixed), the second was a relative `--workdir`
path that doubled the `sealed.exe` path. Neither ran `hol.sh`; they are
recorded here for completeness, not as retried kernel attempts. After a
parse-only check (`ocamlc -pp … -stop-after parsing` → `PARSE_OK`), the one
kernel execution was:

```
$ tools/cap.sh --timeout 600 6G -- .bench/xcii522/capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer .bench/xcii537/cmadd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 6G --timeout 600 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii537/sealed
```

Decisive output (`.bench/xcii537/capture3.log`):

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=4012288 rc=5 sampled_group_peak_rss_kb=39604 max_process_vmhwm_kb=6204
```

No `===CLOSED===`, no `status=checked`, no `hyp`/`frees`/`mask` (no verdict).
Kernel rc = 0, no timeout, peak ≈ 0.30 GiB (limit 6G). Transcript
`.bench/xcii537/sealed/verdict.transcript`:

```
===RESIDUAL===
9 subgoals (9 total)
```

The 5-subgoal residual of XCII.526 §8 (exit + 3 principal premises + the
`MIN p n = 1` case) became 9: the **exit** obligation is now the tail induction,
so it contributes its five premises, while the principal initialisation is
untouched. Reading each subgoal's pre/post program counter
(decimal; `0x2d=45`, `0x4e=78`, `0x6b=107`, `0x75=117`, `0x7e=126`):

| # | shape | pre → post | identity |
|---|-------|-----------|----------|
| 1 | `ensures` | `pc+117` → `pc+126` | **tail exit (terminal residual)** |
| 2 | `forall i` | `pc+117` → `pc+107` | tail back edge |
| 3 | `forall i` | `pc+107` → `pc+117` | tail preservation |
| 4 | `ensures` | `pc+78` → `pc+107` | tail initialisation |
| 5 | `0 < p - MIN p n - 1` | — | tail boundary case |
| 6 | `forall i` | `pc+78` → `pc+45` | principal back edge |
| 7 | `forall i` | `pc+45` → `pc+78` | principal preservation |
| 8 | `ensures` | `pc+1` → `pc+45` | principal initialisation (untouched) |
| 9 | `ensures` | `pc+1` → `pc+126` | `MIN p n = 1` case |

The routed exit becomes exactly the **`CMADD_TERMINAL` residual** (tail test →
postcondition). Verbatim (subgoal 1, `.bench/xcii537/sealed/verdict.transcript`):

```text
`ensures x86
 (\s.
      bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
      read RIP s = word (pc + 117) /\
      read RDI s = word 0 /\
      read R10 s = word (p - 0) /\
      read RSI s = word z /\
      read R8 s = word x /\
      read RDX s = word c /\
      read R9 s = word c /\
      bignum_from_memory (word z,p) s +
      2 EXP (64 * (p - 0)) * bitval (read CF s) =
      d + c * a)
 (\s.
      read RIP s = word (pc + 126) /\
      bignum_from_memory (word z,p) s = lowdigits (d + c * a) p /\
      (n <= p ==> read RAX s = word (highdigits (d + c * a) p)))
 (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
  MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
  MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`
```

There is no `CMADD_EXIT_ROUTE_REFUSED` in the transcript: the tail induction
applied, so the routing did not fall back to a default slot.

## 5. Non-regression

Standard madd, byte-identical (`ac6c4c0e…`, 169177 B):

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out /tmp/madd.final.check
$ sha256sum /tmp/madd.final.check
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  /tmp/madd.final.check
$ wc -c /tmp/madd.final.check
169177 /tmp/madd.final.check
```

Sweep, all 100 answers byte-identical to `.bench/xcii521/sweep.json`:

```
$ tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii503/sweep.py \
    /mnt/1tb_kingston/Tekmerion/target/debug/emit_x86 .bench/xcii537/sweep.json
rows 100 DIFFS 0
```

Test suites:

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 943 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
```

## 6. Files and git state

```
$ git --no-optional-locks status --short
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? src/tools/arith_derive/induction.rs
```

Changed (allowed writes only):

* `src/tools/arith_derive/induction.rs` — the typed enum, boundary condition,
  fail-closed selector and proof-state classifier, with unit tests.
* `src/tools/arith_derive/mod.rs` — `mod induction; pub use induction::*;`.
* `src/tools/emit.rs` — `cmadd_exit_obligation_tactic` and the identity-routed
  `THENL` chain.
* `tests/tools_arith_derive.rs` — the negative controls and the live cmadd
  routing assertions.

Not touched: `TODO.md`, `pass_close.rs` mathematical text, `Cargo.*`,
`.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`, `proofs/**`. No branch
switch, no commit, no push.

Artifacts (git-ignored): `.bench/xcii537/cmadd.answer`,
`.bench/xcii537/capture.log` (parse failure, no kernel), `.bench/xcii537/capture2.log`
(path failure, no kernel), `.bench/xcii537/capture3.log` (the kernel run),
`.bench/xcii537/sealed/verdict.transcript`, `.bench/xcii537/sweep.json`.

## 7. Honest boundary

* **Established:** the typed enum and fail-closed selector exist and are used by
  the generated cmadd tactic; the exit transformation is attached to the exit
  obligation by identity (the fifth branch), not to the first `ALL_TAC`; a
  permuted set still routes to `Exit`, and a missing/ambiguous/unidentifiable
  target is refused. The kernel run confirms the routing: the exit obligation
  is now the tail `PADOWN`'s five premises and the principal initialisation is
  untouched.
* **Not established:** no close. The tail's own boundary and induction premises
  and the terminal `CMADD_TERMINAL` residual are open (T11.91.5), as are the
  principal premises and the `MIN p n = 1` case. The `CMADD_TERMINAL` lemma is
  not in the sealed load path, so the terminal slot is left as `ALL_TAC`; that
  is a load-path gap (T11.91.5), not a routing ambiguity.
* **Capped:** the one kernel execution ran at `6G`/`600 s`, completed with
  kernel rc=0 in under the cap (peak ≈ 0.30 GiB, no timeout), and was not
  retried. The two pre-flight failures before it never executed the kernel.
