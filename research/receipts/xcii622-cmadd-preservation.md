# XCII.622 — `cmadd` principal preservation (`pc+45` → `pc+78`): named residual (missing source-suffix invariant) and six kernel-checked helper lemmas

**Outcome (one line):** residual stays **5**; principal preservation is blocked by a
**missing conjunct in the emitted loop invariant** (no relation between source
memory and `a`, so `bigdigit a j` cannot be identified with the source limb the
loop reads, and in-place `x = z` overwrites earlier limbs), and the attempted
repair answer did not reach the tactic run because the additional cross-array
non-overlap helper failed with `Failure("tryfind")`; six new reusable helper
lemmas were kernel-checked (`hyps=0`, `mask=[1,2,3]`).

Work branch `staging`, HEAD `4bce8b5`. No commit, push, branch or tag; no
`src/**`, `tests/**`, `research/axis-a/**` or `tools/**` changes.

---

## 0. Resource record

`free -g` at the start of this round (`.bench/xcii622/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          27          46           0          52          97
Swap:            125          22         102
```

Available memory (97 G) was well over 3× the 3 G cap. Every HOL process ran
through `tools/cap.sh --timeout 900 3G -- ...` (or the XCII.522 capture wrapper
with `--cap 3G --timeout 900`), one at a time. Fourteen capped sessions were
used (budget ≈ 15), all under 0.4 GiB peak except the stack-overflow run noted
below.

### Verbatim `cap.sh:` lines (all runs this round)

```text
# probe1 (probe1.log)
cap.sh: group=1534448 rc=0 sampled_group_peak_rss_kb=331064 max_process_vmhwm_kb=331320
cap.sh: group=1534221 rc=5 sampled_group_peak_rss_kb=39808 max_process_vmhwm_kb=6216

# helpers_test.log (first helper attempt, ARITH_RULE failure)
cap.sh: group=1537956 rc=0 sampled_group_peak_rss_kb=308160 max_process_vmhwm_kb=308160
cap.sh: group=1537729 rc=5 sampled_group_peak_rss_kb=32144 max_process_vmhwm_kb=6276

# helpers_test2.log (Failure("tryfind"))
cap.sh: group=1541214 rc=0 sampled_group_peak_rss_kb=308864 max_process_vmhwm_kb=308864
cap.sh: group=1540987 rc=5 sampled_group_peak_rss_kb=39344 max_process_vmhwm_kb=6152

# helpers_test3.log (Failure("tryfind") in CMADD_HIGH_BOUND)
cap.sh: group=1544522 rc=0 sampled_group_peak_rss_kb=307628 max_process_vmhwm_kb=307628
cap.sh: group=1544295 rc=5 sampled_group_peak_rss_kb=39956 max_process_vmhwm_kb=6264

# helpers_test4.log (type error in CMADD_BIGNUM_SPLIT_LIMB)
cap.sh: group=1547836 rc=0 sampled_group_peak_rss_kb=307036 max_process_vmhwm_kb=307036
cap.sh: group=1547603 rc=5 sampled_group_peak_rss_kb=32212 max_process_vmhwm_kb=6276

# helpers_test5.log (AP_TERM_TAC in split lemma)
cap.sh: group=1551106 rc=0 sampled_group_peak_rss_kb=307736 max_process_vmhwm_kb=307736
cap.sh: group=1550879 rc=5 sampled_group_peak_rss_kb=33468 max_process_vmhwm_kb=6236

# helpers_test6.log (Stack overflow, rewrite loop)
cap.sh: group=1554382 rc=0 sampled_group_peak_rss_kb=1101644 max_process_vmhwm_kb=1101716
cap.sh: group=1554144 rc=5 sampled_group_peak_rss_kb=36692 max_process_vmhwm_kb=6232

# helpers_test7.log (TAC_PROOF: Unsolved goals)
cap.sh: group=1560377 rc=0 sampled_group_peak_rss_kb=307520 max_process_vmhwm_kb=307584
cap.sh: group=1560139 rc=5 sampled_group_peak_rss_kb=39808 max_process_vmhwm_kb=6276

# helpers_test8.log (TAC_PROOF: Unsolved goals, address 8*1)
cap.sh: group=1563652 rc=0 sampled_group_peak_rss_kb=307892 max_process_vmhwm_kb=307892
cap.sh: group=1563422 rc=5 sampled_group_peak_rss_kb=32236 max_process_vmhwm_kb=6188

# helpers_test9.log (6 helpers kernel-checked, hyps=0 mask=[1,2,3])
cap.sh: group=1566926 rc=0 sampled_group_peak_rss_kb=316816 max_process_vmhwm_kb=316816
cap.sh: group=1566688 rc=5 sampled_group_peak_rss_kb=39836 max_process_vmhwm_kb=6256

# main.log (compile error: comma in THENL list)
cap.sh: group=1570263 rc=2 sampled_group_peak_rss_kb=19140 max_process_vmhwm_kb=13268
cap.sh: group=1570204 rc=1 sampled_group_peak_rss_kb=23436 max_process_vmhwm_kb=6268

# main2.log (compile error: ACCEPT_TAC ... g inside USE_THEN)
cap.sh: group=1570403 rc=2 sampled_group_peak_rss_kb=40348 max_process_vmhwm_kb=40348
cap.sh: group=1570348 rc=1 sampled_group_peak_rss_kb=23364 max_process_vmhwm_kb=6224

# main3.log (parse error: parenthesis count)
cap.sh: group=1570528 rc=2 sampled_group_peak_rss_kb=19192 max_process_vmhwm_kb=13256
cap.sh: group=1570473 rc=1 sampled_group_peak_rss_kb=21524 max_process_vmhwm_kb=6156

# main4.log (cross non-overlap helper Failure("tryfind"))
cap.sh: group=1570867 rc=0 sampled_group_peak_rss_kb=308500 max_process_vmhwm_kb=308500
cap.sh: group=1570579 rc=5 sampled_group_peak_rss_kb=36648 max_process_vmhwm_kb=6280
```

---

## 1. Kernel-checked helper lemmas (verbatim output)

From `.bench/xcii622/helpers_test9.log` (kernel `rc=0`):

```text
H_CMADD_WORD_ADD_WORD_OK
H_CMADD_SUB_NEG_BITVAL_OK
H_CMADD_HIGH_BOUND_OK
H_CMADD_PRES_ALGEBRA_OK
H_CMADD_STORE_STABILITY_CROSS_OK
H_CMADD_BIGNUM_SPLIT_LIMB_OK
HELPERS_NEW_OK
CMADD_WORD_ADD_WORD hyps=0 mask=[1,2,3]
CMADD_SUB_NEG_BITVAL hyps=0 mask=[1,2,3]
CMADD_HIGH_BOUND hyps=0 mask=[1,2,3]
CMADD_PRES_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_STORE_STABILITY_CROSS hyps=0 mask=[1,2,3]
CMADD_BIGNUM_SPLIT_LIMB hyps=0 mask=[1,2,3]
```

### Exact statements

```hol
CMADD_WORD_ADD_WORD:
  !a b:num. word_add (word a:int64) (word b) = word (a + b)

CMADD_SUB_NEG_BITVAL:
  !h:int64 (b:bool).
     val h + bitval b < 2 EXP 64
     ==> val (word_sub h (word_neg (word (bitval b):int64))) = val h + bitval b

CMADD_HIGH_BOUND:
  !B h L c xj:num.
     B = 2 EXP 64 /\ c < B /\ xj < B /\ L + B * h = c * xj
     ==> h + 1 < B

CMADD_PRES_ALGEBRA:
  !B P Q r m b0 b1 A L h c xj b2 N r11new d Pj Pj1 B0 R B1:num.
     B = 2 EXP 64 /\ Q = B * P /\
     r + m + b0 = B * b1 + A /\
     L + B * h = c * xj /\
     L + A = B * b2 + N /\
     r11new = h + b1 /\
     Pj1 = Pj + P * xj /\
     B0 = P * m + R /\
     B1 = P * N + R /\
     B0 + P * (r + b0) = d + c * Pj
     ==> B1 + Q * (r11new + b2) = d + c * Pj1

CMADD_STORE_STABILITY_CROSS:
  !a:int64 b:int64 v (s:x86state).
     nonoverlapping (a,8) (b,8)
     ==> read (memory :> bytes64 b) (write (memory :> bytes64 a) v s) =
         read (memory :> bytes64 b) s

CMADD_BIGNUM_SPLIT_LIMB:
  !base:int64 p j (s:x86state).
     j < p ==>
     bignum_from_memory (base,p) s =
       2 EXP (64 * j) *
       val(read (memory :> bytes64 (word_add base (word (8 * j)))) s) +
       (bignum_from_memory (base,j) s +
        2 EXP (64 * (j + 1)) *
        bignum_from_memory (word_add base (word (8 * (j + 1))), p - (j + 1)) s)
```

**Scope note:** the verified `CMADD_PRES_ALGEBRA` above uses `Q = B * P`
(the form proved in `.bench/xcii621` / `helpers_test9.log`). The scratch
`helpers.txt` was subsequently edited for the unexecuted main attempt to
`Q = P * B`; that edited form is **not** kernel-checked this round.

---

## 2. Principal preservation — the exact residual and the discovered gap

The principal-preservation obligation in the current emitted answer is
verbatim (`.bench/xcii621/pinit_close26.residual.txt`, lines 137–181):

```text
`forall i.
     0 <= i /\
     i < MIN p n - 1 /\
     ~(i = MIN p n - 1) /\
     ~(MIN p n - 1 = 0) /\
     0 < MIN p n - 1
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
              read RIP s = word (pc + 45) /\
              read RCX s = word (i + 1) /\
              read RDI s = word (p - MIN p n) /\
              read RSI s = word z /\
              read R8 s = word x /\
              read R9 s = word c /\
              read R10 s = word (MIN p n - (i + 1)) /\
              bignum_from_memory (word z,p) s +
              2 EXP (64 * (MIN p n - (i + 1))) *
              (val (read R11 s) + bitval (read CF s)) =
              d +
              c *
              nsum {j | j < MIN p n - (i + 1)}
              (\j. 2 EXP (64 * j) * bigdigit a j))
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
              read RIP s = word (pc + 78) /\
              (read RCX s = word i /\
               read RDI s = word (p - MIN p n) /\
               read RSI s = word z /\
               read R8 s = word x /\
               read R9 s = word c /\
               read R10 s = word (MIN p n - i) /\
               bignum_from_memory (word z,p) s +
               2 EXP (64 * (MIN p n - i)) *
               (val (read R11 s) + bitval (read CF s)) =
               d +
               c *
               nsum {j | j < MIN p n - i} (\j. 2 EXP (64 * j) * bigdigit a j)) /\
              read R10 s = word (MIN p n - i) /\
              (read ZF s <=> read RCX s = word 0))
         (MAYCHANGE [RIP; RAX; RDI; RCX; RDX; R9; R10; R11; RBX] ,,
          MAYCHANGE [CF; PF; AF; ZF; SF; OF] ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (word z,p)])`
```

### The named blocking gap: missing source-memory invariant conjunct

The precondition of this `ensures` contains **no relation between source
memory at `word x` and `a`**. The loop body must read the source limb
`read (memory :> bytes64 (word_add (word x) (word (8 * (MIN p n - (i + 1))))))`
and identify its value with `bigdigit a (MIN p n - (i + 1))` in order to
advance the `nsum` from `j < MIN p n - (i + 1)` to `j < MIN p n - i`.
With only the invariant as printed, `a` and the source memory contents are
independent; the obligation is **not provable as stated**. This is not a
tactic gap: for any choice of source memory and arbitrary `a`, the pre-state
can satisfy the printed invariant (the destination memory and registers do not
constrain the source memory) while the loop reads a source limb different from
`bigdigit a j`.

The added conjunct that supplies the needed fact, while remaining valid for
the in-place case `x = z` (where earlier source limbs are overwritten as the
loop advances), is the **source-suffix relation** at the current index:

```hol
(!l. (MIN p n - i) <= l /\ l < MIN p n
     ==> val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s)
         = bigdigit a l)
```

At `x = z`, limbs `l >= current index` have not yet been overwritten, so this
suffix relation is preserved; the full `bignum_from_memory (word x,n) s = a`
would not be preserved at `x = z`. This conjunct was added in the scratch
`main.answer` attempt (`.bench/xcii622/main.answer`) together with a
corresponding pinit suffix proof and the keep-stepper preservation tactic, but
that answer did not execute past the helper prelude (see §4).

### Probe evidence (`.bench/xcii622/probe1.log`)

A 10-step keep-stepper probe on the preservation branch ran to completion
(residual unchanged at 5 because the branch ended in `ALL_TAC`). It produced
the expected state facts, including:

```text
read RIP s10 = word (pc + 78)
read RCX s10 = word_sub (word (i + 1)) (word 1)
read CF s10 <=> 18446744073709551616 <= val (read RAX s5) + val (read R11 s5)
read RAX s10 = word_add (read RAX s5) (read R11 s5)
read R11 s10 =
  word_sub
    (word_zx (word_ushr (word (val (read <memory AX> s2) * c)) 64))
    (word_neg (word (bitval (2 EXP 64 <=
      val (read R11 s0) + val (read <memory AZ> s0) + bitval (read CF s0)))))
read <memory AZ> s7 =
  word_add (word_zx (word (val (read <memory AX> s2) * c)))
           (word_add (word_add (read R11 s0) (read <memory AZ> s0))
                     (word (bitval (read CF s0))))
```

but **no hypothesis** relates `val (read <memory AX> s2)` (the loaded source
limb at index `J = MIN p n - (i + 1)`) to `bigdigit a J`. That is the exact
missing fact.

### Candidate transition facts (scratch, not kernel-checked)

The scratch proof scaffold in `.bench/xcii622/pres.tmpl` / `pres_tac.txt`
encodes the intended preservation step:

* `ADC`: `val(R11 s0) + val(dest s0) + bitval(CF s0) = 2^64 * b1 + val(R11 s5)`
  via `ACCUMULATE_ADC`;
* `MULREL`: `val(RAX s5) + 2^64 * val(RDX s4) = c * bigdigit a J` via
  `ACCUMULATE_MUL`;
* `ADDACC`: `val(RAX s5) + val(R11 s5) = 2^64 * b2 + val(dest s10)` via
  `ACCUMULATE_ADD`;
* `R11VAL`: `val(R11 s10) = val(RDX s4) + b1` via `CMADD_SUB_NEG_BITVAL` +
  `CMADD_HIGH_BOUND`;
* `STORE7`/`MEM710`/frame: destination memory at limb `J` updated, other limbs
  unchanged via `CMADD_POINTWISE_FRAME`, `CMADD_BIGNUM_SPLIT_LIMB`,
  `CMADD_STORE_STABILITY_CROSS`, and the suffix stability lemma;
* final invariant via `CMADD_PRES_ALGEBRA` with
  `B = 2^64`, `P = 2^(64*J)`, `Q = 2^(64*(MIN p n - i))`.

None of this tactic was kernel-executed: the run stopped in the helper prelude
when the cross-array non-overlap helper failed.

---

## 3. Attempted cross-array non-overlap helper (not kernel-checked)

For the `x ≠ z` case the scratch attempt added
`CMADD_LIMBS_NONOVERLAPPING_CROSS`:

```hol
!x z n p l k:num.
   nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p) /\
   l < n /\ k < p
   ==> nonoverlapping ((word_add (word x) (word (8 * l))):int64,8)
                     ((word_add (word z) (word (8 * k))):int64,8)
```

Its proof attempt failed in kernel run `.bench/xcii622/main4.log` before any
tactic of the answer executed:

```text
H_CMADD_WORD_ADD_WORD_OK
H_CMADD_SUB_NEG_BITVAL_OK
H_CMADD_HIGH_BOUND_OK
H_CMADD_PRES_ALGEBRA_OK
H_CMADD_STORE_STABILITY_CROSS_OK
Failure("tryfind")
```

(`.bench/xcii622/main4.log:22075`). The kernel `rc=0` wrapper line and the
`tryfind` failure are verbatim above. Therefore this helper and the repaired
`main.answer` are **not** kernel-verified.

---

## 4. Run table and failures (verbatim)

| run | answer / purpose | outcome |
|---|---|---|
| 1 | `probe1.answer` — 10-step keep-stepper probe on preservation | 5 subgoals; state facts printed; no failure |
| 2 | `helpers_test.answer` — first helper run | `Failure("ARITH_RULE ... linear_ineqs: no contradiction")` in `CMADD_HIGH_BOUND` (missing case split) |
| 3–4 | `helpers_test{2,3}.answer` | `Failure("tryfind")` in `CMADD_HIGH_BOUND` (`SIMPLE_ARITH_TAC` on nonlinear products) |
| 5 | `helpers_test4.answer` | `Failure("typechecking error: 8 cannot have type num and (64)word simultaneously")` |
| 6 | `helpers_test5.answer` | `Failure("AP_TERM_TAC")` in split-lemma address arithmetic |
| 7 | `helpers_test6.answer` | `Stack overflow` (commutativity rewrite loop); peak 1.1 GiB |
| 8–9 | `helpers_test7.answer`, `helpers_test8.answer` | `Failure("TAC_PROOF: Unsolved goals")` in `CMADD_BIGNUM_SPLIT_LIMB` (`p-j-1` vs `p-(j+1)`, `8*1` address) |
| 10 | `helpers_test9.answer` | **6 helpers verified** `hyps=0 mask=[1,2,3]`; 5 subgoals |
| 11 | `main.answer` (repaired invariant + pinit + preservation) | compile error: comma in `THENL` tactic list (`Error: This expression has type 'a * 'b ... expected Hol_lib.tactic`) |
| 12 | `main.answer` | compile error: passed `g` to `ACCEPT_TAC` inside `USE_THEN` continuation |
| 13 | `main.answer` | parse error: parenthesis count after removing `g` |
| 14 | `main.answer` | compiled; stopped at new helper `CMADD_LIMBS_NONOVERLAPPING_CROSS`: `Failure("tryfind")` |

All raw logs are under `.bench/xcii622/`:
`probe1.log`, `helpers_test*.log`, `main*.log`.

---

## 5. Per-transition status

| transition | status | exact residual / blocker |
|---|---|---|
| principal preservation (`pc+45` → `pc+78`) | **open, named residual** | unprovable from the emitted invariant: source memory is not related to `a`; missing suffix conjunct `!l. (MIN p n - i) <= l /\ l < MIN p n ==> val(read bytes64 (x+8l)) s = bigdigit a l`; exact goal quoted in §2; scratch repair did not run past helper prelude (`Failure("tryfind")`) |
| principal initialisation (`pc+1` → `pc+45`) | closed in XCII.621 under old invariant; candidate pinit suffix proof under strengthened invariant not kernel-checked | 6→5 in XCII.621 |
| principal back edge (`pc+78` → `pc+45`) | settled in XCII.590 | untouched |
| tail initialisation (`pc+78` → `pc+107`) | open | untouched; needs `p - MIN p n = 0` split |
| tail preservation (`pc+107` → `pc+117`) | open | untouched |
| tail boundary (`0 < p - MIN p n - 1`) | open | untouched |
| `MIN p n = 1` (`pc+1` → `pc+126`) | open | untouched |
| tail back edge (`pc+117` → `pc+107`) | settled in XCII.590 | untouched |

---

## 6. Files, non-regression and git state

Files written this round (only):

* `research/receipts/xcii622-cmadd-preservation.md` (this new receipt)
* `.bench/xcii622/**` (git-ignored scratch): `resources.txt`, `probe1.*`,
  `helpers.txt`, `helpers_test*.answer/.log`, `gen_pres.py`, `pres.tmpl`,
  `pres_tac.txt`, `pinit_pres.tmpl`, `pinit_tac.txt`, `main.answer`, `main*.log`,
  `sealed_*` workdirs.

No `src/**`, `tests/**`, `tools/cmadd_principal_check.ml`, `research/axis-a/**`,
`TODO.md`, `README.md`, existing receipts, or `research/sealed/**` were modified.
Therefore no `cargo build/test/clippy`, no 30-answer non-regression, and no
census refresh apply or are claimed.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii622-cmadd-preservation.md
```

(Output shown after writing this receipt; scratch `.bench/**` is git-ignored.)

## 7. Honest boundary

* **Established (kernel):** six new helper lemmas (`CMADD_WORD_ADD_WORD`,
  `CMADD_SUB_NEG_BITVAL`, `CMADD_HIGH_BOUND`, `CMADD_PRES_ALGEBRA` with
  `Q = B * P`, `CMADD_STORE_STABILITY_CROSS`, `CMADD_BIGNUM_SPLIT_LIMB`), all
  `hyps=0 mask=[1,2,3]`; the preservation branch is steppable with the
  keep-stepper and yields exactly the expected state/arithmetic facts
  (`probe1.log`); and the emitted invariant is **missing the source-memory
  relation** needed to connect `bigdigit a j` to the limb the loop reads.
* **Not established:** principal preservation did not close; residual remains
  5; no strengthened-invariant kernel run succeeded (`CMADD_LIMBS_NONOVERLAPPING_CROSS`
  failed `tryfind` before the tactic ran); no `src/**` changes, no
  non-regression, no census refresh. Next step is to fix the cross-array
  non-overlap helper (or avoid it via a `nonoverlapping_modulo` subregion
  lemma) and add the source-suffix conjunct to the emitted loop invariant
  (and its pinit/backedge obligations), then rerun the preservation tactic.
