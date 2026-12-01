# XCII.1 — D2 two-sided (wrap) residue fold: kernel-checked lemma

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Artifact:** `tools/bridge_d2.ml` — the lemma `D2_RESIDUE_FOLD`, proven with **0 hypotheses**.
- **Status:** the **mathematical core** of the D2 algebraic close is done and kernel-checked. The
  recogniser that consumes it is **not** wired, so this changes **neither coverage nor economy** yet
  (see *Scope*).

## Why a new lemma (not the existing residue close)

`ADD_RESIDUE_FOLD` (`tools/bridge.ml:6136`) carries the premise `2 * p <= E` (checked at
`bridge.ml:6334`). Against each curve's limb base `E = 2^(64*limbs)`:

| curve | limbs | 2p <= E | residue close applies? |
|---|---|---|---|
| p25519 | 4 | yes | yes (D1, solver-free) |
| p521 | 9 | yes | premise yes, but D4 shape (threshold/mask) is refused separately |
| p256 | 4 | **no** | no |
| p384 | 6 | **no** | no |
| p256k1 | 4 | **no** | no |
| sm2 | 4 | **no** | no |

For p256/p384/p256k1/sm2 the sum `M + N` (with `M, N < p`) can exceed `E`, so the carry-out `c8` is
live and the correction is a **two-sided subtract-with-borrow**, not the add-constant correction that
`ADD_RESIDUE_FOLD` recognises and not the `c8 = 0` world its `2*p <= E` premise guarantees.

## The lemma (`tools/bridge_d2.ml`, verbatim statement)

```
D2_RESIDUE_FOLD : thm =
  |- !p M N S Z E c8.
       0 < p /\ p < E /\ M < p /\ N < p /\
       M + N = S + (if c8 then E else 0) /\ S < E /\
       Z + p = S + (if S < p then E else 0) /\ Z < E
       ==> (M + N) MOD p = (if c8 \/ ~(S < p) then Z else S)
```

Reading: `S` is the truncated flat sum and `c8` its carry-out (`M + N = S` or `S + E`); `Z` is the
truncated difference (`Z + p = S`, plus `E` when the value borrowed, i.e. `S < p`); the machine writes
`Z` when `c8` or `S >= p` (no borrow), else `S`. This is the flat-sum lift of the word-level
`MOD_SUB_REF_A1` / `MOD_SUB_REF_A2` / `MOD_KEEP_REF` trio in `bridge.ml`, extended to a signed top
carry.

## Kernel check (command run, verbatim output)

The committed file is checked **verbatim**: `tools/bridge_d2_check.ml` is `open Hol_lib;; open
Hol_loader;;` + the exact bytes of `tools/bridge_d2.ml` + a print. Compiled against the pinned HOL
Light (`s2n-bignum-bench/hol-light/hol_lib.cmxa`) and run:

```
$ ./bridgecheck.exe
D2_RESIDUE_FOLD hyps=0
```

`hyps=0` means a genuine theorem (no assumptions beyond the stated antecedent), proven by `prove`, so
HOL Light's kernel has checked it. Only core HOL lemmas are used (`MOD_UNIQ`, `MOD_LT`,
`MULT_CLAUSES`, `ADD_CLAUSES`), so the file is self-contained and can be inlined on its own.

## Why a separate file (not appended to `bridge.ml`)

Appending the lemma to `tools/bridge.ml` moves the digest of every inlined answer and every recorded
golden (the `inline_answer` part count 390 -> 391, the four mode digests, `BRIDGE_DIGEST`, the
`curve_check` statement count 118 -> 119 and its report, the `instrument` phrase count and its report,
and all 27 answer fixtures). The LXXIII precedent for exactly this situation is `tools/bridge_seeded.ml`:
a prepared close lives in its own `bridge_*.ml`, inlined only into an answer that calls its entry
point, so `tools/bridge.ml` stays byte-identical. `D2_RESIDUE_FOLD` follows that precedent. Rendering an
answer that uses it will inline `bridge_d2.ml` and move only that answer.

## Scope — what is and is not done

- **Done:** the wrap-case residue lemma, kernel-checked, committed as `tools/bridge_d2.ml`, with a
  reproducible check (`tools/bridge_d2_check.ml`).
- **Outstanding (the recogniser):** `bridge_add_residue_plan` must additionally (i) fold the
  subtract-with-borrow telescope to `Z` and its borrow fact, (ii) connect the flat sums to the goal's
  operands `M, N`, (iii) match the selector to `c8 \/ ~(S < p)`, and (iv) apply `D2_RESIDUE_FOLD` in
  place of `ADD_RESIDUE_FOLD` when `2*p > E`. Only then are p256/p384/p256k1/sm2 doubles (and adds)
  solver-free, and only after re-proving those 6 tasks under the new route does the cost ledger move
  from ~47M–121M to ~1M strict inferences.
- **Unchanged numbers:** coverage stays **48/898** and 11/12 doubles stay solver-assisted. This receipt
  claims a proven lemma, not a closed route.
