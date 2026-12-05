# XCII.138 — trying to close ARM `bignum_madd` with the decoded extent (T11.26.1 / T11.7.1)

**Task.** XCII.137 settled the *mathematics* of the `madd` window: the top word is
propagated (`V_k = c·B + h = A_k div B`), and `A < B³` follows from the real
premises `V_{k-1} < B²`, `z_k < B`, `N_k ≤ min(m,n)`, `P_k < B²`. This receipt
threads those premises into the range rule and into the composed invariant, then
**attempts the close** on `arm.bignum_madd.BIGNUM_MADD_CORRECT`.

**Verdict: it does not close.** The range fact and the accumulated relation are
now derived, replayed, and identified (`V_k = c·B + h`, `V_{p-1} ∈ {0,1}`). What
remains is the **kernel instantiation** of the composed memory-summed positional
relation against the postcondition `lowdigits (a*b+c) p` and the carry return.
The shared emit path has no kernel emitter for that relation shape, so `emit`
still refuses. **The blocker is proof plumbing, not mathematics.** No judge `OK`
is claimed and both `madd` rows stay `superseded` (T11.7.1).

---

## 1. Environment

`free -g` before the work (required by AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          34          51           0          38          90
Swap:            125          32          93
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          52           0          38          89
Swap:            125          31          94
```

Cap = `min(12 G, available/3) = min(12 G, 30 G) = 12 G`. Every build/test/clippy
and every `emit`/anchor run went through `tools/cap.sh`, one process at a time:
8 G for cargo build/test/clippy, 4 G for `emit`/anchors — both below the cap and
never raised mid-run. Disk (≥ 3 GB required):

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

No HOL build; no network.

---

## 2. Threaded premises (requirement 1)

The inner pass for outer index `k` runs from the decoded `csel` start/stop:

```
start = max(0, k+1-n)     (csel x11, x11, xzr, hs)
stop  = min(k+1, m)       (csel x12, x11, x2, lo)
N_k   = stop - start      (subs x10, x12, x11)
```

So `N_k` is the number of pairs `(i,j)` with `i+j=k`, `i<m`, `j<n`, and

```
N_k ≤ min(m,n) ≤ (m+n)/2 ≤ p/2 ≤ (B-1)/2       (m+n ≤ p, p a 64-bit word count)
```

This replaces XCII.136's loose `N < B`. The new typed capability is
`src/tools/arith_derive/range.rs`:

- `DiagonalExtent { left_limbs, right_limbs }` with `start(k)`, `stop(k)`,
  `products(k)`, `bound() = min(m,n)`, `widest(p)`, `fits(p)` and
  `respects_bound(p)` (the last recomputes `N_k ≤ min(m,n) ≤ (m+n)/2`, it is not
  asserted).
- `RangeFact::diagonal_extent(quantity, extent)` — the extent premise
  `N ≤ min(m,n)`.
- `RangeFact::uniform_diagonal(quantity, base_bits)` — the uniform bound
  `(B-1)/2`, derived from the chain above.
- `RangeObligation::madd_decoded_window(base_bits, extent, passes)` — the same
  `A < B³` obligation with `N ≤ min(m,n)` threaded in; it refuses with
  `RangeRefusal::ExtentExceedsWidth` when `m+n > p` (the routine then drops the
  high diagonals, so the window argument does not apply).
- `madd_carried_window` now builds its iteration premise from
  `uniform_diagonal` rather than a bare constant, so the worst-case bound is the
  same derived chain, not a loose assumption.

For the emitted program the guard is exactly the postcondition's `val m + val n
<= val p`, which is what licenses `N_k ≤ (B-1)/2`.

### 2.1 Numeric check (`B = 2^64`)

```
B² - 1              =  340282366920938463463374607431768211455
(B - 1)/2           =    9223372036854775807
derived_max         = 3138550867693340381917894711603833208060401094268872032255
B³ - 1              = 6277101735386680763835789423207666416102355444464034512895
residue (B³-1)-max  = 3138550867693340381917894711603833208041954350195162480640  = (B³-B)/2
```

The decode-time `emit` attempt reproduces this residue verbatim:
`the corrected carried-window 'A < B^3' replays Proved (residue
3138550867693340381917894711603833208041954350195162480640)`.

---

## 3. The invariant (requirement 2)

The outer pass update is the floor/remainder split of §2.1 of XCII.137:

```
A_k     = V_{k-1} + z[k] + P_k,     P_k = Σ_{i+j=k} x_i y_j
z'[k]   = A_k mod B,                V_k = A_k div B
```

with `V_{-1} = 0`. Weighting the per-pass transition by `B^k` and telescoping
(the shared `compose_outer` path) gives the accumulated relation

```
Σ_t z'[t]·B^t + B^p·V_{p-1} = Σ_t z[t]·B^t + Σ_{i,j} x_i·y_j·B^{i+j}
```

The propagated top word is identified by `OuterComposition::propagated_carry()`
(`src/tools/arith_derive/eliminate.rs`): the carried pair at the outer back edge
is `(x6, x7)` and the inner top word `x8` is promoted into `x7` by
`mov x6,x7; mov x7,x8`, so

```
V_k = x7·B + x6        (rendered `2 EXP 64*x7 + x6`)
```

and the weighted relation's carried endpoint is
`B^P·x6@P + B·B^P·x7@P = B^P·V_{p-1}`. The emit log shows exactly this endpoint:

```
2 EXP (64 * P) * x6@P + B*2 EXP (64 * P) * x7@P
+ seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]') P
= x6@0 + B*x7@0
+ seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]) P
+ seq_sum (\x9. 2 EXP (64 * x9) * seq_sum (\k. (x11 k * x12 k)) N) P
```

The terminal carry is derived by `terminal_carry_max(extent, passes, base_bits)`:
with `R = a*b + z < B^{m+n} + B^p ≤ 2·B^p`, `floor(R/B^p) ∈ {0,1}`. The routine
returns `x0 = l = x6`, which after the promotion is the low word `h` of
`V_{p-1}`; because `V_{p-1} < B` that low word *is* the whole carry, matching the
archived postcondition `2 EXP (64*val p) * val(C_RETURN) + bignum_from_memory(z,p)
= a*b+c`.

---

## 4. The close attempt (requirement 3)

Problem materialised (local, no network):

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii138/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
```

`query.txt` (the archived ARM postcondition) and `setup.ml` were written under
`.bench/xcii138/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/`.

Emit attempt (capped, as specified):

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii138/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
REFUSED at close: ...
cap.sh: group=1992555 rc=1 ...
```

**No `answer.txt` is produced** (`rc=1`), so `combine-answer-and-setup.py` and
`run-answers.sh` were deliberately not run: there is no answer to combine or
evaluate. Running the evaluator on an absent/empty answer would not be an `OK`
and would not be a `PROFILE`; it would only record a blank.

### 4.1 The exact remaining step

The refusal now ends with the derived facts, not a vague "needs a template":

```
... the corrected carried-window `A < B^3` replays Proved (residue
3138550867693340381917894711603833208041954350195162480640) under V < B^2,
z < B, N <= min(m,n) <= (B-1)/2 and P < B^2; the propagated carry is
`V_k = 2 EXP 64*x7 + x6` (`x7` promoted from `x8`); under `m + n <= p` the
terminal `V_(p-1) = floor(R/B^p)` is in {0,1}. The close still refuses at the
kernel instantiation: the shared path emits the composed relation but has no
kernel emitter for the memory-summed positional relation, so it cannot yet
instantiate it against `lowdigits (a*b+c) p`. The blocker is proof plumbing,
not the mathematics ...
```

Concretely, the remaining step is to emit and certify a HOL tactic that:

1. proves the per-pass invariant by induction over the outer counter `X9` using
   the derived window `A < B³` (already replayed `Proved`), with the inner
   summary as the induction hypothesis;
2. discharges the terminal `V_{p-1} ∈ {0,1}` under the guard `val m + val n ≤
   val p` (derived by `terminal_carry_max`);
3. rewrites `bignum_from_memory (z, val p)` to `lowdigits (a*b+c) (val p)` and
   `C_RETURN` to the terminal word, reproducing the archived postcondition.

Steps (1) and (2) are now mathematical values from typed data. Step (3) — the
kernel instantiation of a **memory-summed positional relation**, with the
`seq_sum` of products under `B^(i+j)` and the destination arrays on both sides —
is the shared emitter that does not exist. This is **proof plumbing**, not a
missing theorem.

---

## 5. Code change and tests

New/changed (all under allowed paths):

| file | change |
|---|---|
| `src/tools/arith_derive/range.rs` | `DiagonalExtent`, `RangeFact::{diagonal_extent,uniform_diagonal}`, `RangeObligation::madd_decoded_window`, `terminal_carry_max`, `RangeRefusal::ExtentExceedsWidth`; `madd_carried_window` now uses the derived uniform bound |
| `src/tools/arith_derive/eliminate.rs` | `PropagatedCarry` and `OuterComposition::propagated_carry()` |
| `src/tools/arith_derive/exact_int.rs` | exact `div_floor` (nonnegative operands) for the terminal carry |
| `src/tools/arith_derive/mod.rs` | exports the new range items |
| `src/tools/emit.rs` | the shared `madd` path replays the corrected window and identifies the propagated carry; refuses with the exact remaining step (no bespoke renderer) |
| `tests/tools_arith_derive.rs` | five tests, below |

Five new tests:

| test | what it pins |
|---|---|
| `the_decoded_diagonal_extent_is_bounded_by_min_m_n` | `N_k` from `start`/`stop` equals the pair count, `widest(p) = min(m,n)`, `respects_bound` |
| `the_madd_decoded_window_threads_the_real_extent` | `N ≤ min(2,3)=2` gives `3B²+B-4`, tighter than the uniform bound, both replay `Proved` |
| `an_extent_wider_than_the_result_is_refused` | `m+n>p` is `ExtentExceedsWidth` (window obligation and terminal carry both refuse) |
| `the_terminal_carry_is_binary_under_the_width_guard` | `floor(R/B^p) ≤ 1 < B` and the maximal `m=n=1,p=2` instance returns `1` |
| `the_composed_relation_carries_the_propagated_top_word` | `carried.low/high/top = x6/x7/x8`, `V = 2 EXP 64*x7 + x6`, weighted endpoint `B^P*(x6+B*x7)`, destination sums and `seq_sum` weight |

Targeted run:

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 105 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1965273 rc=0 ...
```

Full suite (103 result lines, saved at `.bench/xcii138/cargo-test.log`):

```
result_lines=103 passed=1233 failed=0 ignored=7
0 error lines
test accepted_count_matches_the_verdict_csvs ... ok
```

The 1,228 of XCII.137 plus the 5 new tests (1,228 + 5 = 1,233). The ledger
acceptance test passes, so the ledger is untouched at **253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.42s
cap.sh: group=2008525 rc=0 ...
```

rc = 0, no warning.

---

## 6. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted
from `.bench`, one capped process at a time, into `/tmp/anchors138/` (nothing
under `.bench` was written):

```
$ sha256sum /tmp/anchors138/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts. The `emit.rs` change is
confined to the `VarArith::Madd` arm; no anchor path reaches it, and the change
is verified to be a 28-line insertion (no reformatting of the file).

---

## 7. What this does **not** prove

- **No kernel proof ran.** The corrected window and the terminal carry are
  derived in exact integer arithmetic and replayed; no `DischargedObligation`
  was minted, because only a kernel-checked verdict can mint one.
- **The close did not produce an answer.** `emit` refuses at the kernel
  instantiation; `answer.txt` does not exist. No evaluator `OK`, no `PROFILE`,
  no size, no answer SHA — because there is no answer to hash. The judge was
  correctly not run.
- **The transition equations remain decoded, not kernel-certified in this
  receipt.** Binding the decoded instructions to the HOL primitive semantics is
  still T11.25.7.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, and the equality case
  `m+n ≤ p`. Nothing is claimed for `m+n > p`.
- **Honest classification.** The range premise (requirement 1), the propagated
  invariant (requirement 2), and the terminal binary carry are *done as typed
  mathematics*. The one open item is the shared kernel emitter for a
  memory-summed positional relation (requirement 3) — proof plumbing.
