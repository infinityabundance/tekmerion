# XCII.455 — modular reduction close for `(a*b+c) MOD n_25519`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `bec6c5557fed24d59c7a29edf867ca35fcf4f57c` (work left uncommitted;
  nothing committed, pushed or tagged).
- **Task:** T11.77.23 (P0). Both `x86.bignum_madd_n25519` and `_alt` decode as
  `Conclusion::NatMulAddMod` and refuse with the named missing capability
  (`research/receipts/xcii453-modular-madd.md`). Derive the modular reduction as a
  general close **or** leave a strictly smaller named residual; no fake closure.
- **Outcome in one line:** **Option (B), honestly.** No sibling reaches a sealed
  `CheckedVerdict` and no answer is emitted, so **no adjudication was run** (the 12 G
  sealed path was not spent on a non-existent answer). The residual is now strictly
  smaller and named: the product-plus-addend identity is generic, the Horner composition
  law is **kernel-checked** (`MOD_STEP`), the two ring steps of the conditional round are
  **kernel-checked** (`RING_HIGH`, `RING_LOW`), the `+n` idempotence is **kernel-checked**
  (`MOD_ADD_SELF`); what remains is the **per-round conditional value lemma**
  `REDUCE_STEP_ARITH` (statement below, arithmetic confirmed by replay over the object's
  exact instructions) and its five-round application plus the instruction-level x86
  simulation.

## 1. State verified before any change

`git status --short` at start: clean. Golden-control baselines and inputs reproduced:

| item | sha256 |
|---|---|
| `.bench/xcii449/madd_n25519.query` (744 B) | `a6ae9351683530e54aacef094f9babb1221a84d6790a6228e763407c7c0793b5` |
| `.bench/xcii449/madd_n25519_alt.query` (748 B) | `65d2176db28f9b4ddac3c792c58656cf766f74017c0e4a35949ad386bf0875c9` |
| `.bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o` | `3aabf52e2aaf304d9da54e8ad6553f91c91cc726669287381d51a038d28c6dd5` |
| `.bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o` | `fdc595c34171247b512c4e113a049665f2bac9b1fb2db522d099d752ad8be3b2` |

`free -g` before the runs:

```
              total        used        free      shared  buff/cache   available
Mem:             125          68           9           0          45          57
Swap:            125          14         110
```

57 G available ≥ 3×12 G, so no run was refused.

## 2. What the two objects actually compute (disassembly, not a proof file)

Read from `objdump -d` on the two `.o` files (the `.S` implementation source was also
inspected; **no** `proofs/<base>.ml` and **no** `.bench/ml_files/**` was read). Both
objects share one reduction region. The operand is the 4-limb schoolbook product plus the
addend carried in `r8..r11`, giving an 8-limb `x*y + c` in `r15..r8`. The reduction then
applies `reduce0` once and `reduce` four times, consuming one limb per round:

```
reduce0(r15,r14,r13,r12)
reduce (r15,r14,r13,r12,r11)
reduce (r14,r13,r12,r11,r10)
reduce (r13,r12,r11,r10,r9)
reduce (r12,r11,r10,r9,r8)      -> store r11:r10:r9:r8
```

The round selects a quotient `q`, multiplies `q` by the **low two limbs** of the modulus
(`0x5812631a5cf5d3ed`, `0x14def9dea2f79cd6`), subtracts with a borrow chain
(`sub`/`sbb`), and on a final borrow adds the modulus back (`and mask; add/adc`), with
the high limb `0x1000000000000000` restored by the `and %rbx,%rax` bit test. The modulus
is the curve25519/edwards25519 basepoint order

```
n_25519 = 2^252 + 27742317777372353535851937790883648493
        = 0x1000000000000000_0000000000000000_14def9dea2f79cd6_5812631a5cf5d3ed
```

so this is a **conditional Barrett-style fold with a 252-bit quotient**, not a
pseudo-Mersenne fold and not a Montgomery radix fold.

## 3. Replay: the arithmetic function of the reduction (evidence, not a proof)

`tools/n25519_reduce_replay.py` is a faithful word-level simulation of the exact
`reduce0`/`reduce` instruction sequences (constants and shifts taken from the object).
It is not in the trusted path; it establishes *which function* the region computes so the
residual can be stated exactly.

```
$ python3 tools/n25519_reduce_replay.py
OK: 200005 cases, fold(x*y+c) == (x*y+c) MOD n_25519
rc=0
```

200 000 random `(x,y,c)` plus boundary values (all-ones, zero, maximal product, all-ones
8-limb), including the `q = 2^64` pathological case (`m = n*2^64 - 1`), all satisfy
`fold(x*y+c) = (x*y+c) MOD n_25519`. So the **algorithm** is not in question; only the
machine-checked proof of it is.

## 4. Kernel-checked general lemmas (mask `[1,2,3]`, no hypotheses)

New shared module `tools/n25519_reduce_check.ml` (self-contained, core HOL Light only; same
pattern as `tools/montredc_check.ml`, `tools/muladd_check.ml`). No routine name, no proof
file. Run:

```
$ tools/cap.sh --timeout 400 12G -- sh -c 'cat tools/n25519_reduce_check.ml | .bench/hol-light-stamp3/hol.sh'
...
val MOD_STEP : thm =
  |- forall n x y B. (x MOD n * B + y) MOD n = (x * B + y) MOD n
MOD_STEP axioms=1,2,3
val MOD_ADD_SELF : thm = |- forall m n. (m + n) MOD n = m MOD n
MOD_ADD_SELF axioms=1,2,3
val RING_HIGH : thm =
  |- forall q B d lo p k n.
         p = q * d /\ lo = p + k /\ n = B + d ==> q * B + lo = q * n + k
RING_HIGH axioms=1,2,3
val RING_LOW : thm =
  |- forall q B d lo p r n.
         p = q * d /\ n = B + d /\ r + p = lo + n
         ==> q * B + lo + n = q * n + r
RING_LOW axioms=1,2,3
cap.sh: group=2322467 rc=0 sampled_group_peak_rss_kb=132232 max_process_vmhwm_kb=114156
```

These are the composition law and the two witness ring steps of the conditional round:
`MOD_STEP` is what turns the five staged remainders into the Horner value `MOD n`;
`RING_HIGH`/`RING_LOW` are the direct-subtraction and carry-through-`m+n` ring identities
(`MOD_ADD_SELF` is the `+n` idempotence used by the carry branch).

## 5. The residual, named exactly

**`REDUCE_STEP_ARITH`** (single conditional round; for `n = 2^252 + d`, `0 < d`,
`m < 2^64·n`):

```
q  = m DIV 2^252,  lo = m MOD 2^252,  p = q*d,  p < n
  ==> (if lo < p then lo + n - p else lo - p) = m MOD n
```

Remaining after this receipt:

1. `REDUCE_STEP_ARITH` proved in HOL (the per-round **value selection** plus the
   bounds `(lo+n-p) < n`, `(lo-p) < n`). Its two ring steps and the composition are
   already kernel-checked (above); the replay confirms the identity on 200 005 cases.
2. Its five-round application (`reduce0` then four `reduce`), i.e. Horner with
   `MOD_STEP`, which is kernel-checked, instantiated over the decoded limb sequence.
3. The instruction-level x86 simulation of the reduction region (`mul`, `shld`/`shrd`,
   `sub`/`sbb` borrow chain, `and`-masked add-back) feeding the step's `q`, `lo`, `p`,
   borrow. This is generic word/accumulator reasoning, not new mathematics.

**Why existing machinery cannot supply step 1 directly** (checked in-tree):

- `MONT_FOLD_FACTOR` / `RADIX_FOLD` (`tools/conservation_check.ml`) is a radix-`B`
  Montgomery telescoping with per-limb window `z_k + d·m_k + c_k` and digit
  `window MOD B`. The n25519 region is a Barrett quotient `q = m DIV 2^252` with a
  128-bit-tail multiply and a borrow-corrected add-back — not `z_k + d·m_k + c_k`.
- `shape::classify_modmul` recognises only two pseudo-Mersenne folds:
  `2^256 ≡ 2^32+977 (mod p256k1)` and `2^521 ≡ 1 (mod p521)`. `n_25519 = 2^252 + d` is
  neither.
- `mod_condsub`/`mod_condsub_x86` closes a **single** `if n < p then n - p else n` over a
  fixed width (`bignum_mod_n256_4`); it is not a quotient-multiply fold.
- `arith_derive::{remainder,inverse,montgomery}` derive conservation of a radix carry
  chain; there is no Barrett quotient / conditional-add-back primitive.

**HOL proof status of step 1.** The proof was attempted in the stamped image. The
image's `ARITH_TAC` fails even on trivial linear goals (e.g. `lo<p ∧ p<n ⟹ p ≤ lo+n`),
`ARITH_RULE` is used instead and succeeds on the pure-order facts, but the full round
proof trips a `Stack overflow during evaluation (looping recursion?)` in
`ARITH_RULE`/`ASM_REWRITE_TAC` over the `2^252` numeral. This is tactic instability in
the image, not a mathematical gap; the arithmetic is confirmed by §3. No target-specific
proof text was authored.

## 6. Emitter change (names the smaller residual; general, not routine-keyed)

`src/tools/emit.rs`, `build_x86_with_spec`, the existing `NatMulAddMod` refusal: the
message now names the reduced residual instead of "a modular reduction". Diff is exactly
the two blocks (11 ins, 4 del):

```diff
-    // fold.  Refuse by name, carrying the decoded form and the mathematical
-    // gap, before object/family resolution can fail with an unrelated message.
+    // fold.  The gap is reduced (XCII.455): the product-plus-addend identity is
+    // generic, and the Horner composition law is kernel-checked (`MOD_STEP` in
+    // `tools/n25519_reduce_check.ml`).  What is not yet registered is the
+    // per-round conditional reduction lemma (quotient `q = value DIV 2^b`,
+    // subtract the modulus tail `q*(p - 2^b)`, add `p` back on borrow) and its
+    // application over the decoded rounds.  Refuse by name, before
+    // object/family resolution can fail with an unrelated message.
...
-             limbs={}); no structural close is registered - needs a modular reduction of the \
-             product-plus-addend modulo the declared modulus",
+             limbs={}); no structural close is registered - needs a per-round conditional \
+             modular-reduction lemma (a quotient/remainder round with a borrow-corrected \
+             add-back) composed over the decoded reduction rounds; the product-plus-addend \
+             identity and the Horner composition law (`MOD_STEP`) are already reduced",
```

No branch on the routine name, no `VarArith::Madd` key, no `PASS_CLOSE_TACTIC` edit.

## 7. Both siblings still refuse, by the refined name (verbatim)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o \
    --query .bench/xcii449/madd_n25519.query \
    --theorem BIGNUM_MADD_N25519_CORRECT --op madd \
    --mode answer --out .bench/xcii455/madd_n25519.answer
ROUTE_SELECTION basis=conclusion class=mod-mul-add
ROUTE_REASON reason=modular-arithmetic form=nat_mul_add_mod operands=[m;n;r] modulus=n_25519 limbs=4
REFUSED at close: "BIGNUM_MADD_N25519_CORRECT" parses as modular multiply-add `(a * b + c) MOD p` (form=nat_mul_add_mod, operands=[m;n;r], modulus=n_25519, limbs=4); no structural close is registered - needs a per-round conditional modular-reduction lemma (a quotient/remainder round with a borrow-corrected add-back) composed over the decoded reduction rounds; the product-plus-addend identity and the Horner composition law (`MOD_STEP`) are already reduced
cap.sh: group=2343526 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1
```

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o \
    --query .bench/xcii449/madd_n25519_alt.query \
    --theorem BIGNUM_MADD_N25519_ALT_CORRECT --op madd \
    --mode answer --out .bench/xcii455/madd_n25519_alt.answer
ROUTE_SELECTION basis=conclusion class=mod-mul-add
ROUTE_REASON reason=modular-arithmetic form=nat_mul_add_mod operands=[m;n;r] modulus=n_25519 limbs=4
REFUSED at close: "BIGNUM_MADD_N25519_ALT_CORRECT" parses as modular multiply-add `(a * b + c) MOD p` (form=nat_mul_add_mod, operands=[m;n;r], modulus=n_25519, limbs=4); no structural close is registered - needs a per-round conditional modular-reduction lemma (a quotient/remainder round with a borrow-corrected add-back) composed over the decoded reduction rounds; the product-plus-addend identity and the Horner composition law (`MOD_STEP`) are already reduced
cap.sh: group=2343576 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1
```

`rc=1`, no `.bench/xcii455/*.answer` written. Because no emitter answer exists, **no
sealed kernel adjudication was run** — a fake seal was not attempted.

## 8. Production controls (verbatim, final tree)

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=2335004 rc=0 sampled_group_peak_rss_kb=3392820 max_process_vmhwm_kb=3423676

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 154 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=2336668 rc=0 sampled_group_peak_rss_kb=10211584 max_process_vmhwm_kb=3788648
```

The `tools_arith_derive` sampled group peak is 10.2 GB but no single process exceeded the
8 G `RLIMIT_AS` (`max_process_vmhwm_kb` 3.79 GB); the cap did not fire and the suite
passed.

## 9. Golden controls (verbatim, byte-identical)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii455/arm_madd.answer
rc=0
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii455/arm_madd.answer
123568

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii455/x86_madd.answer
rc=0
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii455/x86_madd.answer
169177
```

ARM stays `123568 B / 3bee1769…`; x86 madd stays `169177 B / ac6c4c0e…`. Both
byte-identical to the published controls.

## 10. Files changed (working tree; nothing committed)

- `src/tools/emit.rs` — +11 / −4: the `NatMulAddMod` refusal comment and message now name
  the reduced residual. No behavioural change to any closed route; both golden answers are
  byte-identical.
- `tools/n25519_reduce_check.ml` — new; kernel-checks `MOD_STEP`, `MOD_ADD_SELF`,
  `RING_HIGH`, `RING_LOW` (mask `[1,2,3]`).
- `tools/n25519_reduce_replay.py` — new; word-level replay of the exact reduction
  instructions (`OK: 200005 cases`).
- `research/receipts/xcii455-modular-close.md` — this receipt.

Untouched, as required: no `proofs/<base>.ml`, no `.bench/ml_files/**`, no blind holdout
`math/big` `mulAddVWW`, no `pass_close.rs`, no `README.md`/`TODO.md`/`CLAIMS.md`, no frozen
descriptor/observation/manifest/golden answer, no kernel rebuild, no sealed adjudication.

## 11. Residual-count history line (T11.77.13 style)

Residual for T11.77.23: **1** (was 1). It did not disappear; it was **made smaller and
named**: from "a modular reduction of the product-plus-addend" to "`REDUCE_STEP_ARITH`
(single-round conditional value lemma) + its five-round `MOD_STEP` application + the
instruction-level simulation", with the composition law and the two ring steps now
kernel-checked and the reduction arithmetic confirmed by replay.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
