# XCII.398 — the madd inner-exit carrier residual is localized and a terminating store/carry conservation lemma is proved

**Status.** No goal was closed. `tools/x86_madd_exit.capture.ml` still fails closed at
**2** goals (`PNEZERO_REMAINING=2`, `MANDATORY_CONSERVATION_REFUSED count=0`,
`HARNESS_FAIL_CLOSED remaining_goals=2`, `rc=2`). Coverage stays **255/898**; **256 is not
claimed**. No `CheckedVerdict`, no `hyp=0`/`axiom_mask` adjudication was run (it is only
meaningful when both goals close).

What this timebox *did* establish, with kernel-checked artefacts and a new, exact
localisation:

1. The stack overflow in the inner exit is **not** in the store-frame derivation. Running the
   committed (3.4b) block without its `THEN NO_TAC` guard and instrumenting it shows that the
   decoded simulation, the `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` memory partition, the
   `NSUM_APPEND_ONE` pass split and the `c4`-lane cancellation all **terminate**. The overflow
   occurs only inside the final `MATCH_MP_TAC (REWRITE_RULE[GSYM ADD1] NESTED_CONSERVATION)`
   carrier block (marker `MK_CARRIER`; the exception follows immediately).
2. The exact residual the carrier block must discharge was extracted (`CONJ CARRIER N=1
   HYPS=305`, `TSIZE=805`).
3. A **terminating** store/carry conservation lemma and a no-top-overflow bound are proved in
   the kernel (`hyps=0`, `mask [1;2;3]` semantics), replacing the non-terminating carrier
   arithmetic with a finite polynomial normalisation.

The two goals remain open; the item stays `[~]`.

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          79          17           0          27          45
```

45 GB available (> 3× the 12G cap). One HOL process at a time; the stamped kernel
`.bench/hol-light-stamp3` was reused (no rebuild); prelude `.bench/xcii34/gen`;
`RUNTO=2400`; every allocating step through `tools/cap.sh 12G`. The authoritative run
(`.bench/xcii398/verif`, byte-identical to the committed harness) prints:

```
cap.sh: group=3645211 rc=0 sampled_group_peak_rss_kb=161204 max_process_vmhwm_kb=161204
cap.sh: group=3645300 rc=0 sampled_group_peak_rss_kb=30164 max_process_vmhwm_kb=23696
cap.sh: group=3645336 rc=2 sampled_group_peak_rss_kb=435152 max_process_vmhwm_kb=435152
```

Peak ≈ 435 MB, far under 12G; **no cap fired**.

## 2. Localising the overflow (task 1)

A scratch copy (`.bench/xcii398/probe`) with `THEN NO_TAC` → `THEN ALL_TAC` and three
markers inserted into the exit block prints, in order:

```
MK_FRAME        (* BIGNUM_FROM_MEMORY_POINTWISE_FRAME applied *)
MK_RW           (* GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE *)
MK_BRANCH2      (* relation (2)/(3)/(5) rewrites *)
MK_CARRIER      (* just before the NESTED_CONSERVATION block *)
CONJ CARRIER N=1 HYPS=305
ANSWER_EXCEPTION: Stack overflow
```

So the overflow is entirely in the final carrier construction, not in the store-frame
derivation. This confirms and sharpens XCII.397 §6 (which named the overflow but not its
exact site). The `NESTED_CONSERVATION` block applies `ASM_REWRITE_TAC` / `REPEAT CONJ_TAC`
to the full 305-hypothesis context; that rewrite/recursion interaction is the stack growth.

The residual the carrier block must solve (`CARRIER_C0`, `TSIZE=805`), with
`B = 2^64`, `W = B^i`, `m0 = val(read bytes64 (z+8i) s1)`, `a13 = val(read R13 s0)`,
`a14 = val(read R14 s0)`, `a15 = val(read R15 s0)`,
`d1 = bitval(B <= m0 + a13)`, `d2 = bitval(B <= a14 + d1)`,
`a13b = val(word_add (read R14 s0) (word d1))`,
`a14b = val(word_add (read R15 s0) (word d2))`,
`Rghost = nsum ({j<p} DELETE i) (B^j * val(read bytes64 (z+8j) s1))`, is

```
(W*B) * (B*a14b + a13b) + W*a13 + Rghost
  + B^3 * ( nsum{r<i} c4-lane + W * nsum{k<N_i} c4 k )
 = c + nsum{r<i} bigdigit-lane + W * nsum{k<N_i} bigdigit-product
```

which is the outer invariant at `i+1` after the store, with the c4 lane zero
(`nsum{k<N_i} c4 k = 0` from the pre's `forall t<N_i. c4 t = 0`).

## 3. The terminating derivation (kernel lemmas, task 1)

`MADD_EXIT_STORE_CONSERVATION` (in `tools/x86_madd_exit.capture.ml`, proved by `NUM_RING`):

```
!B B2 B3 W Cq P h0 l0 a13 a14 a15 d1 d2 a13b a14b a4 a5 Rr mp ms Cc Si Ss cc.
   B = 2^64 /\ B2 = B*B /\ B3 = B2*B /\
   a13 + B*a14 + B2*a15 + B3*Cq = B*h0 + l0 + P /\      (* exit accumulator, c4 lane Cq *)
   Cq = 0 /\
   W*(B*h0 + l0) + mp + B3*Cc = cc + Si /\              (* outer invariant at i *)
   Ss = Si + W*P /\                                     (* partial sums extend *)
   a4 + a13 = a5 + B*d1 /\                              (* decoded store carry *)
   a14 + d1 = a13b + B*d2 /\                            (* adc shift 1 *)
   a15 + d2 = a14b /\                                   (* adc shift 2, no top carry *)
   mp = W*a4 + Rr /\                                    (* pre-store partition *)
   ms = W*a5 + Rr                                       (* post-store partition *)
   ==> (W*B)*(B*a14b + a13b) + ms + B3*Cc = cc + Ss
```

The proof is the algebraic chain that `CONSERV_STORE_FACTOR`/`CONSERV_CARRY_EXPAND` encode
for the ARM carrier, stated once and discharged by `NUM_RING`. With `ms = W*a5 + Rr = W*a5 +
Rghost`, `a5` the stored limb, and `W*a13 + Rghost` re-associated to `ms`, this matches
`CARRIER_C0` exactly when the five premise groups are supplied.

`MADD_EXIT_TOP_BOUND` (proved by `ASM_ARITH_TAC` over the reduced numeral):

```
!a13 a14 a15 h0 l0 P.
   a13 + B*a14 + B^2*a15 = B*h0 + l0 + P /\
   h0 < B /\ l0 < B /\ P <= (B-1)^3
   ==> a15 + 1 < B
```

It supplies the `a15 + d2 = a14b` (no `B^3` carry) premise: `P <= (B-1)^3` because the pass
has at most `m < B` terms, each a `bigdigit` product `< B^2`; then `B^2*a15 < B^2*(B-1)`, so
`a15 <= B-2` and `a15 + d2 <= B-1 < B`. This is precisely the fourth-word (`carry3 = 0`)
condition, the x86 counterpart of the c4 prefix at the shift.

**Why it terminates.** `NUM_RING` (`grobner.ml`, `RING_AND_IDEAL_CONV`) is a finite
polynomial normaliser over the natural semiring: it normalises the goal once to a canonical
form and does not consult the hypothesis list as a rewrite set. There is therefore no
rewrite/recursion cycle of the kind the `NESTED_CONSERVATION` carrier block triggers. All
variables are opaque atoms and `W` absorbs `B^i`, so no symbolic exponent is expanded; the
lemma proves in a few seconds (well inside the run's peak).

## 4. Per-goal table (authoritative run, verbatim)

| # | goal | `TSIZE` / `HYPS` | disposition |
|---|---|---|---|
| 0 | zero-trip outer body (`ensures`, deliberate `ALL_TAC`) | 1481 / 19 | open, unchanged |
| 1 | inner exit (`ensures`, pc+101 → pc+124) | 2150 / 23 | open; carrier residual now `TSIZE=805`, `HYPS=305` |

`PNEZERO_REMAINING=2`; `MANDATORY_CONSERVATION_REFUSED count=0`;
`HARNESS_FAIL_CLOSED remaining_goals=2`; `rc=2`. The goal count never rose above 2 in this
work (the added lemmas are unused by the tactic: `git diff` is +69/−0, no tactic line
changes).

## 5. Fail-closed

```
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=2===
===END===
```

The two new lemmas are proved but **not wired** into the exit tactic, so behaviour and goal
count are unchanged. No mandatory obligation is wrapped in `TRY`; no goal is closed by
assumption; no hypothesis was added.

## 6. Exact residuals

* **Inner exit (GOAL_1).** The carrier block must discharge `CARRIER_C0` (§2). The route is
  `MADD_EXIT_STORE_CONSERVATION` with `B=2^64`, `B2=2^128`, `B3=2^192`, `W=2^(64*i)`,
  `Cq=nsum{k<N_i}c4 k`, `P=nsum{k<N_i}bigdigit-product`, `h0/l0` the outer ghosts,
  `a13/a14/a15 = val R13/R14/R15 s0`, `d1/d2` the two decode carries, `a13b/a14b` the shifted
  words, `a4=m0`, `a5` the stored limb, `Rr=Rghost`, `mp/mpre = read bytes(z,p) s0/1`,
  `ms=read bytes(z,p) s7`, `Cc=nsum{r<i}c4-lane`, `Si=nsum{r<i}bigdigit-lane`,
  `Ss=nsum{r<i+1}bigdigit-lane`, `cc=c`. The five premise groups to discharge in place of the
  overflowing block are: (i) the exit accumulator equation from the PADOWN `Q` at `s0` with
  `Cq=0` (`NSUM_EQ_0` on the pre's `forall t<N_i. c4 t=0`); (ii) the outer invariant at `i`;
  (iii) the store/shift carries from `ACCUMULATE_ADD` (store), `ACCUMULATE_ADC_0` (both `adc`s)
  and `MADD_EXIT_TOP_BOUND` (top carry zero); (iv) the pre/post partitions `mp = W*m0+Rghost`,
  `ms = W*a5+Rghost` (the `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` rewrite already succeeds before
  the overflow); (v) the pass split `Ss = Si + W*P` (`NSUM_APPEND_ONE`).
* **Zero-trip (GOAL_0).** Unchanged `ALL_TAC` (`TSIZE=1481`). It is the same conservation with
  `N_i=0`, hence `P=0`, `Cq=0` and (after the prologue's `xor %r15,%r15`) `a15=0`, so the
  top-overflow premise is vacuous; it reuses `MADD_EXIT_STORE_CONSERVATION` once the inner
  exit's premise machinery exists.

## 7. Verdict

No `CheckedVerdict`, no `hyp=0`, no `axiom_mask`: the madd theorem is **not** closed.
Coverage stays **255/898**; **256 is not claimed**. The sealed adjudication path was not run.
