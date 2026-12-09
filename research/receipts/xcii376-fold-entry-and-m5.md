# XCII.376 — the fold entry value, and M5 settled in the kernel

Task: T11.65.4 (TASK A) and T11.65.5 (TASK B), one HOL run covering both.
Branch `staging`, parent commit `9aa1eaa`. This receipt records (A) the rename
of the overloaded `z0` to `Z0` and (B) the kernel theorem `M5_EQUIVALENCE` that
replaces the spec gate's analytic `EQUIVALENT` label for mutation M5.

All numbers below are copied from the command output in this run; the resource
lines are the `cap.sh:` summaries.

---

## A. TASK A — `MONT_PROLOGUE_FOLD` binds its entry value as `Z0`

### A.1 The renamed theorem

`z0` already denotes the **low limb** in the entry-carry work
(`MONT_ENTRY_CARRY` in `tools/conservation_check.ml`, and `montgomery.rs`).  In
`MONT_PROLOGUE_FOLD` it was the fold's **entry value** `Z 0`.  The bound
variable is now `Z0` in the statement and in its `OUTER_SHIFT_FOLD`
instantiation.  Verbatim from the kernel run:

```
val MONT_PROLOGUE_FOLD : thm =
  |- forall B N q Z n Z0.
         0 < B /\
         Z 0 = Z0 /\
         B * Z 1 = Z0 + N * q 0 /\
         (forall k. 0 < k /\ k < n ==> B * Z (k + 1) = Z k + N * q k)
         ==> B EXP n * Z n = N * nsum {k | k < n} (\k. B EXP k * q k) + Z0
```

Report line:

```
MONT_PROLOGUE_FOLD hyps=0 stamp=[1; 2; 3]
```

The hypothesis is `Z 0 = Z0` — the **entry value**, which is *not* carry-in 0.
The previous wording conflated it with the separate `RADIX_FOLD` instance over
limbs `0..K-1`, whose own carry-in is 0.  `z0` remains only where it means the
low limb (`MONT_ENTRY_CARRY`), so the overload is gone.

### A.2 Consumers updated

- `tools/conservation_check.ml` — statement, `Z0` in the `SPECL` of
  `OUTER_SHIFT_FOLD`, and the D13 comment (which now names the two different
  carry-ins explicitly).
- `src/tools/arith_derive/library_fact.rs` — the fact's statement text is
  `!B N q Z n Z0. ... Z 0 = Z0 ... + Z0`; the test asserts `Z0` and asserts
  that the statement contains no `z0`.
- `TODO.md` T11.64.2 — "carry-in 0" corrected to: the `RADIX_FOLD` prefix
  instance's own carry-in is 0, and that is **not** the prologue fold's entry
  value `Z 0 = Z0`.
- `research/receipts/xcii367-mont-prologue-fold.md` — an appended correction
  (the original record is not rewritten).
- `research/CLAIMS.md` — **not changed**: it quotes neither the statement nor
  the "carry-in 0" phrase, so there was nothing to correct there.

---

## B. TASK B — `M5_EQUIVALENCE` in the kernel

### B.1 The theorem

Mutation M5 shortens the per-limb recurrence window from 16 to 15.  The theorem
that justifies calling the two bodies equivalent, derived from the aggregate
identity and the 15 recurrences (verbatim from the kernel run):

```
val M5_EQUIVALENCE : thm =
  |- forall B z zp x cc y c.
         0 < B /\
         cc 0 = 0 /\
         cc 16 = c /\
         (forall i. i < 15 ==> zp i + B * cc (i + 1) = z i + x i * y + cc i) /\
         nsum {i | i < 16} (\i. B EXP i * zp i) + B EXP 16 * c =
         nsum {i | i < 16} (\i. B EXP i * z i) +
         nsum {i | i < 16} (\i. B EXP i * x i) * y
         ==> zp 15 + B * cc 16 = z 15 + x 15 * y + cc 15
```

Report line:

```
M5_EQUIVALENCE hyps=0 stamp=[1; 2; 3]
```

(Here `zp` is the mutation's written limb `z'`; `z`, `x`, `cc` and `y` are the
other pre/post limb sequences and the multiplier.)

### B.2 Supporting facts, also `hyps=0 stamp=[1; 2; 3]`

```
M5_NSUM_SPLIT15 hyps=0 stamp=[1; 2; 3]
M5_EXP16 hyps=0 stamp=[1; 2; 3]
MULT_CANCEL_NONZERO hyps=0 stamp=[1; 2; 3]
PARTIAL_FOLD hyps=0 stamp=[1; 2; 3]
```

- `M5_NSUM_SPLIT15 : !f. nsum {i | i < 16} f = nsum {i | i < 15} f + f 15`.
- `M5_EXP16 : !B. B EXP 16 = B EXP 15 * B`.
- `MULT_CANCEL_NONZERO : !a b c. ~(a = 0) /\ a * b = a * c ==> b = c`.
- `PARTIAL_FOLD` is the additive-split telescoping over a prefix `n`:
  from `zp i + B * cc (i+1) = z i + x i * y + cc i` for `i < n`,
  `nsum {i<n} B^i zp_i + B^n cc_n = nsum {i<n} B^i z_i + (nsum {i<n} B^i x_i) y`.

`PARTIAL_FOLD` is a small induction rather than a `RADIX_FOLD`
instantiation on purpose: `RADIX_FOLD` derives its digit as the `MOD B`
residue and therefore needs `zp i < B`, which the M5 statement does not
provide.  The additive split is exactly what the M5 hypotheses give.

### B.3 Why no truncated subtraction is needed

The paper argument says "subtract the common part".  In `nat` that step would
have to establish `cc 15 <= zp 15 + B*c` first.  The kernel proof avoids it:
the partial fold gives `P + W*cc15 = Q + S*y` (with `W = B^15`), the aggregate
gives `P + W*zp15 + B^16*c = Q + W*z15 + (S + W*x15)*y`.  Rewriting the
aggregate's `Q + S*y` by the partial fold, cancelling the common `P`, using
`B^16 = B^15 * B` and factoring `W`, yields

```
B^15 * (zp 15 + B*c) = B^15 * (cc 15 + z 15 + x 15*y)
```

and `MULT_CANCEL_NONZERO` cancels `B^15` using `0 < B`.  Every intermediate is
an additive equality, so no `-` is ever taken.  The last step reorders
`cc 15 + z 15 + x 15*y` with `NUM_RING` and rewrites `cc 16` to `c` with the
`cc 16 = c` hypothesis.

---

## C. The spec gate: M5 before and after

Before T11.65.5, `tools/go_addmulvvw_concrete_gate.ml` carried M5 in an
`equivalent_mutants` table with an **argument** ("…by telescoping…") and
printed plain `EQUIVALENT`.  That is the label a mutation test must not take on
trust.

After this change, an equivalence is granted **only** from a table that cites a
kernel theorem (`proved_equivalent`), and M5 is:

```
EQUIVALENT(M5_EQUIVALENCE)
```

in the `MUTROW` classification, with the evidence line

```
EQUIVALENT (M5_EQUIVALENCE): M5 [tools/conservation_check.ml: M5_EQUIVALENCE (hyps=0, stamp=[1;2;3])]
```

The full `--mutate` run (exit 0):

```
MUTROW M1 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT recon=ACCEPT => REJECTED
MUTROW M2 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
MUTROW M3 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
MUTROW M4 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT recon=ACCEPT => REJECTED
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT recon=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M6 V0_falsifier=A V1_zero=A V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT recon=ACCEPT => REJECTED
MUTATE_RESULT: no defective survivors (6 mutants)
=== MUTATION_GATE_OK ===
```

### C.1 The negative M5-variant result

`--selftest-m5-variant` builds a deliberately inequivalent variant of M5 by
shortening the recurrence window to 14.  The window-14 body is **weaker** than
r2 (`r2`'s recurrence implies it), so every vector whose output is the true
16-limb output satisfies it: the vectors **cannot** kill it.  That is precisely
why the tool must not excuse it by vector agreement.  The regression asserts
the gate's actual guarantee — the variant is not granted the EQUIVALENT label:

```
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M5_window14 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => SURVIVOR (unproved equivalence)
EQUIVALENT (M5_EQUIVALENCE)
M5_VARIANT_RESULT: window-14 is inequivalent and is a SURVIVOR, not excused as equivalent
=== M5_VARIANT_OK ===
```

The mode exits 0 only because the variant is **not** excused; it exits 1 with
`M5_VARIANT_DEFECT` if the variant is labelled EQUIVALENT or if M5 is not
proof-backed.  Non-vacuity was checked by temporarily adding a bogus
`proved_equivalent` entry for `M5_window14`: the mode then printed

```
MUTROW M5_window14 ... real=ACCEPT => EQUIVALENT
M5_VARIANT_DEFECT: the window-14 variant was excused as EQUIVALENT
=== M5_VARIANT_DEFECT ===
```

and exited `rc=1`; the temporary entry was removed and both modes re-ran green
(as quoted above).

**Scope of the negative result.**  A weaker postcondition cannot be killed by a
vector whose values are a true program output, so `SURVIVOR (unproved
equivalence)` is the honest verdict for window-14, not a vector kill.  The
regression's claim is narrower and true: the classifier never converts an
unproved, inequivalent variant into EQUIVALENT.  A gate that did would be
passing what it cannot kill.

---

## D. Commands, resources and counts

`free -g` before the kernel run: `available = 100` GiB.

Kernel run (one process, capped, `-j1` semantics):

```
free -g
tools/cap.sh --timeout 1800 12G -- bash -c \
  'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/conservation.log 2>&1'
```

Tail of the report (all new facts and the pre-existing ones):

```
MONT_PROLOGUE_FOLD hyps=0 stamp=[1; 2; 3]
M5_NSUM_SPLIT15 hyps=0 stamp=[1; 2; 3]
M5_EXP16 hyps=0 stamp=[1; 2; 3]
MULT_CANCEL_NONZERO hyps=0 stamp=[1; 2; 3]
PARTIAL_FOLD hyps=0 stamp=[1; 2; 3]
M5_EQUIVALENCE hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
```

Resource line:

```
cap.sh: group=2330920 rc=0 sampled_group_peak_rss_kb=250172 max_process_vmhwm_kb=238264
```

Rust tests (`tools/cap.sh --timeout 2400 8G -- cargo test --offline --lib`):

```
test result: ok. 778 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2344923 rc=0 sampled_group_peak_rss_kb=1608096 max_process_vmhwm_kb=1745244
```

Clippy (`tools/cap.sh --timeout 2400 8G -- cargo clippy --offline --all-targets -- -D warnings`):

```
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.48s
cap.sh: group=2346172 rc=0 sampled_group_peak_rss_kb=1887028 max_process_vmhwm_kb=882388
```

Spec gate `--mutate` (resources for the gate process):

```
cap.sh: group=2349222 rc=0 sampled_group_peak_rss_kb=70760 max_process_vmhwm_kb=70760
```

Spec gate `--selftest-m5-variant`:

```
cap.sh: group=2348981 rc=0 sampled_group_peak_rss_kb=67496 max_process_vmhwm_kb=67784
```

`tools/montredc_check.ml` was **not touched** (sealed, `49e7cd90…`).

### Files changed

```
tools/conservation_check.ml
tools/go_addmulvvw_concrete_gate.ml
tools/run_go_addmulvvw_concrete_gate.sh
src/tools/arith_derive/library_fact.rs
research/receipts/xcii367-mont-prologue-fold.md   (append-only correction)
research/receipts/xcii376-fold-entry-and-m5.md    (this file)
TODO.md                                           (T11.64.2 wording, T11.65.4, T11.65.5)
```
