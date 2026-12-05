# XCII.137 — is the `madd` top carry zero, or propagated? (T11.26.1 / T11.22.13)

**Task.** XCII.136 showed that `A_0 + N·B² < B³` is not implied by the stated
preconditions (`m + n ≤ p` bounds the total width, not the per-step partial
window) and named the missing fact "top carry zero". That may be the wrong
invariant. This receipt decodes the ARM `bignum_madd` object at source level,
states the exact accumulator update, and decides among:

- (a) the top carry is always zero under `m + n ≤ p`;
- (b) the top carry is absorbed into the next word written by the outer loop;
- (c) the top carry is written to a dedicated extra word;
- (d) none of the above / the precondition is insufficient.

**Verdict: (b).** The top word `c` of the three-word inner accumulator is a
legitimate carry that the outer loop propagates into the next positional slot
(`mov x6,x7; mov x7,x8` makes it the next high word). It is *not* required to be
zero. What must hold — and does hold from the real premises — is that a carry
never escapes the *three-word window* (`A < B³`), so the top word stays a valid
64-bit register. The XCII.136 obstruction was real for its premises, but the
premises were too loose: the initial accumulator is a **two-word** carried value
plus one input limb, and the inner extent is a **diagonal length** `≤ min(m,n)`,
not `B − 1`. With those premises the window is **derivable** (`B³/2 + B/2 − 1`).
`madd` still refuses at the kernel instantiation; no judge `OK` is claimed.

---

## 1. Environment

`free -g` before the work (recorded, as required):

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          53           0          38          91
Swap:            125          32          92
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          34          52           0          39          90
Swap:            125          32          92
```

Cap = `min(12 G, available/3) = min(12 G, 91/3 G) = 12 G`. Disk (≥ 3 GB
required, AGENTS §7):

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

Every build/test/clippy/emission command ran through `tools/cap.sh`, one process
at a time; no HOL build; no network.

---

## 2. The decoded object

The generic ARM object `.bench/objfiles/arm/generic/bignum_madd.o`
(ELF 64-bit LSB relocatable, AArch64, 1416 B) disassembles to the following.
This is the exact code that the anchor/proof chain consumes; it matches
`.bench/ix89/human/arm/generic/bignum_madd.S` instruction for instruction.

```
$ llvm-objdump -d --no-show-raw-insn .bench/objfiles/arm/generic/bignum_madd.o

0000000000000000 <bignum_madd>:
       0: cbz   x0, 0x90 <Lbignum_madd_end>
       4: mov   x6, xzr
       8: mov   x7, xzr
       c: mov   x9, xzr

0000000000000010 <Lbignum_madd_outerloop>:
      10: ldr   x8, [x1, x9, lsl #3]      ; c = z[k]
      14: adds  x6, x6, x8                ; l += z[k]
      18: adcs  x7, x7, xzr               ; h += carry
      1c: adc   x8, xzr, xzr              ; c = carry out
      20: add   x11, x9, #0x1             ; a = k + 1
      24: cmp   x11, x2                   ; a ? m
      28: csel  x12, x11, x2, lo          ; b = min(k+1, m)
      2c: subs  x11, x11, x4              ; a -= n
      30: csel  x11, x11, xzr, hs         ; a = max(0, k+1-n)
      34: subs  x10, x12, x11             ; i = b - a
      38: b.ls  0x74 <Lbignum_madd_innerend>
      3c: lsl   x14, x11, #3
      40: add   x14, x14, x3              ; xx = x + 8*a
      44: sub   x15, x9, x12
      48: lsl   x15, x15, #3
      4c: add   x15, x15, x5              ; yy = y + 8*(k-b)

0000000000000050 <Lbignum_madd_innerloop>:
      50: ldr   x11, [x14], #0x8           ; a = *xx++
      54: ldr   x12, [x15, x10, lsl #3]    ; b = y[(k-b)+i]
      58: mul   x13, x11, x12              ; d = low(a*b)
      5c: umulh x11, x11, x12              ; a = high(a*b)
      60: adds  x6, x6, x13                ; l += d
      64: adcs  x7, x7, x11                ; h += a + carry
      68: adc   x8, x8, xzr               ; c += carry
      6c: subs  x10, x10, #0x1
      70: b.ne  0x50 <Lbignum_madd_innerloop>

0000000000000074 <Lbignum_madd_innerend>:
      74: str   x6, [x1, x9, lsl #3]       ; z[k] = l
      78: mov   x6, x7                     ; l := h
      7c: mov   x7, x8                     ; h := c
      80: add   x9, x9, #0x1
      84: cmp   x9, x0
      88: b.lo  0x10 <Lbignum_madd_outerloop>
      8c: mov   x0, x6                     ; return l (= the word at index p)
      90: ret
```

Register roles (from the `.S` `#define`s): `p=x0, z=x1, m=x2, x=x3, n=x4,
y=x5`, accumulator `l=x6, h=x7, c=x8`, outer counter `k=x9`, inner counter
`i=x10`, and `a=x11, b=x12, d=x13, xx=x14, yy=x15`.

### 2.1 The exact update per pass

Write `B = 2^64`. The accumulator carrying across outer passes is the two-word
pair `(l, h)`, i.e. the value `V = h·B + l`. At the top of pass `k`:

1. `c := z[k]`, then `adds l, l, c; adcs h, h, 0; adc c, 0, 0`. This forms the
   three-word value `(c, h, l) = V_prev + z[k]` exactly (with `c ∈ {0,1}`).
2. The inner loop runs `N_k = b − a` times, where
   `a = max(0, k+1−n)`, `b = min(k+1, m)`, so `N_k` is the number of pairs
   `(i, j)` with `i + j = k`, `i < m`, `j < n`. Each iteration adds the product
   `x[i]·y[j] = high·B + low` via `adds l; adcs h; adc c`. So
   ```
   (c, h, l) = V_prev + z[k] + Σ_{i+j=k} x[i]·y[j],
   ```
   as a three-word value.
3. `str z[k] = l` writes the low word at address `z + 8k`.
4. `mov x6,x7; mov x7,x8` sets `(l, h) := (h, c)`, i.e.
   ```
   V_k = h_new·B + l_new = c·B + h = (A_k div B),
   ```
   where `A_k = (c, h, l)` is the three-word value from step 2. The value above
   the written word is therefore *exactly* the carried pair, and the top word
   `c` is its high word.

Thus the pass update is the floor/remainder decomposition
```
A_k = V_{k-1} + z[k] + P_k,     P_k = Σ_{i+j=k} x[i]·y[j],
z_new[k] = A_k mod B,            V_k = A_k div B,
```
with `V_{-1} = 0`.

---

## 3. Where the top carry goes: (b)

The answer is **(b): the top carry is absorbed into the next word written by the
outer loop.** The evidence is the pair

```
      74: str x6, [x1, x9, lsl #3]   ; z[k] = l
      78: mov x6, x7                 ; l := h
      7c: mov x7, x8                 ; h := c
```

Immediately after writing word `k` at address `z + 8k`, the code promotes the
top word `c` to the *high* word `h` of the carried pair for pass `k+1`. The
exact index relation is
```
V_k = c_k·B + h_k,     V_k = A_k div B,
```
so `c_k` sits at weight `B^1` of the value `V_k` that pass `k+1` reads. Pass
`k+1` adds that value to `z[k+1]` (address `z + 8(k+1)`) and to the diagonal
products, and writes the resulting low word at `z + 8(k+1)`. The top carry is
therefore not: (a) always zero, (c) written to a dedicated extra word (there is
no fourth storage slot — the `adc x8, x8, xzr` accumulates only inside `c`,
and after the last pass the routine writes nothing for it), or (d)
underdetermined. It is propagated one positional slot per outer pass.

After the final pass `k = p−1`, the routine returns `x0 = l`, which after
`mov x6,x7` is the *low word* `h` of `V_{p−1}`. The high word `c` of
`V_{p−1}` is not written anywhere. This is sound only because under
`m + n ≤ p` the total result is `< 2·B^p`, so `V_{p−1} = floor(R/B^p) ∈
{0,1} < B` and the low word already equals the whole carry (see §5).

---

## 4. The corrected invariant and range argument

### 4.1 What must not happen

There are two different "top carries" and they must not be conflated:

1. **The top word `c` of the three-word inner accumulator.** It may be nonzero.
   The `m = n = 2` trace in §6 reaches `c = 1`. It is propagated by §3.
2. **A carry out of the three-word window** (`A_k ≥ B³`, equivalently `c ≥ B`).
   This must not happen, because `c` is a 64-bit register and a value `≥ B` is
   not representable. This is the invariant XCII.136 was reaching for.

### 4.2 The invariant is derivable from the real premises

Let `N_k` be the number of products on diagonal `k`. Then `N_k ≤ min(m, n)`,
because a diagonal has at most one pair per `i < m` and per `j < n`.
Since `m + n ≤ p` and `p` is a 64-bit word count, `p ≤ B − 1`, hence
```
N_k ≤ min(m, n) ≤ (m + n)/2 ≤ (B − 1)/2 < B/2.
```

At the start of a pass the accumulator is `V_{k−1} + z[k]`, where `V_{k−1}` is
held in two words (`V_{k−1} < B²`) and `z[k] < B`. The inner loop adds `N_k`
products each `< B²`. Hence
```
A_k ≤ (B² − 1) + (B − 1) + ((B − 1)/2)·(B² − 1)
    = B³/2 + B/2 − 1
    < B³.
```

Numerically, with `B = 2^64`:
```
B² − 1            =  340282366920938463463374607431768211455
(B − 1)/2         =    9223372036854775807
derived_max       = 3138550867693340381917894711603833208060401094268872032255
B³                = 6277101735386680763835789423207666416102355444464034512896
residue B³−1−max  = 3138550867693340381917894711603833208041954350195162480640  = (B³ − B)/2
```
So the three-word window is never exceeded. Equivalently, the top word obeys
`c_k ≤ 1 + N_k ≤ 1 + (B−1)/2 = (B+1)/2 < B`, a valid 64-bit word. The induction
closes: `A_k < B³` gives `V_k = A_k div B ≤ (B³−1) div B = B² − 1`, so the next
pass starts from the same two-word bound.

### 4.3 The propagated-term form

With the pass update of §2.1, the outer loop satisfies the telescoped relation
```
R = a·b + c = Σ_{t=0}^{p−1} z_new[t]·B^t + B^p · V_{p−1},
```
because every product diagonal `t` with `t ≥ p` is empty under `m + n ≤ p`
(the largest is `(m−1)+(n−1) = m+n−2 ≤ p−2`). Therefore
```
z_new = lowdigits(R, p),     V_{p−1} = floor(R / B^p).
```
Under `m + n ≤ p`, `a < B^m`, `b < B^n`, `c < B^p`, so
`R < B^{m+n} + B^p ≤ 2·B^p`, hence `V_{p−1} ∈ {0,1}`; the returned low word is
the entire carry. This is the relation the outer loop must satisfy, and it is
exactly the HOL postcondition in the archived proof
(`2 EXP (64*val p) * val(C_RETURN s) + bignum_from_memory(z,val p) s = a*b+c`
guarded by `val m + val n <= val p`).

### 4.4 Why XCII.136's premises failed

XCII.136 used `A_0 < B³`, `N < B`, `P ≤ B²`, giving
`derived_max = 2·B³ − B² − 1`, which is past `B³ − 1` by `B³ − B²`. Both inputs
were too loose:
- the true initial state is `< B² + B` (two-word carry plus one input limb);
- the true extent is `≤ (B − 1)/2` (a diagonal length), not `B − 1`.

With the real premises the same accumulator rule proves the window. The
corrected derivation is what `RangeObligation::madd_carried_window` encodes.

---

## 5. The concrete instance `m = 1, n = 1, p = 2`, maximal limbs

Let `x[0] = y[0] = z[0] = z[1] = B − 1`. Then
```
a·b = (B − 1)² = B² − 2B + 1
c   = (B − 1) + (B − 1)·B = B² − 1
R   = a·b + c = 2B² − 2B
    = 1·B² + (B² − 2B).
```
So
```
z[0] = (B² − 2B) mod B = 0,
z[1] = (B² − 2B) div B = B − 2 = 18446744073709551614,
returned (C_RETURN)   = 1.
```
The returned carry is `1`, not zero, yet the *inner* top word `c` is zero on
this instance. Tracing the object:

| pass | `V_prev` | `z[k]` | `P_k` | `(c,h,l)` | writes |
|---|---|---|---|---|---|
| `k=0` | 0 | `B−1` | `(B−1)²` | `(0, B−1, 0)` | `z[0]=0`, `V_0=B−1` |
| `k=1` | `B−1` | `B−1` | 0 | `(0, 1, B−2)` | `z[1]=B−2`, `return=1` |

At `k=0` one product has high word `B−2`; the low addition `(B−1)+low` produces
at most one carry, so `h ≤ B−1` and no carry reaches `c`. Hence **no reachable
input with `m=1, n=1, p=2` produces a nonzero inner top word**; the `1` is the
carry *above* the two written words (`V_1 = 1`), which is exactly the
propagated final term, not an inner overflow.

To show the inner top word *can* be nonzero, take `m = n = 2`, `p = 4`, all
limbs `B−1`, and `z = [B−1, B−1, B−1, B−1]`. The diagonal products are
`P_0 = P`, `P_1 = 2P`, `P_2 = P`, `P_3 = 0` with `P = (B−1)²`. The recurrence
gives:

| `k` | `V_{k−1}` | `A_k` | `c_k` | `h_k` | `l_k` |
|---|---|---|---|---|---|
| 0 | 0 | `B² − B` | 0 | `B−1` | 0 |
| 1 | `B−1` | `2B² − 2B` | **1** | `B−2` | 0 |
| 2 | `2B−2` | `B² + B − 2` | **1** | 0 | `B−2` |
| 3 | `B` | `2B − 1` | 0 | 1 | `B−1` |

`V_3 = floor(R/B^4) = 1`, and `R = z[0] + B·z[1] + B²·z[2] + B³·z[3] + B^4·1`.
So the top word is nonzero (`c=1`) on the two-product diagonals and is exactly
the propagated carry. This is the disproof of (a).

> The XCII.136 `test the_madd_window_is_not_provable_from_the_stated_widths`
> is retained unchanged: it is a true statement about the *loose* premises, and
> it is the counter-model that motivates the corrected one.

---

## 6. Code change and tests

`src/tools/arith_derive/range.rs` gains only the corrected derivable fact,
expressed through already-exported types (no `mod.rs` change, no renderer
change):

- `RangeFact::carried_words(quantity, base_bits, words)` — `0 ≤ value < B^words`.
- `RangeFact::propagated_carry(quantity, base_bits, exponent)` — the propagated
  term `V_k = A div B < B^(exponent−1)` for `A < B^exponent`.
- `RangeObligation::madd_carried_window(base_bits)` — the corrected `madd`
  window obligation: initial `≤ B² + B − 2`, product `< B²`, diagonal
  `≤ (B−1)/2`, claim `A < B³`.
- `WindowAssessment::carried_madd(base_bits)` — the same assessment in the
  `assess_window` shape, with the propagated-carry wording.

Four tests were added to `tests/tools_arith_derive.rs`:

| test | what it pins |
|---|---|
| `a_carried_value_is_bounded_by_its_word_count` | the carried and propagated bounds are both `B² − 1` (two words), not `B³ − 1` |
| `the_carried_madd_window_is_proved_from_the_real_premises` | `derived_max = (B³+B−2)/2 < B³`, replay `Proved`, residue `= B³−1−derived`; `WindowAssessment::carried_madd` is `Proved`; the loose `assess_window` is still `RequiresAssumption` and strictly larger |
| `the_madd_returned_carry_propagates_the_exact_result` | `m=1,n=1,p=2` max limbs: `R = 2B²−2B`, `z[0]=0`, `z[1]=B−2`, `return=1`, and `R = low + B²·return` |
| `the_madd_top_word_can_be_nonzero_and_is_propagated` | `m=n=2,p=4` max limbs: `c=1` on the two-product diagonals, and `A = V_k·B + (A mod B)` at every pass |

Targeted run:

```
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 100 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Full suite (103 result lines):

```
result_lines=103 passed=1228 failed=0 ignored=7
```

The 1,224 of XCII.136 plus the 4 new tests. `accepted_count_matches_the_verdict_csvs`
passes, so the ledger is untouched at **253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.89s
cap.sh: group=1926778 rc=0 ... max_process_vmhwm_kb=812604
```

rc = 0, no warning.

---

## 7. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted
from `.bench`, one capped process at a time, into `/tmp/anchors137/` (nothing
under `.bench` was written):

```
$ sha256sum /tmp/anchors137/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts. `src/tools/emit.rs` was
not touched; the change is additive and changes no rendered text.

---

## 8. What this does **not** prove

- **No kernel proof ran.** The corrected window is derived in exact integer
  arithmetic and replayed through the typed checker; it is not a HOL theorem.
  The `DischargedObligation` path still requires a kernel-checked verdict, and
  none was produced here.
- **The transition equations are decoded, not kernel-certified in this receipt.**
  The update of §2.1 is read from the object bytes / `.S` and matches the
  archived `bignum_madd_mc` list, but binding those instructions to the
  primitive semantics in HOL Light (T11.25.7) is not done here.
- **The final instantiation against the postcondition is still open.**
  §4.3 states the inner and outer relations and §5 computes one instance; it
  does not instantiate them in the kernel or connect them to
  `BIGNUM_MADD_CORRECT`. `madd` still refuses and no judge `OK` is claimed.
- **Scope.** The account assumes base `B = 2^64`, `p` a 64-bit word count, and
  the equality case `m + n ≤ p` (which is when the routine is exact). Nothing is
  claimed for `m + n > p`, where the routine intentionally ignores high
  diagonals and returns only one carry word.
- The negative result of XCII.136 remains true about its premises: it is kept as
  the counter-model, not erased.
