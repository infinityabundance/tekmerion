# XCII.621 — `cmadd` kernel obligations: store bridge + keep-stepper, principal initialisation closed (6 → 5)

**Outcome (one line):** the reusable `bytes`↔`bytes64` bridge and the accumulating
keep-stepper are kernel-checked in-kernel (12 lemmas, `hyps=0`
`mask=[1,2,3]`), and **principal initialisation (`pc+1` → `pc+45`) is
kernel-closed on both `p < n` / `~(p < n)` branches**, reducing the residual
from **6 to 5 subgoals**. The remaining five are untouched.

Work branch: `staging`, HEAD `4bce8b5`. No commit, push, branch or tag; changes
left in the working tree. `src/**`, `tests/**` and `research/axis-a/**` are
untouched (only this receipt was written).

---

## 0. Resource record

`free -g` at the start of this round (recorded in
`.bench/xcii621/dbg_run23.resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          27          47           0          52          98
Swap:            125          22         102
```

Available memory (98 G) is well over 3× the 3 G cap. Every kernel execution
ran through `tools/cap.sh --timeout 900 3G -- ...` using the XCII.522 capture
wrapper with `--cap 3G --timeout 900`, one process at a time:

```text
tools/cap.sh --timeout 900 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer <answer> --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/<workdir>
```

### Run table (this round)

| run | answer | workdir | result | `cap.sh:` lines (verbose) |
|---|---|---|---|---|
| 23 | `.bench/xcii621/pinit_close_dbg.answer` | `.bench/xcii621/sealed_pinit_close23` | compile failed (parse error) | see below |
| 24 | `.bench/xcii621/pinit_close_dbg.answer` | `.bench/xcii621/sealed_pinit_close24` | debug print (7 subgoals, 2 branch residuals) | see below |
| 25 | `.bench/xcii621/pinit_close.answer` (assoc rewrite) | `.bench/xcii621/sealed_pinit_close25` | `Failure("ACCEPT_TAC")` (6 subgoals) | see below |
| 26 | `.bench/xcii621/pinit_close.answer` (robust close) | `.bench/xcii621/sealed_pinit_close26` | **5 subgoals — principal init closed on both branches** | see below |
| lemma report | `.bench/xcii621/bridge.answer` | `.bench/xcii621/sealed_bridge4` | 12 lemmas `hyps=0 mask=[1,2,3]` | see below |

Verbatim `cap.sh:` lines for those runs:

```text
# run 23 (pinit_close23.log)
cap.sh: group=1519181 rc=2 sampled_group_peak_rss_kb=13244 max_process_vmhwm_kb=13244
cap.sh: group=1519122 rc=1 sampled_group_peak_rss_kb=21012 max_process_vmhwm_kb=6180

# run 24 (pinit_close24.log)
cap.sh: group=1519607 rc=0 sampled_group_peak_rss_kb=323584 max_process_vmhwm_kb=323712
cap.sh: group=1519341 rc=5 sampled_group_peak_rss_kb=39840 max_process_vmhwm_kb=6196

# run 25 (pinit_close25.log)
cap.sh: group=1523135 rc=0 sampled_group_peak_rss_kb=313028 max_process_vmhwm_kb=313028
cap.sh: group=1522865 rc=5 sampled_group_peak_rss_kb=30052 max_process_vmhwm_kb=6256

# run 26 (pinit_close26.log)
cap.sh: group=1526657 rc=0 sampled_group_peak_rss_kb=320612 max_process_vmhwm_kb=320740
cap.sh: group=1526391 rc=5 sampled_group_peak_rss_kb=33600 max_process_vmhwm_kb=6308

# lemma report (bridge4.log)
cap.sh: group=1530122 rc=0 sampled_group_peak_rss_kb=302564 max_process_vmhwm_kb=302852
cap.sh: group=1529910 rc=5 sampled_group_peak_rss_kb=39932 max_process_vmhwm_kb=6236
```

In every clean capture the outer kernel process exits `rc=0` and the
adjudicator wrapper exits `rc=5` with the expected incomplete-proof rejection
(`MissingVerdict`), because five residual subgoals remain. Peak RSS of the
kernel is ≈ 0.30 GiB, far below the 3 G cap.

---

## 1. Kernel-checked lemmas (verbatim output)

`bridge.answer` defines the lemmas and reports `hyp th` and `stamp_of th`.
The verbatim report from `.bench/xcii621/bridge4.log` (kernel `rc=0`):

```text
LEM_OLD_OK
LEM_WORD_OK
LEM_WITHIN_OK
LEM_FRAME0_OK
LEM_ALG_OK
CMADD_BYTES64_BRIDGE hyps=0 mask=[1,2,3]
CMADD_BIGDIGIT_BYTES64 hyps=0 mask=[1,2,3]
WITHIN_ARRAY_NONOVERLAPPING hyps=0 mask=[1,2,3]
CMADD_ORTHOGONAL_BYTES64 hyps=0 mask=[1,2,3]
CMADD_MEMORY_BYTES64_ORTHOGONAL hyps=0 mask=[1,2,3]
CMADD_STORE_STABILITY hyps=0 mask=[1,2,3]
CMADD_POINTWISE_FRAME hyps=0 mask=[1,2,3]
CMADD_WORD_SUB_WORD hyps=0 mask=[1,2,3]
WITHIN_ARRAY_NONOVERLAPPING_0 hyps=0 mask=[1,2,3]
CMADD_POINTWISE_FRAME_0 hyps=0 mask=[1,2,3]
CMADD_CARRY_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_NO_BOUND hyps=0 mask=[1,2,3]
```

All twelve have `hyps=0` and axioms `[1,2,3]` (no extra axioms).

### Exact statements

1. **Store bridge (`bytes` ↔ `bytes64`)** — the named blocker from XCII.590 §D.3.2:

```hol
CMADD_BYTES64_BRIDGE:
  !base:int64 p (s:x86state).
     read (memory :> bytes (base,8 * p)) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))
```

Proved by `REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; BIGNUM_FROM_MEMORY]`.

2. **Per-limb digit bridge** (the `bigdigit` → `read bytes64` form the store
   transitions need):

```hol
CMADD_BIGDIGIT_BYTES64:
  !base:int64 len i (v:num) (s:x86state).
     read (memory :> bytes (base,8 * len)) s = v /\ i < len
     ==> bigdigit v i =
         val (read (memory :> bytes64 (word_add base (word (8 * i)))) s)
```

3. **Non-overlapping limbs inside the array:**

```hol
WITHIN_ARRAY_NONOVERLAPPING:
  !base:int64 p i j:num.
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(i = j)
     ==> nonoverlapping (word_add base (word (8 * i)),8)
                        (word_add base (word (8 * j)),8)
```

4. **Orthogonality of `bytes64` components:**

```hol
CMADD_ORTHOGONAL_BYTES64:
  !a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (bytes64 a) (bytes64 b)
```

5. **Orthogonality of `memory :> bytes64` components:**

```hol
CMADD_MEMORY_BYTES64_ORTHOGONAL:
  !a:int64 b:int64.
     nonoverlapping (a,8) (b,8)
     ==> orthogonal_components (memory :> bytes64 a) (memory :> bytes64 b)
```

6. **Store stability for an orthogonal `bytes64` limb:**

```hol
CMADD_STORE_STABILITY:
  !base:int64 p i j v (s:x86state).
     8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(j = i)
     ==> read (memory :> bytes64 (word_add base (word (8 * j))))
           (write (memory :> bytes64 (word_add base (word (8 * i)))) v s) =
         read (memory :> bytes64 (word_add base (word (8 * j)))) s
```

7. **Pointwise frame (general limb index):**

```hol
CMADD_POINTWISE_FRAME:
  !base:int64 p i znew:num (s:x86state) (s':x86state) R.
      i < p /\
      znew < 2 EXP 64 /\
      read (memory :> bytes64 (word_add base (word (8 * i)))) s' = word znew /\
      (!j:num. j < p /\ ~(j = i)
               ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                   read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
      read (memory :> bytes (base,8 * p)) s =
        2 EXP (64 * i) *
        val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
      ==> read (memory :> bytes (base,8 * p)) s' =
          2 EXP (64 * i) * znew + R
```

8. **Word subtraction under length bound:**

```hol
CMADD_WORD_SUB_WORD:
  !a b:num. b <= a ==> word_sub (word a:int64) (word b) = word (a - b)
```

9. **Limb-0 non-overlap:**

```hol
WITHIN_ARRAY_NONOVERLAPPING_0:
  !base:int64 p j:num.
     8 * p < 2 EXP 64 /\ j < p /\ ~(j = 0)
     ==> nonoverlapping (word_add base (word 0),8)
                        (word_add base (word (8 * j)),8)
```

10. **Limb-0 pointwise frame** (used by the principal-init closure):

```hol
CMADD_POINTWISE_FRAME_0:
  !base:int64 p znew:num (s:x86state) (s':x86state) R.
     0 < p /\
     znew < 2 EXP 64 /\
     read (memory :> bytes64 base) s' = word znew /\
     (!j:num. j < p /\ ~(j = 0)
              ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                  read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
     read (memory :> bytes (base,8 * p)) s =
       val (read (memory :> bytes64 base) s) + R
     ==> read (memory :> bytes (base,8 * p)) s' = znew + R
```

11. **Carry/mul algebra identity:**

```hol
CMADD_CARRY_ALGEBRA:
  !B z l h znew d R X c bb:num.
     B = 2 EXP 64 /\ z + l = B * bb + znew /\
     l + B * h = X * c /\ d = z + R
     ==> znew + R + B * (h + bb) = d + c * X
```

12. **Array size bound from PC non-overlap:**

```hol
CMADD_NO_BOUND:
  !pc z p:num.
     nonoverlapping_modulo (2 EXP 64) (pc,128) (z,8 * p) /\ 0 < p
     ==> 8 * p < 2 EXP 64
```

These lemmas are placed in the answer prelude (`.bench/xcii621/bridge.answer`)
rather than in `tools/cmadd_principal_check.ml`, because they depend on the
`x86state`/`read`/`memory` prelude definitions, which the standalone
`Library/words.ml`-only check script does not load. `tools/cmadd_principal_check.ml`
was not modified.

---

## 2. The two design fixes landed in the answer tactic

1. **Accumulating / keep-stepper** (XCII.590 §D.3.1). In the answer:

```ocaml
let X86_STEP_KEEP_TAC = fun th sname regs ->
  X86_STEP_TAC th [] sname None
    (fun st ->
       ASSUME_TAC st THEN
       MAP_EVERY (fun r ->
           let th' = AP_TERM (list_mk_icomb "read" [r]) (SYM st) in
           let th'' = CONV_RULE (RAND_CONV (REPEATC COMPONENT_READ_OVER_WRITE_CONV)) th' in
           ASSUME_TAC th'') regs THEN
       STRIP_TAC) in
let X86_VSTEPS_KEEP_TAC = fun th regs snums ->
  MAP_EVERY (fun n -> X86_STEP_KEEP_TAC th ("s" ^ string_of_int n) regs) snums in
let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`] in
```

This keeps the `mul` high/low in `RAX`/`RDX` and the `adc` carry in `CF`
alive across the following steps, instead of erasing them as plain
`X86_SIM_TAC` did.

2. **Store bridge route** (XCII.590 §D.3.2). Before stepping, the answer applies

```hol
RULE_ASSUM_TAC(REWRITE_RULE[CMADD_BYTES64_BRIDGE])
```

so `read (memory :> bytes (z,8*p)) s` becomes the `nsum` of `read (memory :>
bytes64 …)` terms. The pre/post decompositions are then stated in `bytes64`
terms; the limb-0 store frame is closed by instantiating `CMADD_POINTWISE_FRAME_0`
and the other limbs by `WITHIN_ARRAY_NONOVERLAPPING_0` +
`READ_OVER_WRITE_ORTHOGONAL_TAC`. This avoids carrying a `bytes`(num) ghost
across the `bytes64` store, which was the `mk_comb: types do not agree` failure
of XCII.590 run D.4.

The principal initialisation tactic itself (from `.bench/xcii621/gen_pinit.py`,
`gen_pinit_close.py` and `pinit_close.tmpl`) splits `p < n` / `~(p < n)`
(`MIN p n = p` or `n`), stops 1–9 with `X86_VSTEPS_KEEP_TAC`, steps `s10`
keeping `(memory :> bytes64 (word z))`, stops 11–14, proves the source digit
`bigdigit a 0 = val (read bytes64 (word x) s7)`, the pre/post decomposition
relating `d` and `R`, `ACCUMULATE_ADD` carry relation, `ACCUMULATE_MUL`
high/low relation, the new `word_sub`/`nsum`/`MIN` arithmetic rewrites, the
`CMADD_CARRY_ALGEBRA` conclusion `ALGCONCL`, and closes with
`ENSURES_FINAL_STATE_TAC`. The final step uses `ARITH_RULE` on the runtime
equality `goal_lhs = ALGCONCL_lhs` and `TRANS` with `ALGCONCL` to absorb the
only remaining difference (associativity of `+`), because the kernel's pretty
printer showed a right-associative `ALGCONCL` lhs vs the goal's left-associated
form:

```text
CLOSE_CHK: LHS_EQ=false RHS_EQ=true
L: (val (word_add (read (memory :> bytes64 (word z)) s9)
       (word_zx (word (val (read (memory :> bytes64 (word x)) s7) * c)))) + R) +
   2 EXP 64 * (val (word_zx (word_ushr (... ) 64)) + bitval (read CF s14))
A: val (word_add ...) + R + 2 EXP 64 * (...)
```

Both branches printed this check and closed; no `CLOSE_FAIL_ARITH` occurred.
The final answer sha256 was
`3fd08d84fd3605bcbca42beceb75243e26e62ea558a00b752cfcfae77137da21`
(`.bench/xcii621/pinit_close.answer`, run 26, kernel `rc=0`).

---

## 3. Residual after the closure (6 → 5)

Verbatim header from `.bench/xcii621/pinit_close26.log` / `.bench/xcii621/pinit_close26.residual.txt`:

```text
===RESIDUAL===
5 subgoals (5 total)
```

The five remaining obligations are:

```text
1  `forall i.`              RIP 107 -> 117   tail preservation
2  `ensures x86`            RIP  78 -> 107   tail initialisation
3  `0 < p - MIN p n - 1`                     tail boundary
4  `forall i.`              RIP  45 ->  78   principal preservation
5  `ensures x86`            RIP   1 -> 126   MIN p n = 1
```

The principal initialisation obligation (`ensures x86`, `RIP pc+1 -> pc+45`)
that was present in the XCII.590 six-subgoal residual is gone. The full
five-goal residual text is saved at `.bench/xcii621/pinit_close26.residual.txt`.

---

## 4. Per-transition status

| transition | status | evidence / residual |
|---|---|---|
| principal initialisation (`pc+1` → `pc+45`) | **kernel-closed** (both `p<n` / `~(p<n)` branches) | run 26: both branches closed; residual 6 → 5; `kernel rc=0`; both `CLOSE_CHK: LHS_EQ=false RHS_EQ=true` absorbed by `TRANS (ARITH_RULE (mk_eq(l,al))) ALGCONCL` |
| principal preservation (`pc+45` → `pc+78`) | open | still a `forall i` subgoal in the 5 residual; the keep-stepper and bridge lemmas are in place for it but not applied this round |
| tail initialisation (`pc+78` → `pc+107`) | open | still an `ensures` subgoal; needs the `p - MIN p n = 0` split noted in XCII.590 §D.3.3 |
| tail preservation (`pc+107` → `pc+117`) | open | still a `forall i` subgoal |
| tail boundary (`0 < p - MIN p n - 1`) | open | still the standalone numeric subgoal (unprovable as stated in XCII.590 §5) |
| `MIN p n = 1` (`pc+1` → `pc+126`) | open | still an `ensures` subgoal |
| tail back edge (`pc+117` → `pc+107`) | already settled in XCII.590 | not re-opened |
| principal back edge (`pc+78` → `pc+45`) | already settled in XCII.590 | not re-opened |

---

## 5. Failed attempts and negative results (verbatim)

All kernel runs were capped at 3 G with `--timeout 900` (except the two 6 G
diagnostic runs recorded in XCII.590). Earlier in this task, runs 1–22 and the
bridge runs produced the following failures:

* `bridge.log` / `bridge2.log`: compile failure when the report was written as
  a tactic:

```text
sealed: COMPILE FAILED
File "sealed.ml", line 439, characters 25-36:
439 | MAP_EVERY (fun (n,th) -> report n th) [
Error: This expression has type unit but an expression was expected of type
         Hol_lib.tactic = Hol_lib.goal -> Hol_lib.goalstate
```

* `pinit_close.log`: compile failure on `find` returning a pair:

```text
File "sealed.ml", line 579, characters 52-54:
579 |        let cfbit = SYM (AP_TERM `\b:bool. bitval b` cf) in
Error: The value cf has type string * Hol_lib.thm
       but an expression was expected of type Hol_lib.thm
```

* `pinit_close2.log`, `pinit_close3.log`, `pinit_close4.log`:
  `Failure("MATCH_MP_TAC: No match")` (TacticException).

* `pinit_close5.log`: `ARITH_RULE` linear-ineq failure:

```text
Failure("ARITH_RULE `8 * p < 2 EXP 64
==> j < p
==> ~(j = 0)
==> (exists p. 8 * p < 2 EXP 64 /\ 0 < p /\ j < p)`: REAL_ARITH `...`: linear_ineqs: no contradiction")
```

* `pinit_close6.log`, `pinit_close7.log`, `pinit_close8.log`: uncaught
  `Fatal error: allocation failure during minor GC`, `cap.sh: rc=134`,
  sampled group peak `2879628` / `2880080` / `2880104` KB (≈ 2.88 GiB) —
  a tactic divergence (as XCII.590 proved at 6 G), not a cap artefact.

* `pinit_close9.log`: `PINIT_CLOSE_FAIL: Failure("MATCH_MP_TAC: No match")`.

* `pinit_close10.log`: timeout at 900 s:
  `cap.sh: TIMEOUT after 900s; process group 1428429 signalled (TERM then KILL)`
  (`rc=124`, peak 629048 KB).

* `pinit_close11.log`, `pinit_close12.log`:
  `PINIT_CLOSE_FAIL: Failure("seqapply: Length mismatch")` (6 subgoals).

* `pinit_close13.log`, `pinit_close14.log`, `pinit_close16.log`,
  `pinit_close17.log`: `PINIT_CLOSE_FAIL: Failure("find")`.

* `pinit_close15.log`: `PINIT_CLOSE_FAIL: Failure("REFL_TAC")`.

* `pinit_close18.log`, `pinit_close20.log`, `pinit_close22.log`,
  `pinit_close25.log`: `PINIT_CLOSE_FAIL: Failure("ACCEPT_TAC")` (6 subgoals).
  Run 25 was the associativity attempt; run 24's debug print proved the only
  remaining structural difference was `+` associativity:

```text
FINAL_LHS: (val ... + R) + 2 EXP 64 * (...)
ALG_LHS:   val ... + R + 2 EXP 64 * (...)
FINAL_RHS: d + c * val (read (memory :> bytes64 (word x)) s7)
ALG_RHS:   d + c * val (read (memory :> bytes64 (word x)) s7)
LHS_EQ: false RHS_EQ: true
```

* `pinit_close19.log`: `PINIT_CLOSE_FAIL: Failure("Unparsed input following term")`.

* `pinit_close21.log`: no failure; 7 subgoals (the two split branches each
  left as a single numeric identity; residual at
  `.bench/xcii621/pinit_close21.residual.txt`).

* `pinit_close23.log`: compile failure from the debug wrapper's missing
  closing parenthesis:

```text
File "sealed.ml", line 900, characters 3-4:
Parse error: ':>' or ':' or ')' expected after [expr] (in [expr])
```

* `pinit_diag.log`, `pinit_diag2.log`: diagnostic runs, 7 subgoals, no failure.

No attempt weakened the goal statement. The `ACCEPT_TAC` failures were term
equality mismatches, not statement changes; the successful run 26 preserves
the exact six-subgoal statement and proves the principal-init subgoal.

---

## 6. Emitted state, non-regression, census

`src/tools/emit.rs` and `src/tools/arith_derive/**` were **not changed**: only
one of the six obligations closed this round, and wiring a partial route would
not keep the 30 emitted answers byte-identical. `tools/cmadd_principal_check.ml`
was **not changed** either (the bridge lemmas live in the answer prelude
because they need `x86state`/`memory`). Consequently:

* no `cargo build` / `cargo test` / `cargo clippy` / non-regression run is
  required or claimed for `src/**`;
* no census refresh (`tools/emission_census.py` /
  `tools/evidence_dimensions.py`) is required or claimed;
* the HEAD emitted artifact identity is unchanged (XCII.590 §D.5:
  `fa678f58a0267c5dc92301471f84b81001b5ca034ed555a93fa6c9da65061fe1`,
  6 subgoals).

The verified work is recorded as scratch evidence under `.bench/xcii621/`
(git-ignored): `bridge.answer`, `bridge4.log`, `gen_pinit.py`,
`gen_pinit_close.py`, `pinit_close.tmpl`, `pinit_close.answer`,
`pinit_close26.log`, `pinit_close26.residual.txt`, and the run logs listed
above. The independent answer `.bench/xcii621/pinit_close.answer` is **not**
committed; the orchestrator can reproduce run 26 with the command in §0.

---

## 7. Files and git state

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii621-cmadd-kernel.md
```

Only this new receipt is untracked; `src/**`, `tests/**`,
`research/axis-a/**`, `TODO.md`, `README.md`, `coverage.csv`, existing
receipts and `research/sealed/**` are untouched. `.bench/xcii621/**` is
git-ignored scratch.

## 8. Honest boundary

* **Established in-kernel:** twelve reusable lemmas (`hyps=0`,
  `mask=[1,2,3]`), including the `bytes`↔`bytes64` store bridge, the limb-0
  frame and the carry/mul algebra identity; the accumulating keep-stepper
  works and preserves the `mul`/`add` arithmetic; **principal initialisation
  (`pc+1` → `pc+45`) closes on both branches**, reducing the residual from
  **6 to 5**.
* **Not established:** the remaining five obligations (tail preservation,
  tail initialisation, tail boundary, principal preservation, `MIN p n = 1`)
  are still open; no full `BIGNUM_CMADD_CORRECT` verdict; no `src/**` change,
  no non-regression run, and no census refresh. The next round can reuse the
  same keep-stepper + bridge pattern on principal preservation (45 → 78) and
  needs the `p - MIN p n = 0` split for tail initialisation as recorded in
  XCII.590 §D.3.3.
