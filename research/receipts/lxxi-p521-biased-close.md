# LXXI — P-521: the biased-subtraction certificate and the seeded recogniser close the real goal

- **Date:** 2026-11-30
- **Branch:** `staging`, HEAD `38f4ea9` + this change. No tracked file modified. Work under
  `.bench/p521recon/dev/` (git-ignored). Orchestrator re-ran the probe and the prefix measurement itself.
- **Pre-registration:** `research/protocols/p521-residue-preregistration.md` (committed at `af09288`,
  before the trace was opened) and the reconnaissance receipt `lxx-p521-recon.md` (M-C, biased conditional
  subtraction).
- **Result:** the residue planner now recognises the P-521 shape, applies the new certificate, and **closes
  the original goal** at `aconv = true` with axioms 3 → 3. The bridge step costs **43,194** inferences
  (41,782 recognition + 44 close) where the shipped reference route spends the bulk of **419,098,370**.

## 1. The mathematics (P0, P1) — all kernel-checked, 0 hypotheses

| lemma | statement (abbreviated) | hyps | inferences |
|---|---|---:|---:|
| `BIASED_RESIDUE_SUB` | `1<H ∧ p=H−1 ∧ x<p ∧ y<p ∧ A=x+y+1 ∧ (c ⟺ H≤A) ∧ z = A−1−p·bitval c ⟹ (x+y) MOD p = z ∧ z<p` | **0** | 103,439 |
| `BIASED_RESIDUE_SUB_FST` | same, first conjunct only (so the fold can `MATCH_MP_TAC`) | 0 | corollary |
| `BIASED_BORROW_A2` | `1<H ∧ p=H−1 ⟹ bitval(~c) + H·bitval c = 1 + p·bitval c` | **0** | 8,408 |
| `BIASED_TOP_TEST` | for `L < 2^512`, `d8 < 2^64`, `A = L + 2^512·d8`: `2^521 ≤ A ⟺ 512 ≤ d8` | **0** | 24,539 |
| `BIASED_TOP_TEST_521` | the same at the concrete radix | 0 | 1,899 |
| `SBC_ACC_NUM_0_CONST`, `SBC_ACC_NUM_CONST`, `IFF_CHAIN` | the constant-borrow accumulator identities | 0 | load-time |

Axioms 3 before and 3 after. `H`, `p` and `E` are separate parameters everywhere; nothing in the
certificate mentions 521, 576 or p521.

`BIASED_BORROW_A2` is the reviewer's identity and it is exactly what the machine computes:
`bitval(¬c) + H·bitval(c) = 1 + p·bitval(c)` — the top-limb mask supplies `H·bitval c` and the borrow-in
supplies `bitval(¬c)`.

## 2. The recogniser (P2–P3) — structural, not field-specific

Section 11b of the dev `bridge.ml` (`.bench/p521recon/dev/bridge.ml`, +605 lines, all new; the tracked
`tools/bridge.ml` is untouched):

1. **Seeded addition chain.** `PAT_ADD_SEED1` plus `bridge_add_match_sum_seeded` / `bridge_add_order_seeded`
   / `bridge_add_fold_recs_seeded` accept a chain whose first limb carries a **proven constant** seed and
   keep the seed's `bitval` in the fold — the chain abstraction becomes
   `X + Y + bitval(c_in) = S + E·bitval(c_out)` with an explicit initial carry, as proposed. No task name
   and no field literal appear in the section (verified by grep for `521`, `6864797`, `bignum_add_p521`
   over the added block: **no hits**).
2. **SBC correction reconstruction.** The `--`-shaped equations are matched into
   `S + E·bitval(bz) = H·bitval(c) + Z + bitval(¬c)` — i.e. the machine's `z = A − 1 − p·bitval c` is
   recovered from the accumulator equations, not assumed.
3. **Top-limb identification.** `c` is identified through `BIASED_TOP_TEST`: the compare limb's borrow-out
   is the correction chain's borrow-in, and the radix test flips it to `H ≤ S`.
4. **The close** is `BIASED_RESIDUE_SUB` instantiated at the goal's own `H` and `p`.

## 3. The seven obligations (P4)

Printed by the probe from the actual goal, after the close:

```
CHECK O1 OK 9-limb telescope M+N+bitval T = S + E*bitval c8 (seed=+1)
CHECK O2 OK E=2^576; guard 2*p<=E holds, so the top carry is forced 0
CHECK O3 OK K*B <= S <=> K <= d8 <=> ~b, with K*B = H = p+1 and B the top-limb weight
CHECK O4 OK correction borrow-in is the compare's borrow-out; polarity ~b <=> K<=d8
CHECK O5 OK S + E*bitval bz = H*bitval c + Z + bitval(~c) from the -- equations
CHECK O6 OK Z = S-1-p*bitval c is a natural number, so no underflow
CHECK O7 OK goal closed at the original statement (M+N) MOD p = written value
```

`PROBE_CLOSE_CONCL` is the original statement, `PROBE_STATEMENT_ACONV true`, axioms 3 → 3.

## 4. The measurement (P5)

Same goal, same tactic prefix, one assembly:

| quantity | measured |
|---|---:|
| prefix (machine execution, digitisation, finalisation) | **2,655,167** |
| recognition (building the residue plan) | **41,782** |
| close (applying the certificate) | **44** |
| **bridge step total** | **43,194** |
| derived task-only on this assembly (prefix + bridge) | **2,698,361** |
| shipped task-only, reference route (`l-p3a`) | 421,975,664 |
| **ratio** | **156.4×** |
| shipped `E` bucket = finalisation + bridge (SAT) | 419,098,370 |

The two rows that are **measured** are the prefix and the bridge step; the task-only figure is their sum
and the ratio follows from it. The comparison baseline is the shipped assembly's measured task cost, and
the two assemblies share the same tactic prefix (the probe was built from the generated file's own
prefix), which is what makes the subtraction meaningful.

**Pre-registered staged targets:** functional — *met* (the goal closes). Initial breakthrough
(≤ 42,197,566) — **met on this assembly** by a wide margin. Strong breakthrough (≤ 4,219,756) — **met on
this assembly**. Stretch (≤ 1,000,000) — **not met**: 2.70 M is 2.7× above it. Targets are unchanged.

## 5. What is *not* done, and what it would take

- **The emitter gate is untouched.** `ALGEBRAIC_CLOSE_TASKS` still contains only the three p25519 tasks,
  so a normal `run_gen.sh` build still emits the reference route for p521. Enabling it is P7 and requires
  regenerating the 27 answer fixtures (`tools/bridge.ml` is inlined into all of them) and re-stamping.
- **No shipped-assembly number.** The 2,698,361 is measured on the probe assembly. The generated proof
  inlines the bridge *inside* the answer expression, so routing its bridge step to the new entry point
  needs the emitter to emit that entry point — i.e. the same P7 change. The earlier attempt to do it by
  text substitution failed for a real reason worth recording: the drop-in p521 file assembled on
  2026-11-29 08:07 inlines a **stale** bridge snapshot that predates `BRIDGE_ADD_RESIDUE_ALG_TAC`, so the
  name is unbound in it. A regenerated file (392,316 B) does contain the current bridge.
- **Support-library cost is not yet netted.** The new lemmas cost ~138 k inferences once, at library build
  time; that is 0.03 % of the 419 M saved but it is not free and must be recorded in the strict total.
- The recogniser's 41,782 inferences per goal are paid on every use; they are 0.01 % of the old route but
  they are the largest remaining part of the new bridge step, and the certificate itself (103,439) is
  heavier than it needs to be.

## 6. Honest reading

This is the first demonstration that the arithmetic certificate mechanism transfers **beyond the
Curve25519 family**, and it transfers to the largest single route in the group (42.03 % of 1,004,018,159).
The mechanism that made it work is the one the reconnaissance found, not the one that was expected:
a **biased conditional subtraction**, not a Mersenne fold and not the two-carry fold.

The remaining engineering is integration, not research: emit the entry point, regenerate the fixtures, and
re-measure on the shipped assembly. Until that is done, the 156× belongs to the probe assembly and must
be labelled as such.
