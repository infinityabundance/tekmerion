# LXX — P-521 reconnaissance: the gate is static, the machine is a biased conditional subtraction, M-B is falsified

- **Date:** 2026-11-29
- **Pre-registration:** `research/protocols/p521-residue-preregistration.md`, committed at `af09288`
  **before** any trace was inspected (this receipt is `af09288`+). The candidates and falsifiers were
  fixed in advance; this report is scored against them.
- **Branch:** `staging`, HEAD `af09288` + this change. Work under `.bench/p521recon/` (git-ignored); no
  tracked file modified. Orchestrator re-verified the decisive evidence (§4).
- **Result:** **M-C.** Neither pre-registered mechanism is realised. The machine performs a **biased
  conditional subtraction** (`A = x+y+1`, then subtract `1` or `2^521`), and the residue planner never
  sees the goal because the **emitter gate** routes p521 to the reference route. First precise blocker:
  the sum telescope's first limb is `...+1` with a constant carry-in, so there is **no unique first limb**.

## 1. Scoring the pre-registration

| candidate | verdict | deciding evidence |
|---|---|---|
| **M-A** storage-radix two-carry | **not realised in machine form** | the sum chain is biased `+1` and never carry-in-free, so there is no `S` with `M+N = S + E·bitval c0`; the correction is an `sbcs` chain with constants 1 / 2⁵²¹, not an additive `K = E−p`; and the written value has **no conditional at all** |
| **M-B** Mersenne end-around | **falsified** | no `extr`, no `lsr #9`, no 521-bit fold, no end-around `adc` from bit 521 into bit 0; the code does a full-width 9-limb `sbcs`/`sbc` subtraction |
| **M-C** neither | **holds** | the actual identity is the biased conditional subtraction in §3 |

M-A's *carry algebra* is the degenerate case (`c0 = F`, `c1 = c`, so `¬(c0∨c1) = ¬c1`), which is why it
looked applicable on arithmetic grounds alone. Its machine-side requirements are what fail. This is
exactly the distinction the pre-registration was written to force.

## 2. The first precise blocker is static

`src/tools/emit.rs:786` authorises the residue entry point for three tasks only:

```rust
pub const ALGEBRAIC_CLOSE_TASKS: &[&str] = &[
    "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",
    "arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT",
    "arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT",
];
```

`bridge_entry` (emit.rs:805–810) then selects `("add", false) => "BRIDGE_ADD_REF_TAC"`. The generated
file confirms it — `.bench/dropin/arm/proofs/bignum_add_p521.ml:7757`:

```
csat_mark "11 bridge" THEN BRIDGE_ADD_REF_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_521)) g
```

So there is **no rejection message to find in the emitted proof**: the planner is never called. The
pre-registration's "first precise rejection reason" had to be obtained by asking the planner directly
(§4), and it is a different message from the one I expected.

## 3. The machine, statically (38 words, `llvm-mc -disassemble -triple=aarch64`)

```
cmp   xzr, xzr                  ; forces C = 1
ldp   x5,x6,[x1]   ldp x4,x3,[x2]
adcs  x5,x5,x4     adcs x6,x6,x3        ; 8× adcs … + adc x13,x13,x4
...
subs  x4, x13, #512             ; d8 >= 512  <=>  A >= 2^521
csetm x4, hs
sbcs  x5, x5, xzr   and x4, x4, #0x200  ; subtract 1 (or 2^521 in the top limb)
sbcs  x6, x6, xzr   …  sbcs x12, x12, xzr   sbc x13, x13, x4
```

| inspection | evidence |
|---|---|
| sum telescope | nine limbs, all carry-in: `subs xzr,xzr,xzr` forces C=1, then 8×`adcs` + `adc`; base `E = 2^576`; one carry flag, carry-out discarded |
| top limb | bits 512–520 in d8; bit 521 tested as the 512-weight bit (`subs x4,x13,#512`), cleared in place with `and #0x200` / `sbc` — **no 521-bit fold** |
| correction | 8×`sbcs xN,xN,xzr` + `sbc x13,x13,x4`: subtract 1, or 2^521 |
| reduction identity | `A = x+y+1`; if `A ≥ 2^521` then `z = A − 2^521 = x+y−p`, else `z = A − 1 = x+y` |
| selector | **no `csel`/`ccmp`**; the flag enters as the borrow-in of the `sbcs` chain, and the mask is materialised in a register |

### The identity the machine actually justifies

For `H = 2^521`, `p = H − 1`, `0 ≤ x, y < p`, `A = x + y + 1`, and `c = [H ≤ A]`:

```
z = A − 1 − (if c then p else 0)
(x + y) MOD p = z
```

`0 ≤ z < p` holds: `c = 0` gives `A < H = p+1`, hence `x+y < p`; `c = 1` gives `z = x+y−p < p`. So
`MOD_UNIQ` applies with quotient `c`.

## 4. The planner's verdict on the real goal (verbatim)

`.bench/p521recon/add-p521-probe.log:101219–101226`:

```
PROBE_PLAN_ENTER hyps=24
TEKMERION_RESIDUE_CLOSE fallback=1 reason=BRIDGE_ADD_RESIDUE(sum): no unique first limb
LEVER modular-projection result=skipped reason=BRIDGE_ADD_RESIDUE(sum):_no_unique_first_limb
PROBE_PLAN_NONE
PROBE_EXN Failure("PROBE_PLAN_NONE")
PROBE_DONE
```

The matched limb records (`.bench/p521recon/add-p521-probe-hyps.log`) show why: **8 `SUMREC`, every one
with `cin=SOME`**, and **`CONSTREC count = 0`**. The first limb's equation is

```
HYP &2 pow 64 * &(bitval carry_s4) + &(val sum_s4) = &(val m_0) + &(val n_0) + &1
```

and `+ &1` matches neither `PAT_ADD1` (`+ bitval b`) nor `PAT_ADD_CONST0/1`, so no limb is recognised as
the chain start. The correction chain is 8–10 **`--`** equations with constants `0` and `512`, which
`bridge_add_match_const` does not match at all. The goal's right-hand side has no conditional, so there
is nothing for a selector check to accept or reject.

Both probe runs were capped at 12 G and finished in ~3 min each, peak RSS ~1.14 GB.

**Deviation, recorded:** the drop-in p521 file embeds an older `bridge.ml` and does not contain
`bridge_add_residue_plan`, so the probe reconstructs the identical end state (same words, goal,
accumulator indices and finalisation prefix) using the project's own `add_ref_probe.ml` pattern. The goal
and hypotheses are quoted verbatim above.

## 5. What integration would take

**Classification: (ii) gate + new certificate.** A gate-only change buys nothing: the planner returns
`None` and the dispatch falls back to the reference close.

1. **A new lemma** for the biased subtraction, e.g.

   ```
   !p H x y A z (c:bool).
     p = H - 1 /\ 0 < p /\ x < p /\ y < p /\
     A = x + y + 1 /\ (c <=> H <= A) /\
     z = A - 1 - (if c then p else 0)
     ==> (x + y) MOD p = z
   ```

   closed by `MOD_UNIQ` with quotient `c`.

2. **Recogniser extensions:** accept `+ &1` (a forced constant carry-in) as a chain start, and use the
   existing `PAT_SBC0`/`PAT_SBC1` correction patterns (`tools/bridge.ml:5350–5353`) — they exist but the
   add planner does not consult them.

3. Then emit p521 through the residue close and read `STAMP_INFERENCES` against **421,975,664** on the
   same strict, solver-free accounting.

**No inference reduction was measured in this task.** The staged 10× / 100× / 422× objectives are
untouched and remain objectives, not predictions.

## 6. What this buys, honestly

- The blocker is now **precise and cheap to act on**: a syntactic gap (`+ &1`) plus a missing certificate,
  not an arithmetic obstruction. The `2p ≤ E` question, which dominated the earlier discussion, is
  irrelevant for p521 — it was never the blocker.
- The reviewer's Mersenne hypothesis is **falsified by the instruction sequence**, not by argument. That
  is the value of the pre-registration: the alternative that looked most elegant was ruled out empirically
  before any implementation effort was spent on it.
- The most expensive single route in the group (42.03 % of 1,004,018,159) is now characterised at the
  level needed to write its certificate.
