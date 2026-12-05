# XCII.130 — outer-loop composition and the ARM `madd` diagonal (T11.26.1, T11.21.7 extension)

**Outcome in one line.** The inner loop summary is now composed into the
enclosing outer loop. The positional weight is **derived from the decoded
addresses**: `bignum_madd` accumulates product diagonals, so the two inner
operand indices sum to the outer counter (`i + j = k`) and every contribution is
weighted by `B^k`. The outer certificate's premises are the inner summary and
the outer transition; it records the accumulator and carried channels. Four new
tests pass; the six anchors are byte-identical; the full suite is green; clippy
is clean. `madd` still **refuses** at a later, precise fact: the terminal range
condition and the kernel instantiation of the composed relation against the
stated postcondition. No judge `OK` is claimed and the ledger is untouched at
253 accepted.

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          50          30           0          45          75
Swap:            125           9         115
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45          32           0          47          79
Swap:            125          15         110
```

Cap = `min(12 GiB, available/3)` = `min(12, 25)` = **12 GiB** before and
`min(12, 26)` = **12 GiB** after. Every build, test and clippy run went through
`tools/cap.sh 12G --`; every emit through `tools/cap.sh --timeout 300 4G --`,
one process at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

No network, no HOL build, no proof ran, no evaluator ran. `.bench/` artefacts are
not committed.

---

## 2. The outer loop as a region contract

`cfg::build` on the real ARM `bignum_madd` slice (`arm/generic/bignum_madd.S`,
`llvm-objdump -d`) yields two loops. The outer loop header is `0x10`, its latch
`0x88`, its counter `X9` (unit `add x9,x9,#1` at `0x80`, test `cmp x9,x0` at
`0x84`, back edge `b.lo` at `0x88`). The inner loop header is `0x50`, its latch
`0x70`, its counter `X10` (`subs x10,x10,#1` at `0x6c`, back edge `b.ne` at
`0x70`). The inner region is a strict subset of the outer region.

`OuterLoopContract::from_decoded` takes both bounds from
`LoopBound::from_decoded` (decoded counter + CFG cycle; a non-unit or absent
update is refused) and derives:

| Field | Value | Source |
| --- | --- | --- |
| outer counter / extent | `X9` / `P` | `add x9,x9,#1`; test `cmp x9,x0` |
| inner counter / extent | `X10` / `N` | `subs x10,x10,#1`; branch `b.ne` |
| destination index | `X9` | `str x6, [x1, x9, lsl #3]` at `0x74` |
| accumulator words | `x6`, `x7`, `x8` | destinations of `adds`/`adcs`/`adc` in the inner region |
| carried across the back edge | `x6`, `x7`, `x9` | read before first write in one outer pass, and written |

`x8` is part of the inner accumulator window but is re-initialised by
`ldr x8,[z,k]` at the top of every pass, so it is **not** carried across the back
edge; the carried carry pair is `(x6, x7)` and `x9` is the outer index.

---

## 3. The index relationship is derived, not assumed

The routine does **not** walk rows (fixed `i`, varying `j`). It accumulates
**product diagonals**. From the decoded addresses, written as a small affine
limb tracker over the straight-line setup `0x10..0x50`:

```
0x34  subs  x10, x12, x11        inner entry t0 = x12 - x11
0x3c  lsl   x14, x11, #3   }  x pointer = x + 8*(x11), post-incremented by 1
0x40  add   x14, x14, x3   }
0x44  sub   x15, x9, x12   }  y pointer = y + 8*(x9 - x12)
0x48  lsl   x15, x15, #3   }
0x4c  add   x15, x15, x5   }
```

Inside the inner loop, at current counter `t = x10`:

```
0x50  ldr x11, [x14], #8          x index = x11 + (t0 - t)      = x12 - t
0x54  ldr x12, [x15, x10, lsl #3] y index = (x9 - x12) + t
```

so

```
operand_left  = x12 - x10
operand_right = x9 - x12 + x10
sum           = x9                      (the inner counter cancels)
```

The decoded store `str x6,[x1,x9,lsl #3]` fixes the destination index to the
same outer counter. Therefore the positional weight of outer pass `k` is `B^k`,
and each product `x[i] * y[j]` sits at `B^(i+j)` with `i + j = k`. This is
recorded as `OuterIndexRelation { dest_index, store_base, operand_left,
operand_right, sum, positional_exponent = "x9", outer_region_blocks,
inner_region_blocks }` and re-checked by `check`.

The four required tests (all in `tests/tools_arith_derive.rs`, against this real
decoded slice):

- `the_outer_index_relationship_is_derived_from_the_decoded_addresses` — asserts
  `sum = x9`, `operand_left = x12 - x10`, `operand_right = x9 - x12 + x10`, and
  that the two indices move in opposite directions (a row-wise order would freeze
  one).
- `the_inner_summary_is_a_premise_of_the_outer_certificate` — the premise is
  present and equals the inner relation; deleting it is refused with
  `InnerSummaryMissing`; the outer transition is the other premise.
- `the_outer_certificate_records_the_positional_weight` — exponent `x9`,
  `render() = "B^x9"`, operand sum `x9`, accumulator `[x6,x7,x8]`, carried
  `[x6,x7,x9]`, and each contribution rendered under `B^x9`.
- `an_outer_counter_without_a_certified_bound_is_refused` — a non-unit outer
  stride (`add x9,x9,#2`) is refused with `UncertifiedBound { counter: "x9" }`.

---

## 4. The composed outer relation and certificate

Let `C_k = x6@k + B*x7@k` be the carry at outer pass entry. Between passes the
code loads `z_old[k]`, adds it and the inner diagonal `P_k`, stores the low word,
and shifts the carry. The decoded per-pass transition is therefore

```
B*C_{k+1} - C_k - z_old[k] - P_k + z_new[k] = 0
```

which is represented exactly in `Z[B]` as

```
-B*x7@0 - x6@0 + B*x6@1 + B^2*x7@1
  - x1[x9] + x1[x9]' - P_k = 0
```

with `x1[x9]` the destination limb read and `x1[x9]'` the limb stored (both
derived from the store base register and the outer counter). The two carry pairs
are **weighted fronts**: `c_next + B*c_self = 0` for both `x6` (`B + B*(-1) = 0`)
and `x7` (`B^2 + B*(-B) = 0`). Summing with weight `B^k` telescopes them:

```
Σ_{k<P} B^k (B*C_{k+1} - C_k) = B^P * C_P - C_0
```

and the certificate records the result

```
B^P*x6@P + B*B^P*x7@P + Σ_{k<P} B^k z_new[k]
  = C_0 + Σ_{k<P} B^k z_old[k] + Σ_{k<P} B^k P_k
```

which is exactly `B^P * carry + lowdigits(z_new, P) = z_old + x*y` once
`Σ_k B^k P_k = a*b`. The emitted render (from the real slice) is:

```
2 EXP (64 * P) * x6@P + B*2 EXP (64 * P) * x7@P
  + seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]') P
 = x6@0 + B*x7@0
  + seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]) P
  + seq_sum (\x9. 2 EXP (64 * x9) * seq_sum (\k. (x11 k * x12 k)) N) P
```

`WeightedSummationCertificate::check` re-splits the weighted fronts and rebuilds
the result; `OuterCompositionCertificate::check` additionally requires the inner
summary to replay, requires both premises (inner summary, outer transition) to be
recorded, and requires the recorded exponent to be the derived outer index. The
weight `B^k` is a typed atom (`WeightedPartialSum` / `WeightedBoundary`), not a
fabricated `Z[B]` polynomial, because the outer bound `P` is symbolic.

---

## 5. The `madd` attempt: precise obstruction

The refusal was emitted twice with the final binary; stdout is byte-identical and
the refusal is byte-identical apart from the `cap.sh` process-group trailer.

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/xcii130/madd/emit1.txt
rc=1
$ cmp <(sed 's/cap.sh: .*//' stderr1) <(sed 's/cap.sh: .*//' stderr2)
refusal byte-identical apart from the cap trailer
$ sha256sum .bench/xcii130/madd/refusal3.txt
e94790e7fcc83934d961cbc55d203b3b81b7c883c5e82c1b5e9a7c864597f606  refusal3.txt
$ wc -c .bench/xcii130/madd/refusal3.txt
2378
```

The refusal now reports the composed outer relation and the channels:

```
the inner summary composes into the outer loop (counter X9) with the derived
positional weight B^x9 (operand indices `x9`, so `B^(i+j)`):
`2 EXP (64 * P) * x6@P + 2 EXP 64*2 EXP (64 * P) * x7@P + seq_sum (...) P
 = x6@0 + 2 EXP 64*x7@0 + seq_sum (...) P + seq_sum (... seq_sum (\k. (x11 k * x12 k)) N) P`;
accumulator channels [x6, x7, x8], carried [x6, x7, x9]; the inner summary is a
premise of the outer certificate and the outer transition is the other (T11.26.1).
```

Because the routine still refuses, `combine-answer-and-setup.py` and
`run-answers.sh` were **not** run: there is no answer file, no judge verdict and
no `PROFILE` line to quote. The exact missing facts, in order:

1. **Terminal range condition.** The weighted endpoint is `B^P * C_P`; the
   postcondition returns only the low carry word, so the top overflow
   `c_{p-1}` must be zero. The inner defect operator already states
   `A + x*y < B^3`; it is **stated, not proved**, so the endpoint cannot yet be
   reduced to the returned `C_RETURN`.
2. **Inner extent is the diagonal length, not `N`.** The decoded inner bound is
   `b - a` (`subs x10,x12,x11`), which depends on the outer pass. The summary
   carries a free symbolic extent `N`; instantiating it per outer pass is still
   an obligation.
3. **Kernel instantiation.** The composed relation is not yet instantiated as a
   HOL theorem against `bignum_madd_mc` and the stated postcondition
   `lowdigits (a*b+c) p`, so no tactic/answer is emitted.

x86 `madd` still refuses earlier, at the trimmed-constant exit offset
(`ret` at `0x8e`, stated `pc + 0x84`, T11.21.8), and was not re-attempted.

---

## 6. Non-regression

### 6.1 Six anchors byte-identical

Re-emitted from `.bench` with the final `target/debug/emit` / `target/debug/emit_x86`,
one capped process at a time:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206
```

Each is `cmp`-identical to the XCII.129 snapshot under `.bench/xcii130/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

### 6.2 Full suite

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline
...
test result: ok. 78 passed; 0 failed; 0 ignored;    (tools_arith_derive)
...
test result: ok. 8 passed; 0 failed; 1 ignored;     (doc tests)
cap.sh: group=1718741 rc=0 ...
```

Aggregate over every test invocation: **1192 passed, 0 failed, 7 ignored**;
rc = 0; no `FAILED` line and no `panicked at`. The ledger test
`accepted_count_matches_the_verdict_csvs` ran and passed, so the ledger is
untouched at **253 accepted**.

### 6.3 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.54s
cap.sh: group=1717983 rc=0 ...
```

No warning was emitted.

---

## 7. Files touched

- `src/tools/arith_derive.rs` — `LimbIndex`, `OuterIndexRelation`, the decoded
  address tracker, `OuterLoopContract`, the weighted telescope
  (`WeightedSummationCertificate`), `OuterCompositionCertificate`,
  `compose_outer`; new `ValueTerm` atoms `WeightedPartialSum`,
  `WeightedBoundary`, `MemoryElement`.
- `src/tools/emit.rs` — the `VarArith::Madd` branch reports the composed outer
  relation (shared path only; no new renderer). The six anchors are unchanged.
- `tests/tools_arith_derive.rs` — the four new tests on the real decoded slice.
- `research/receipts/xcii130-outer-composition.md` (this file),
  `TODO.md`, `CHANGELOG.md` `[Unreleased]`.
- Not touched: the ledger/aggregates, `REPORT.md`, `.bench/s2n-bignum-bench/**`,
  evaluator/setup/objects, `xcii58-madd-shifts.md`, README, tags.
