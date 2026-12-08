# XCII.345 — a kernel-checked inner Montgomery window fold for `arm.bignum_montredc`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `8a822e3` at start).
- **Target:** the **development-exposed** analogue
  `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT`, object
  `.bench/s2n-bignum/arm/generic/bignum_montredc.o`
  (sha256 `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412`).
  This is **not** one of the 12 sealed targets. **No sealed target was probed,
  constructed or emitted for.** The upstream proof
  `.bench/s2n-bignum/arm/proofs/bignum_montredc.ml` was **not** read.
- **Status:** the requested first milestone — a **kernel-checked inner
  Montgomery fold lemma** (`hyps=0`, axiom mask `[1; 2; 3]`) — is met. The
  partial route is **unchanged** and still reports **5 residuals**; the fold is a
  reusable asset (exactly as `MULADD_FOLD_N` was in XCII.317), and the reason it
  does not by itself lower the count is stated as a precise structural refusal
  (§5).
- **One-line result:** `MONT_FOLD_N` (the Montgomery-window analogue of
  `MULADD_FOLD_N`, adding the working-buffer limb `z i` to every digit) plus its
  digit/carry companions `MONT_DIVMOD`, `MONT_STEP`, `MONT_CARRY_BOUND` all
  close with no hypotheses and the standard three-axiom stamp; the check prints
  `===MONTREDC_FOLD_OK===`.

## 1. Why this lemma

`decode_montredc` (XCII.344) recovers the nested Montgomery loop from the step
stream. The inner loop (`[0xa4, 0xd0]`) consumes the modulus limbs `m i` and the
working-buffer limbs `z i`, forms the per-limb product `z i + d * m i + c i`
(where `d = z 0 * w`, `w = -m 0^{-1} (mod B)`, is the precomputed Montgomery
multiplier), stores the truncated digit `s i = (z i + d * m i + c i) MOD B`, and
carries `c (i+1) = (z i + d * m i + c i) DIV B`. This differs from the constant
multiply-accumulate chain of `MULADD_FOLD_N` in exactly one way: every limb also
adds the buffer limb `z i`. So the telescoped identity gains the `z` digit sum.

`tools/montredc_check.ml` (new, self-contained; loads only `Library/words.ml`,
nothing from the project tree, no `tools/bridge.ml`) proves:

```text
MONT_DIVMOD
  !B x:num. x MOD B + B * (x DIV B) = x

MONT_STEP
  !B d h z c:num.
    0 < B /\ z + d * h + c < B * B
    ==> (z + d * h + c) DIV B < B /\
        B * ((z + d * h + c) DIV B) + (z + d * h + c) MOD B = z + d * h + c

MONT_CARRY_BOUND
  !B d m z c cin n.
    0 < B /\ cin < B /\
    (!k. k < n ==> z k + d * m k + c k < B * B) /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B)
    ==> c n < B

MONT_FOLD_N
  !B d n (m z s c : num->num) cin.
    0 < B /\ cin < B /\ d < B /\
    (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
    (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * z k)
          + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
```

`MONT_FOLD_N` is proved by induction on `n`. The step folds one limb with the
digit identity `s n + B * c (SUC n) = z n + d * m n + c n` (from `MONT_DIVMOD`)
and a pure ring identity. Because the ring identity is applied through a chain of
**binder-free** rewrite helpers (`MONT_FOLD_H1`–`H4`, each over opaque numeral
atoms) rather than by instantiating `nsum` terms, the proof never depends on the
binder names the goal's set abstractors receive after rewriting — the failure mode
that defeated a direct `ISPECL` of the ring step was an `nsum` binder-freshening
mismatch, not an arithmetic one.

`MONT_STEP` and `MONT_CARRY_BOUND` keep the per-limb sub-radix product bound
`z + d*h + c < B*B` as an **explicit antecedent**. Deriving it from the
individual bounds `d,h,z,c < B` is a separate arithmetic obligation (it is true —
`(B-1)^2 + 2(B-1) = B^2 - 1` — but its formalisation is not part of this
receipt); the fold algebra `MONT_FOLD_N` does **not** need it.

## 2. Verbatim kernel output

`free -g` immediately before the decisive run (AGENTS §7a):

```
               total        used        free      shared  buff/cache   available
Mem:             125          80          15           0          29          44
Swap:            125          79          45
```

Command (one capped process, `--timeout 1800`; the inner redirect captures the
toplevel):

```
tools/cap.sh --timeout 1800 12G -- bash -c \
  'cat tools/montredc_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/xcii345/montredc.log 2>&1'
```

`LINE_EDITOR=env` is required because `ledit` is absent. The cap line printed on
stderr:

```
cap.sh: group=2144099 rc=0 sampled_group_peak_rss_kb=243452 max_process_vmhwm_kb=231652
```

Decisive report lines (byte-for-byte the program's output):

```
MONT_DIVMOD hyps=0 stamp=[1; 2; 3]
MONT_STEP hyps=0 stamp=[1; 2; 3]
MONT_CARRY_BOUND hyps=0 stamp=[1; 2; 3]
MONT_FOLD_N hyps=0 stamp=[1; 2; 3]
===MONTREDC_FOLD_OK===
```

`check_axioms ()` printed nothing (success). Every reported theorem carries no
hypotheses and exactly the three permitted axioms (`1 = ETA_AX`, `2 = SELECT_AX`,
`3 = INFINITY_AX`).

| theorem | hyps | axiom stamp |
|---|---:|---|
| `MONT_DIVMOD` | 0 | `[1; 2; 3]` |
| `MONT_STEP` | 0 | `[1; 2; 3]` |
| `MONT_CARRY_BOUND` | 0 | `[1; 2; 3]` |
| `MONT_FOLD_N` | 0 | `[1; 2; 3]` |

Script: `tools/montredc_check.ml`, 13,500 bytes, sha256
`49e7cd907ac65d2f27baf47431d649677cb866c42a9e05af0febf4c002d7df3f`.

## 3. How the fold maps onto the forward obligation (the wiring)

The emitted invariant (XCII.344 §3) is

```text
2^(64*j) * (bignum_from_memory(z,k) s + 2^(64*k) * val(read X14 s)) == lowdigits a (k+j)   (mod n)
```

The **forward** obligation is `inv i -> inv (i+1)` through the outer body
(`[0x80,0x104]`). After one outer pass, with `B = 2^64`, `d = val(X9)` the
Montgomery multiplier, `m` the modulus limbs, `z` the working buffer, `s` the
stored digits and `c` the limb carries, the pass's arithmetic is exactly
`MONT_FOLD_N` at `n = k`, `cin = c(0)`:

```text
nsum_{i<k} B^i * s i + B^k * c k = nsum_{i<k} B^i * z i + d * nsum_{i<k} B^i * m i + c 0
```

With `s 0 = 0` (the defining property of `d`, `z 0 + d * m 0 == 0 (mod B)`) this
is `z' = (z + d*m + c 0) / B`, and the top-carry fold (`adcs x10,x10,x14`) plus
the `a[k+j]` add (`[0xd4,0xf8]`) then give the `inv (i+1)` relation. So
`MONT_FOLD_N` is the arithmetic heart the forward step instantiates — it is the
fold named as the next gap in XCII.344 §5.2 and is now kernel-checked.

The fold is **not yet consumed inside a simulation tactic**. That is the exact
reason the residual count does not fall (§5).

## 4. Capture before / after

The partial route was **not changed** in this receipt (no `src/` edit; `git diff
--stat -- src/ tools/bridge.ml` is empty). The fold is a standalone asset, as
`tools/muladd_check.ml` was in XCII.317. Re-running the unchanged capture:

```
free -g → available 47 GB (before the capture)
tools/capture_emitted.sh --task arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT --arch arm \
  --mode partial --object .bench/s2n-bignum/arm/generic/bignum_montredc.o \
  --query /tmp/montredc.query --emit-bin target/debug/emit \
  --workdir .bench/xcii345/montredc-partial
```

Verbatim classifier line:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"d9140fae2440e47a841cf34a5253d5ce0d2d16cd32f7ba937c87b60be3269e80","attempt":"c95964eb278579b9ee9f5dae4aa12da9d56e76953eb4bf62c57ff161530a4918","subgoals":5,"snapshot_sha256":"8e1b2a1ed9bfc3a7b6f42418a6a9672982e91524e76ea10a1bca2e2587863b34","snapshot_bytes":7561,"verified_close":false}
EMITTED_SUBGOALS=5
```

The emitted tactic is **750 bytes**, sha256
`be99adc1a7c8047c162fe29b587898c5e6b4f1a2187983b40890e8848522873a` — byte-identical
to XCII.344. (The attempt id differs from XCII.344's `fc6ac680…` only through the
execution-environment manifest; the problem id and the tactic are unchanged.)

**Before → after residual count: 5 → 5.** The five goals are exactly the
`ENSURES_WHILE_UP_TAC` obligations, in order (from `emitted.console`):

1. **Exit** — `ensures (pc+256, inv p) -> (pc+336, post)`; the post is
   `ODD n /\ lowdigits a (k+p) <= 2^(64*p) * n ==> bignum_from_memory(z,k) s =
   (inverse_mod n (2^(64*p)) * lowdigits a (k+p)) MOD n`.
2. **Backward** — `!i. 0<i /\ i<p ... ==> ensures (pc+256, inv i) -> (pc+128, inv i)`.
3. **Forward** — `!i. i<p ... ==> ensures (pc+128, inv i) -> (pc+256, inv (i+1))`.
   This is the body containing the nested Montgomery inner loop.
4. **Entry** — `ensures (pc, precondition) -> (pc+128, inv 0)`; the copy/pad
   preamble (`[0x48,0x70]`).
5. **Zero-trip** — under `p = 0`, the initial state to the postcondition at
   `pc+336`.

## 5. The precise structural refusal / exact next gap

The fold lemma alone does not lower the count, and this is a structural fact, not
an unfinished tactic:

- The **forward** obligation is an `ensures` simulation of the *whole* outer body,
  including the nested inner loop `[0xa4,0xd0]`. `MONT_FOLD_N` only discharges the
  arithmetic **after** a simulation has produced the per-limb hypotheses
  (`c (k+1) = (…) DIV B`, `s k = (…) MOD B`, and the bounds). Producing those
  hypotheses is the inner-loop simulation, which the emitted skeleton omits by
  design (`PARTIAL_OMITTED ... reason=the nested inner-loop simulation ...`). No
  instantiation of the fold can replace that simulation.
- The **backward** obligation is a two-instruction loop-back (`cmp x7,x5; b.lo
  x80`) and is the cheapest honest reduction (5 → 4) — but it is the branch
  simulation, not the fold, so it was not used to claim the fold "reduced" the
  count.
- The **entry** obligation needs the copy/pad preamble simulation
  (`[0x48,0x70]`, `min(k,r)` bound from `csel x8,x0,x2,hs`) to establish
  `z_0 = lowdigits a k`, `c_0 = 0`.

In order, the remaining work is:

1. **Inner-loop simulation** `[0xa4,0xd0]`: the `mul`/`umulh`/`adcs`/`adc` chain
   and the shifted `j-1` store `str x11,[x1,x12,lsl #3]`; then the
   `adcs x10,x10,x14` / `adc x14,xzr,xzr` top-carry fold and the `a[k+j]` add.
   Consuming `MONT_FOLD_N` here requires (a) discharging its digit/carry
   hypotheses from the simulation and (b) the memory-frame bridge for the shifted
   store (the XCII.320 shape: prefix and tail are orthogonal byte components).
2. **Entry** copy/pad simulation and the `inv 0` base.
3. **Exit + corrective tail** (`[0x10c,0x150]`): the `sbcs`-into-`xzr` compare,
   the `csetm x14,hs` mask and the masked `and`/`sbcs`/`str` subtract, yielding
   the `MOD n` equality.
4. **Zero-trip** with `p = 0`.

A corollary needed by step 1 (not proved here) is the sub-radix product bound
`d,h,z,c < B ==> z + d*h + c < B*B` that turns `MONT_STEP`/`MONT_CARRY_BOUND`'s
explicit antecedent into the hypothesis their callers hold. It is true:
`(B-1)^2 + 2(B-1) = B^2 - 1 < B^2`.

## 6. Memory discipline

`free -g` before every decisive build/capture is recorded in §2 and §4. The
kernel check ran in one 12G-capped process with a sampled group peak of
**243,452 KB (~238 MB)**; no cap fired and no OOM occurred. `available` was
44–47 GB, above the `3 × 12 GB` advisory. The `cargo test` run and the capture
each ran through `tools/cap.sh` (test peak bounded by the 12G cap; capture peak
not separately sampled but the emitted-capture process is small — the XCII.344
figure was ~190 MB).

## 7. Tests, goldens, freeze

`git --no-optional-locks status --short` shows only the new
`tools/montredc_check.ml`; `git diff --stat -- src/ tools/bridge.ml` is empty.

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile ...; rc=0
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
183 `test result:` blocks; 0 FAILED; 1765 passed; 0 failed; rc=0
```

The Rust tree is unmodified, so the **engine did not change**: the freeze is not
stale and **no re-freeze is needed**; `tests/xcii228_sealed_freeze` is unaffected.
Because `src/tools/emit.rs` is byte-for-byte unchanged, the emission is unchanged
and the pinned goldens remain byte-identical (they are emitted by the same
binary): `arm.bignum_add` 29473/`8daa5155…`, `arm.bignum_madd`
123653/`f6397ed4…`, `x86.bignum_add` 25663/`2b098f22…`, `x86.bignum_muladd10`
5760/`9c605873…` — the same anchors XCII.344 re-verified on this tree.

## 8. Scope

- **Exposed analogue only.** `arm.bignum_montredc`; no sealed target was
  constructed, emitted for, or probed. The sealed `x86.bignum_montredc` was not
  read.
- **A fold asset, not a close.** The capture is `Residual` with 5 subgoals and
  `verified_close:false`; it is never judged `OK`. **No coverage admission, no
  evaluator run, no replay row** — those require a 0-subgoal close.
- **No default change, no engine change.** The default `--mode answer` still
  refuses; the partial tactic is opt-in (`--mode partial` / `TEKMERION_PARTIAL=1`)
  and is byte-identical to XCII.344.
