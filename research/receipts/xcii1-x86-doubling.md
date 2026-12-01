# XCII.1 — x86 doubling: classifier works, close does not (fail-closed)

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Goal:** extend the shape-routed doubling mechanism from ARM (6/6) to x86 (the six
  `x86.bignum_double_*` tasks), the reviewer's P1 "complete doubling across both ISAs".
- **Outcome:** **classifier and routing built; 0 of 6 x86 doubles accepted.** The gap is the
  *close*, not routing. The emitter now classifies an x86 double and refuses it (fail-closed)
  rather than emitting an answer that cannot be proved. Coverage stays **42/898** (ARM only);
  no x86 acceptance is claimed.

## What was built

`src/tools/shape.rs` gains `classify_x86` and `x86_route`: a structural classifier over the decoded
x86 slice (Intel syntax, dest-first) that recognises the same D1–D4 forms without any routine name or
curve constant — self-addressed `add/adc` chains, `sub/sbb` correction (D2), `and`-mask (D4),
`btr`/add-constant top-bit fold (D1), and `shl`/`shld` shift doubling (D3). Five unit tests cover it.
`src/tools/emit.rs::build_x86` runs the classifier for a `NatMul2` postcondition and prints
`ROUTE class=…`, then refuses.

All six x86 doubles classify correctly:

```
x86.bignum_double_p25519  ROUTE class=D1 correction=add-constant-top-bit selector=cmov operands=equal limbs=4
x86.bignum_double_p256    ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=4
x86.bignum_double_p256k1  ROUTE class=D3 correction=single-constant    selector=cmov operands=same-shifted limbs=4
x86.bignum_double_p384    ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=6
x86.bignum_double_p521    ROUTE class=D4 correction=carry-in-threshold-mask selector=none operands=equal limbs=9
x86.bignum_double_sm2     ROUTE class=D2 correction=subtract-modulus  selector=none operands=equal limbs=4
```

Each then prints `ROUTE_REASON reason=x86-doubling-close-not-established` and exits 1.

## Why the close fails (three attempts on x86 p25519)

| close | used by | result on x86 double p25519 |
|---|---|---|
| `BRIDGE_ADD_REF_TAC` | ARM D2–D4 (SAT/reference) | `CSAT: cadical did not report UNSAT, exit 10` — SAT model found |
| `BRIDGE_ADD_REF_ALG_TAC` | ARM D1 (algebraic residue) | residue plan falls back; aggregate fallback fails `linear_ineqs: no contradiction` |
| `BRIDGE_ADD_TAC` | the older direct add-split | `CSAT: cadical did not report UNSAT, exit 10` — SAT model found |

Two independent SAT closes report the obligation *satisfiable*. That is the signature of a
state-model gap, not a routing error: the emitted x86 self-addressed doubling chain
(`add r8,r8; adc r9,r9; adc r10,r10; adc r11,r11`) is not fully constrained, so the SAT instance has a
model. The emitted accumulate set for p25519 is `[2, 13, 14, 15, 16]`, which does not cover the
`adc r9,r9` / `r10,r10` / `r11,r11` doubling steps. The ARM residue close is also shaped to the ARM
`movz` top-bit + add-constant correction, not the x86 `mov eax,const` + `add/adc` + `btr` + `cmovb`
form. So the ARM closes are state-shaped, not architecture-general.

This is a precise, useful negative: the routing thesis holds (the classifier finds the structures on
both ISAs), but the *proof economy* does not transfer for free — the x86 simulation/carry model for a
self-addressed doubling chain has to be established before any x86 double can close.

## Fail-closed, not silent

`emit_x86` on any x86 double now prints the class and refuses; it never emits an answer that would
fail at proof time. The x86 `add`/`sub`/`neg` path is unchanged (`post_simulation_x86` was refactored
to share `insert_neg_cf_rewrite`, which is behaviour-preserving; the else branch is the same code).

## Validation

- `cargo test --offline --lib -- shape::tests` → 11 passed (incl. the 5 x86 classifier tests).
- `emit_x86` for each of the six x86 doubles → `ROUTE class=…` then the refusal above.
- ARM acceptance and the D1–D4 ARM results are untouched.

## Next (concrete)

Either (a) extend the x86 simulation so a self-addressed `add/adc` doubling chain accumulates its
carries, then retry `BRIDGE_ADD_REF_TAC`; or (b) extend `bridge_add_residue_plan` to recognise the x86
`mov eax,const` + `add/adc` + `btr`/`and`-mask + `cmovb` correction. (a) is the smaller first step.
Only then can x86 doubling be re-attempted under a fresh seal.
