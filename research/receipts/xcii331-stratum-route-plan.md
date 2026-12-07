# XCII.331 — read-only route plan: general loop routes on exposed analogues in every sealed stratum

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (HEAD `7875962` at start; no branch created).
- **Task:** T11.53.9.2 — remove the discovery cost for the next general loop
  routes by mapping each of the 12 sealed targets to exposed analogues and
  naming the constructor gap for each.
- **Scope:** **read-only.** No build, no `cargo`, no HOL, no `tools/cap.sh`, no
  capture, no sealed probe. The only tools run were `git`, `grep`, `sed`,
  `python3`, `llvm-objdump`/`objdump` on committed `.o` files, and `sha256sum`.
- **Resource record (AGENTS §7a):** `free -g` at task start, below the 36 GB
  gate, so no build was started:

```
               total        used        free      shared  buff/cache   available
Mem:             125         113           3           0           8          12
Swap:            125          97          27
```

- **Sealed-file rule:** no file under `research/sealed/queries/` and no upstream
  proof `.ml` for any of the 12 sealed targets was opened. The sealed
  classifications below are cited from the committed receipts
  (`xcii278`, `xcii279`) and `research/sealed/strata.json`; the exposed
  analogues were disassembled from their committed objects and, where useful,
  their committed `.S` sources and the upstream proof for the **exposed** task.
- **Result in one line:** all three strata have exposed analogues (S2: 3, S3: 8
  distinct S3-shaped, S4: 5 distinct S4-shaped); the smallest next route after
  `x86.bignum_madd` is the nested Montgomery-reduction route on the exposed
  `arm.bignum_montredc`, which reuses the `madd` outer/inner store-conservation
  machinery and satisfies the S3/nested dry-run gate; S4 is reachable only
  after a callee-composition rule and has no small first milestone.

---

## 1. Stratum table

The 12 sealed targets and their pre-registered features are from
`research/sealed/strata.json` (the same data as `endpoint.json`;
`stratum_counts = S1 0, S2 3, S3 7, S4 2`). The "form" column is the parsed
postcondition shape from `xcii278` / `xcii279`; "—" means no `VarArith` form
(the fixed-size product reference fallback).

| sealed target | stratum | family | shape (strata.json) | form | exposed analogue(s) outside the sealed set | analogue status in `coverage.csv` |
| --- | --- | --- | --- | --- | --- | --- |
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | S3 | — | `nested_loop` (loops 5, nested 1) | `amont_lowdigits` | `x86.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` (S3 `nested_loop`, 5/1) | `unsupported` |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | S2 | `exact` | `single_loop` (1/0) | `div_exact` | `x86.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` (S2 `single_loop`, 1/0) | `unsupported` |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | S2 | — | `single_loop` (1/0) | `divrem_const` | `x86.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` (S2 `single_loop`, 1/0) | `unsupported` |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | S4 | `16_32` | `call_heavy` (loops 0, calls 3) | — | `arm.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` (S4 `call_heavy`, calls 3, same family); `x86.bignum_ksqr_32_64.LOCAL_KSQR_16_32_CORRECT` (parent object S4 `call_heavy`, calls 3); `arm.bignum_ksqr_32_64` (object S4 `call_heavy`, **no coverage row**); `x86.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` (S3 `straight_line` large, same family, **not call-heavy**) | `unsupported` / `unsupported` / **absent** / `unsupported` |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | S3 | — | `nested_loop` (loops 20, nested 4) | `const_pow_mod` | `x86.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` (S3 `nested_loop`, 20/4) | `unsupported` |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | S2 | — | `single_loop` (1/0) | `muladd_const` | `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` (S2 `single_loop`, 1/0) | **`official_accepted`** (XCII.321/323) |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | S3 | — | `multiple_loops` (2/0) | `div_exact` | `arm.bignum_cdiv.BIGNUM_CDIV_CORRECT` (S3 `multiple_loops`, 2/0) | `unsupported` |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | S3 | — | `multiple_loops` (2/0) | `linear_minus` | `arm.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` (S3 `multiple_loops`, 2/0, exact op); `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` (S3 `multiple_loops`, same arch, add-vs-negadd); `arm.bignum_cmadd.BIGNUM_CMADD_CORRECT` (S3 `multiple_loops`) | `unsupported` / `unsupported` / `unsupported` |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | S3 | — | `single_loop` (1/0), **large 107** | `word_mod` | `arm.bignum_cmod.BIGNUM_CMOD_CORRECT` (same op, **S2** `single_loop`, 81 instructions, not large) | `unsupported` |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | S3 | `16_32` | `straight_line` (loops 0), **large 936** | — | `x86.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` (S3 `straight_line` large, same family, `mulx` body); `arm.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` (same op, **S4** `call_heavy`, different shape) | `unsupported` / `unsupported` |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | S4 | — | `call_heavy` (loops 28, nested 6, calls 8) | `pow_mod` | `arm.bignum_modexp.BIGNUM_MODEXP_CORRECT` (S4 `call_heavy`, loops 28, nested 6, calls 8) | `unsupported` |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | S3 | — | `nested_loop` (loops 6, nested 1) | `amont_lowdigits` (inferred; the x86 parse refuses on the declared exit before the form is reached, `xcii274`/`xcii275`) | `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT` (S3 `nested_loop`, 6/1, exact op); `x86.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` (S3 `nested_loop`, 5/1) | `unsupported` / `unsupported` |

Explicit no-analogue statements:

- **`x86.bignum_cmod` has no exposed S3 analogue.** Its only same-op exposed
  analogue, `arm.bignum_cmod`, is `single_loop` with 81 instructions and is
  therefore **S2**, not S3 (the sealed x86 object is S3 only because it is 107
  instructions, over the 100-instruction `large` threshold). No exposed
  S3 `single_loop` object exists in the committed bench at all (the only one is
  the sealed `x86.bignum_cmod` itself).
- **`arm.bignum_ksqr_16_32` has no exposed S4 same-op task with a coverage
  row.** `arm.bignum_ksqr_32_64` is S4 `call_heavy` and is the exact-op
  analogue, but it is **not in `coverage.csv`**. The covered S4 analogues are
  `arm.bignum_kmul_16_32` (same family, different op) and
  `x86.bignum_ksqr_32_64.LOCAL_KSQR_16_32` (a callee task whose parent object
  is call-heavy).
- **`x86.bignum_kmul_16_32` has no exposed S3 same-op analogue.** The
  same-op `arm.bignum_kmul_16_32` is S4 `call_heavy`; the exposed S3
  `straight_line` large analogue is the same-family `x86.bignum_ksqr_16_32`.
- Every stratum (S2, S3, S4) **does** have at least one exposed analogue; the
  gaps above are sub-shape gaps inside S3/S4, not a missing stratum.

### 1a. Analogue count

Counted from `coverage.csv` and the object classification below, excluding the
12 sealed tasks and counting distinct tasks:

| stratum | distinct exposed analogues with that shape | of which same op/family as the sealed target | same-op analogue in the same stratum |
| --- | ---: | ---: | ---: |
| S2 | 3 (`x86.cdiv_exact`, `x86.divmod10`, `x86.muladd10`) | 3 | 3 |
| S3 | 8 (`x86.amontredc`, `x86.montifier`, `arm.cdiv`, `arm.cmnegadd`, `x86.cmadd`, `arm.cmadd`, `x86.ksqr_16_32`, `arm.montredc`) | 8 (family-level for `x86.ksqr_16_32`) | 7 (all except `x86.ksqr_16_32`, which is same-family `16_32`, different op) |
| S4 | 5 (`arm.kmul_16_32`, `arm.ksqr_32_64`*, `x86.ksqr_32_64`, `x86.kmul_32_64`, `arm.modexp`) | 5 | 3 with coverage rows (`arm.kmul_16_32`, `x86.ksqr_32_64`, `x86.kmul_32_64`) |

\* `arm.bignum_ksqr_32_64` is in the committed bench but has no `coverage.csv`
row, so it is an analogue for construction but cannot increment coverage.

---

## 2. Shape census

The classification below uses the repository's own classifier
(`tools/classify_sealed_targets.py`) through `python3`: the same
`parse_disassembly` / `candidate_loops` / `nesting` /
`classify_shape` / `assign_stratum` functions that produced
`research/sealed/strata.json`, run on the exposed objects only. It is a
structural heuristic (candidate loops and calls), not a proof. The objects are
committed; the sha256 of each is recorded in §6.

The shared vocabulary is the repo's `W = B^(i+δ)` with `B = 2^64`,
`δ ∈ {0, −1}`; `W` names the weight of the carried window at the write.

### 2.1 S2 analogues

#### `x86.bignum_divmod10` — object `.bench/s2n-bignum/x86/generic/bignum_divmod10.o`

- **Shape:** `single_loop`, `n = 23`, loops 1, nested 0, calls 0 → S2.
- **Loop:** `[0x1b, 0x53]`, back edge `jne 0x1b`, bound register `%rdi`
  (`decq %rdi; jne`), **down**.
- **Write form:** indexed load/store `movq -0x8(%rsi,%rdi,8), %rcx` /
  `movq %r8, -0x8(%rsi,%rdi,8)` at `0x1b`/`0x40`; the same index, no pointer
  induction. The counter is also the index.
- **Carry/borrow chain:** no `adc`/`sbb` chain. The quotient/remainder is
  `mulq %r9` (`0x36`) plus `imulq %r10, %r8` (`0x39`); `%rax` is the running
  remainder, `%r8` the quotient limb, `%rcx` the loaded limb.
- **Per-iteration relation:** top-down `r_{i-1} = (B·r_i + n_i) MOD 10`,
  `q_{i-1} = (B·r_i + n_i) DIV 10`; the limb writes `q_{i-1}`. `W = B^(k-i)`,
  δ = 0.
- **Exit/postcondition:** `z = n DIV 10`, `C_RETURN = word(n MOD 10)`
  (`DivRemConst`, `xcii278`).

#### `x86.bignum_cdiv_exact` — object `.bench/s2n-bignum/x86/generic/bignum_cdiv_exact.o`

- **Shape:** `single_loop`, `n = 67`, loops 1, nested 0, calls 0 → S2.
- **Loop:** `[0x90, 0xcc]`, back edge `jb 0x90`, bound registers `%r9`
  and `%rdi` (two `cmpq`: `%r9,%rbx` at `0x93`, `%rdi,%rbx` at `0xc9`), **up**.
- **Write form:** indexed store `movq %rax, (%rsi,%rbx,8)` at `0xb3`; indexed
  load `movq (%r10,%rbx,8), %r14` at `0x98` (with a one-limb preload at
  `0x86`). Indexed store, no pointer induction.
- **Carry/borrow chain:** `%r12` quotient/remainder, `%r13` carry
  (`sbbq %r13,%r13` at `0xa3`, `adcq %rdx,%r13` at `0xc0`), `%rax/%rdx` the
  `mulq %r8` product pair (`0xba`). The reciprocal is the `imulq` ladder
  before the loop.
- **Per-iteration relation:** long division `a = m·q + r` truncated to `k`
  digits; the loop writes quotient digit `q_i` from the normalized reciprocal.
  `W = B^i`, δ = 0.
- **Exit/postcondition:** `z = lowdigits (a DIV val m) k` (`DivExact`,
  `xcii278`).

#### `x86.bignum_muladd10` — object `.bench/s2n-bignum/x86/generic/bignum_muladd10.o`

Already censused in XCII.318/321; included for completeness.

- **Shape:** `single_loop`, `n = 17`, loops 1, nested 0, calls 0 → S2.
- **Loop:** `[0x15, 0x30]`, back edge `jb 0x15`, bound `%rdi` (`cmpq %rdi,%r8`
  at `0x2d`), **up**.
- **Write form:** indexed load/store `movq (%rsi,%r8,8), %rax` /
  `movq %rax, (%rsi,%r8,8)`; indexed RMW, no pointer induction.
- **Carry/borrow chain:** `%rcx` carry, `%rdx` high word (`adcq $0x0,%rdx`),
  `%rax` low, `%r9` multiplier 10.
- **Per-iteration relation:** `s_i + B·c_{i+1} = 10·h_i + c_i`, `c_0 = d`;
  `W = B^i`, δ = 0.
- **Exit/postcondition:** `z = lowdigits (10n + d) k`,
  `C_RETURN = word (highdigits (10n + d) k)` (`MulAddConst`, `xcii278`).

### 2.2 S3 analogues

#### `x86.bignum_amontredc` — object `.bench/s2n-bignum/x86/generic/bignum_amontredc.o`

- **Shape:** `nested_loop`, `n = 113`, loops 5, nested 1, calls 0 → S3.
- **Loops:** copy `[0x8f,0x9d]` (bound `%rbx`, up), pad `[0xa7,0xb1]`
  (bound `%rdi`, up), inner Montgomery `[0xe6,0x108]` (bound `%r13`, down),
  outer Montgomery `[0xc2,0x135]` (bounds `%r10`, `%r9`, up; contains the inner
  loop), corrective `[0x143,0x15a]` (bound `%rdi`, up).
- **Write form:** indexed stores to `z`: copy `movq %rax,(%rsi,%r14,8)` at
  `0x93`, pad `movq %rbx,(%rsi,%r14,8)` at `0xa7`, inner shifted window
  `movq %rax,-0x8(%rsi,%rbx,8)` at `0xfa`, outer
  `movq %r11,-0x8(%rsi,%rdi,8)` at `0x12a`; the `-8` is the δ = −1 window.
- **Carry/borrow chain:** `%r11` high/carry (`adcq (%rsi,%rbx,8),%r11`,
  `adcq $0x0,%r15` twice), `%r12` low, `%rbp` the Montgomery multiplier `d`;
  `%r15` is the top carry.
- **Per-iteration relation:** `d = z_0·w MOD B`, `w = −m_0^{-1} MOD B`; per
  inner limb `z'_{j-1} + B·c_{j+1} = z_j + d·m_j + c_j`; `W = B^(j−1)`,
  δ = −1.
- **Exit/postcondition:** `(ODD n ==> (z == inverse_mod n (2^(64p)) *
  lowdigits a (k+p)) (mod n))` (`amont_lowdigits`, `xcii278`); corrective loop
  after the outer loop.

#### `arm.bignum_montredc` — object `.bench/s2n-bignum/arm/generic/bignum_montredc.o`

- **Shape:** `nested_loop`, `n = 85`, loops 6, nested 1, calls 0 → S3.
- **Loops:** copy `[0x48,0x58]` (`x8`, up), pad `[0x64,0x70]` (`x0`, up),
  inner Montgomery `[0xa4,0xd0]` (`x0`, down), outer Montgomery `[0x80,0x104]`
  (`x0`, `x2`, `x5`, up), compare `[0x10c,0x120]` (`x0`, down), corrective
  `[0x130,0x14c]` (`x0`, down).
- **Write form:** indexed stores `str x13,[x1,x7,lsl #3]` (copy),
  `str xzr,[x1,x7,lsl #3]` (pad), `str x11,[x1,x12,lsl #3]` (inner; the index
  is `j−1`), `str x10,[x1,x8,lsl #3]` (outer top), `str x13,[x1,x8,lsl #3]`
  (corrective). The inner `j−1` is δ = −1.
- **Carry/borrow chain:** `x14` the top carry `c` (`adcs x10,x10,x14`,
  `adc x14,xzr,xzr`), `x10` high `h` (`umulh`), `x11` low `e`, `x9` the
  multiplier `d`; the corrective loop uses `sbcs` into `xzr`.
- **Per-iteration relation:** same Montgomery window as `amontredc`:
  `z'_{j-1} + B·c_{j+1} = z_j + d·m_j + c_j`, `d = z_0·w MOD B`;
  `W = B^(j−1)`, δ = −1.
- **Exit/postcondition:** Montgomery reduce `z = (x' / 2^(64p)) MOD m`, with a
  final conditional subtract of `m` driven by the `cmp` loop. This is the
  exact operation family of the sealed `x86.bignum_montredc`.

#### `x86.bignum_montifier` — object `.bench/s2n-bignum/x86/generic/bignum_montifier.o`

- **Shape:** `nested_loop`, `n = 290`, loops 20, nested 4, calls 0 → S3.
- **Loops:** 20 candidate loops; the two that matter for the shape are the
  multiply loop `[0xd4,0xf0]` (`%rdi`, up) and the Montgomery outer
  `[0x32b,0x37f]` (`%r11`, down) with inner `[0x34f,0x371]` (`%r8`, down).
  The full 20-loop list is in the classifier output; only the multiply /
  Montgomery pair is the arithmetic core.
- **Write form:** indexed stores to the temp `(%r13,%rbx,8)` and destination
  `(%rsi,%rbx,8)` / `(%rsi,%rbp,8)` (e.g. `movq %rax,(%rsi,%rbx,8)` at
  `0xe3`, `0x11d`); indexed stores, no pointer induction.
- **Carry/borrow chain:** `%rdx:%rax` product pair, `%r8`/`%r9`/`%r11`/`%rcx`
  carry and borrow (`adcq`, `sbbq`), as in the multiply and Montgomery blocks.
- **Per-iteration relation:** repeated Montgomery square/multiply,
  `z := z^2 MOD m` / `z := z·x MOD m`; the leaf is the same
  `W = B^(j−1)`, δ = −1 window. The whole routine computes
  `2^(128k) MOD m`.
- **Exit/postcondition:** `(ODD m ==> z = 2 EXP (128 * val k) MOD m)`
  (`const_pow_mod`, `xcii278`).

#### `arm.bignum_cdiv` — object `.bench/s2n-bignum/arm/generic/bignum_cdiv.o`

- **Shape:** `multiple_loops`, `n = 131`, loops 2, nested 0, calls 0 → S3.
- **Loops:** modulus remainder `[0xc4,0xe8]` (`x6`, down; no store) and the
  quotient loop `[0x1b4,0x200]` (`x2`/`x0`, up; stores quotient digits).
- **Write form:** indexed store `str x12,[x1,x6,lsl #3]` at `0x1e4`;
  indexed store, no pointer induction.
- **Carry/borrow chain:** `x13` high, `x12` low, `x14` carry
  (`adcs x13,x13,x12`, `adc x13,x13,xzr`), `x5` the reciprocal, `x7` product
  low; the pre-loop `mul`/`umulh` ladder normalizes the divisor.
- **Per-iteration relation:** long division `a = m·q + r`; the `modloop`
  accumulates `r`, the `loop` writes quotient digits; `W = B^i`, δ = 0.
- **Exit/postcondition:** `z = lowdigits (a DIV val m) k`,
  `C_RETURN = word (a MOD val m)` (`DivExact`, `xcii279` for the x86 sibling;
  the ARM x86-free postcondition is the ARM `cdiv` shape).

#### `arm.bignum_cmnegadd` — object `.bench/s2n-bignum/arm/generic/bignum_cmnegadd.o`

- **Shape:** `multiple_loops`, `n = 48`, loops 2, nested 0, calls 0 → S3.
- **Loops:** main `[0x44,0x70]` (`x3`, down) and tail `[0x98,0xac]`
  (`x0`, down); the single-limb prologue `[0x14,0x40]` is unrolled, not a
  candidate loop.
- **Write form:** pointer-stride RMW. The first store is `str x9,[x1]` at
  `0x34`; the main and tail stores are `str x9,[x1,x5]` at `0x64`/`0x88`/
  `0xa4`, with the pointer induction `add x5,x5,#8` at `0x68`.
- **Carry/borrow chain:** `x6` high carry, `CF` the low carry/borrow, `x9`
  low (`adcs x9,x9,x6`, `sbcs x9,x9,xzr`), `x7` product low, `x8 = MVN x8`
  the two's-complement negated multiplicand. The final `cset x0,lo` folds the
  borrow out.
- **Per-iteration relation:** `z'_i + B·c_{i+1} = z_i + c_i − c·a_i`; the
  kernel-checked invariant (`arm/proofs/bignum_cmnegadd.ml:268-271`) is
  `z_{<i} = lowdigits(d,i) − c·lowdigits(a,i) + B^i·(c − CF − X6)`.
  `W = B^i`, δ = 0.
- **Exit/postcondition:**
  `&(bignum_from_memory (z,p)) = (&d − &(val c) * &a) rem &2^(64p)` and
  `B^p·val(C_RETURN) = d − c·a` under `n <= p` (`linear_minus`, `xcii279`).

#### `x86.bignum_cmadd` — object `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`

- **Shape:** `multiple_loops`, `n = 43`, loops 2, nested 0, calls 0 → S3.
- **Loops:** main `[0x31,0x52]` (`%rcx`, down) and tail `[0x6f,0x79]`
  (`%rdi`, down).
- **Write form:** indexed RMW `adcq (%rsi,%r10,8),%r11` at `0x31` and indexed
  store `movq %rax,(%rsi,%r10,8)` at `0x45` (main), then pointer-stride tail
  `adcq %r11,(%rsi,%r10,8)` at `0x6f`.
- **Carry/borrow chain:** `%r11` high carry, `%rdx:%rax` product pair
  (`mulq %r9`), `%rbx` the `sbbq %rbx,%rbx` borrow mask that repairs the high
  word; the final `adcq $0x0,%r11` closes the top carry.
- **Per-iteration relation:** `z'_i + B·c_{i+1} = z_i + c_i + c·a_i`
  (additive sibling of `cmnegadd`); the kernel-checked invariant
  (`arm/proofs/bignum_cmadd.ml:260-261`) is
  `B^i·CF + z_{<i} = lowdigits(d,i) + c·a`. `W = B^i`, δ = 0.
- **Exit/postcondition:** `z = lowdigits (d + val c * a) p`,
  `C_RETURN = word (highdigits (d + val c * a) p)`. The parser's
  `LinearMinus` branch is sign-agnostic and matches this `+` shape too; the
  sign is a decoded role, not a separate `VarArith` form (§3).

#### `x86.bignum_ksqr_16_32` — object `.bench/s2n-bignum/x86/fastmul/bignum_ksqr_16_32.o`

- **Shape:** `straight_line`, `n = 619`, loops 0, nested 0, calls 0, large →
  S3. No loop counter and no loop bound; this is a fixed-size 16×16 → 32
  square.
- **Write form:** unrolled fixed-offset stores (no index register), e.g. the
  `mulpadd` macro at `0x12` onward `mulxq 0x8(%rsi), %r9, %rax` and
  `adcxq`/`adoxq` into the output window; writes are at fixed displacements,
  not an indexed store or a pointer induction.
- **Carry/borrow chain:** two independent carry chains, `adcx` (CF, `%r8`
  accumulator) and `adox` (OF, `%r9` accumulator), with the `mulx` product
  pair `%rax`/`%rcx`. This is the x86 `mulx` dual-carry shape.
- **Per-iteration relation:** no `i`; the column sum
  `Σ_k B^k z_k = (Σ_j B^j x_j)^2` with `W = B^k` fixed and δ = 0. The
  `mulpadd` macro places the product at the `i+j` window.
- **Exit/postcondition:** `z = x^2` over 32 fixed limbs; no loop invariant.

### 2.3 S4 analogues

#### `arm.bignum_modexp` — object `.bench/s2n-bignum/arm/generic/bignum_modexp.o`

- **Shape:** `call_heavy`, `n = 417`, loops 28, nested 6, calls 8 → S4. The
  call targets are the inlined Montgomery/multiply/mux helpers; the classifier
  counts the raw call instructions.
- **Loops:** 28 candidate loops; the outer exponent loop is `[0x47c,0x528]`
  (nested Montgomery/madd inner loops at `[0x488,0x4b0]` and `[0x4e0,0x50c]`),
  the bit loop is `[0x178,0x198]`, and the final `muxloop` is `[0x668,0x67c]`.
  The full list is in the classifier output.
- **Write form:** indexed stores to the result `str x9,[x1,x4,lsl #3]` /
  `str x7,[x1,x4,lsl #3]` (`0x1fc`, `0x230`) and to the temp/other arrays
  `[x3,x4,lsl #3]`; indexed stores, no pointer induction.
- **Carry/borrow chain:** `x9`/`x10` high and `x11` low inside the Montgomery
  blocks (`adcs`, `umulh`, `adc`), plus `csetm` masks; the exponent loop itself
  is bitwise.
- **Per-iteration relation:** per exponent bit `z := z^2 MOD m` or
  `z := z·x MOD m`, with the leaf Montgomery window `W = B^(j−1)`, δ = −1;
  the outer relation is `z = x^y MOD n`, not a single `W = B^(i+δ)`.
- **Exit/postcondition:** `(ODD n ==> z = (x EXP y) MOD n)` (`pow_mod`,
  `xcii279`).

#### `arm.bignum_kmul_16_32` — object `.bench/s2n-bignum/arm/fastmul/bignum_kmul_16_32.o`

- **Shape:** `call_heavy`, `n = 733`, loops 0, nested 0, calls 3 → S4.
- **Write form:** unrolled `stp`/`str` to the temp `[x28,#off]` and the
  destination; fixed offsets, no index register.
- **Carry/borrow chain:** `sbcs` borrow mask `x29` and the `x10`–`x17` limb
  window, with `adcs xN,xN,xzr` carry propagation; the callee is the
  Karatsuba half-product.
- **Per-iteration relation:** no loop; fixed-size `z = x·y` over 32 limbs,
  `W = B^k`; the callee composition supplies the half-size products.
- **Exit/postcondition:** `z = x*y` over 32 fixed limbs; no loop invariant.

---

## 3. Machinery map

The constructors named here are the ones the tree actually contains:

- the decoded `muladd_const` route (`decode_muladd_const` /
  `decode_muladd_const_answer`, `muladd_const_partial_tactic`,
  `muladd_const_answer_tactic`, `MULADD_FOLD_N` in `tools/muladd_check.ml`);
- the store-conservation / `WriteFootprint` constructor
  (`decode_store_footprint`, `store_conservation_close`,
  `zero_trip_conservation_close`, `MADD_ZERO_TRIP_CLOSE_TEMPLATE`);
- the positional renderer (`PositionalRelation` / `render_positional_relation`);
- the defect operator (`defect.rs`, `reduce_residual`,
  `derive_overflow_correction`);
- the fixed-size x86 product classifier
  (`shape::classify_mulx_dual_carry`, six accepted 4_8/6_12/8_16 tasks);
- the multi-tail add/sub close (`arith_partial_tactic`, `arith_close_arm`,
  `arith_close_x86`, `arith_close_x86_sub`).

| analogue | parsed form | constructor(s) that apply | missing decoded role(s) / lemma(s) | gap |
| --- | --- | --- | --- | --- |
| `x86.muladd10` | `muladd_const` | decoded `muladd_const` route, `WriteFootprint`, positional, defect | none (closed, XCII.321/323) | none |
| `x86.divmod10` | `divrem_const` | positional, `WriteFootprint` (indexed store) | `DIVREM_CONST_FOLD_N`; roles: constant divisor / magic multiplier, remainder register, quotient-limb register, base, counter direction | arithmetic + structural |
| `x86.cdiv_exact` | `div_exact` | positional, `WriteFootprint` | `DIV_EXACT_FOLD_N`; roles: divisor normalization (`bsf`/`shr`), reciprocal, quotient/remainder pair | arithmetic + structural |
| `x86.amontredc` | `amont_lowdigits` | positional (nested), `WriteFootprint`, defect | `MONT_REDC_FOLD_N`; roles: outer `i`, inner `j`, `w`, `d`, carry `c`, `z`/`m`/`x` bases | arithmetic + structural (nested) |
| `arm.montredc` | `amont_lowdigits` | positional (nested), `WriteFootprint`, defect | same Montgomery fold; plus the corrective compare/subtract role | arithmetic + structural (nested + tail) |
| `x86.montifier` | `const_pow_mod` | positional, `WriteFootprint` | `CONST_POW_MOD_FOLD`; 20-loop phase map (copy/shuffle/normalize/bit/mul/rem/double/correct/mont) | arithmetic + structural |
| `arm.cdiv` | `div_exact` | positional, `WriteFootprint` | `DIV_EXACT_FOLD_N`; roles as `x86.cdiv_exact`, plus the disjoint `modloop` phase | arithmetic + structural (2-phase) |
| `arm.cmnegadd` | `linear_minus` | store-conservation/`WriteFootprint`, positional, defect | `LINEAR_FOLD_N`; roles: operand bases, multiplicand, addend `d`, carry low/high, **sign/borrow** | arithmetic + structural (sign + roles) |
| `x86.cmadd` | `linear_minus` (parser is sign-agnostic) | store-conservation/`WriteFootprint`, positional, defect | `LINEAR_FOLD_N` (additive sign); roles: `%r11` carry, `%rdx:%rax` product, `%rbx` borrow mask | arithmetic + structural (sign split) |
| `x86.ksqr_16_32` | fixed-size product (no `VarArith`) | `shape::classify_mulx_dual_carry` (4_8/6_12/8_16 only) | admission of the 16_32 window and the `ksqr` op; no new algebra | structural (scale/registration) |
| `arm.modexp` | `pow_mod` | nothing yet | callee-summary composition; `POW_MOD_FOLD` over the exponent bits | structural (composition) + arithmetic |
| `arm.kmul_16_32` | fixed-size product (call-heavy) | nothing yet | callee-summary composition for the three calls | structural (composition) |
| `arm.cmod` | `word_mod` | positional (loop) only; **no** `WriteFootprint` (no store) | `WORD_MOD_FOLD_N`; roles: divisor, dividend base, counter, remainder | arithmetic |

Notes that matter for honesty:

- **`linear_minus` is sign-agnostic.** The parser branch
  (`src/tools/emit.rs:6317-6322`) matches both `&d + &(val c) * &a` and
  `&d - &(val c) * &a`; the `needs()` text says "d − c*a". A route built on it
  must decode the sign (or split the form) before claiming it handles
  `cmnegadd` and `cmadd`; this is a structural gap, not a lemma.
- **`x86.bignum_cmadd` shares the `cmnegadd` shape but not its sign.** It is
  the same-architecture, same-loop exposed analogue; it is the cheaper
  additive calibration for the signed `cmnegadd` fold, and it is not a sealed
  target.
- **The `mulx-dual-carry` route is not a loop route.** `x86.ksqr_16_32` has no
  loop; it is the S3 `straight_line` analogue and the applicable constructor is
  the fixed-size product classifier, not the positional/store-conservation
  loop route.
- **`x86.cmod` cannot use the store-conservation constructor** because it has
  no memory write; only the positional renderer applies.

---

## 4. Ordered plan

### 4.0 What "after `x86.bignum_madd`" means here

`x86.bignum_madd` is S3 `nested_loop` (52 instructions, 2 loops, 1 nested;
classified below), and XCII.324 records it as **Deliverable B**: the decoded
relation and roles are fixed, but the answer assembly is ARM-specific and the
default route refuses (`ARM_SIM_TAC` unbound). So x86 `madd` does **not** yet
produce an observed strict ledger and does **not** yet satisfy the S3 gate.

If x86 `madd` is closed later (per the XCII.327 plan), S3 is satisfied and the
only un-satisfied stratum is S4. This plan still puts one S3 route ahead of S4
because (a) x86 `madd` is currently a refusal and (b) the S3 Montgomery route
is the same nested shape and is the calibration the x86 `madd` transfer needs.

### 4.1 Recommended next route: S3 nested Montgomery on `arm.bignum_montredc`

- **Exact exposed analogue and object:**
  `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT`,
  `.bench/s2n-bignum/arm/generic/bignum_montredc.o`
  (sha256 `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412`).
- **Why this one:**
  1. It is the exact-operation exposed analogue of the sealed
     `x86.bignum_montredc` (both S3 `nested_loop`); the sealed target is one of
     the 12, so the route directly de-risks a registered target.
  2. It has the same nested outer/inner + RMW-store structure as
     `x86.bignum_madd`: outer counter, inner Montgomery loop, shifted store at
     `j−1`, top carry `c`, corrective tail. The `WriteFootprint` /
     `store_conservation_close` / `PositionalRelation` / defect constructors
     already exist from the `madd` work.
  3. The ARM answer assembly already exists (`arm.bignum_madd` closes), so the
     XCII.324 x86-backend blocker is avoided; this route is the one that can
     actually produce a captured strict ledger now.
  4. It is the smallest nested Montgomery analogue: 85 instructions, 6 loops,
     1 nested, versus `x86.bignum_amontredc` (113, 5/1) and `arm.bignum_cdiv`
     (131, 2/0).
  5. T11.53.9.2 explicitly names Montgomery reduction as one of the shapes to
     build.
- **Smallest first milestone (partial route + capture):**
  register an `AMontLowdigits` partial path that instantiates the decoded
  outer/inner skeleton and the Montgomery leaf, reusing
  `outer_loop_partial_tactic` + `store_conservation_close`. Then run the
  existing capture harness on the exposed object and record the actual
  `EMITTED_SUBGOALS`.
  - **Residual count:** **not measured in this read-only pass; the milestone
    receipt must record it.** The calibration is: the `madd` outer-loop
    partial leaves **4** subgoals (`xcii161`/`xcii162`, `EMITTED_SUBGOALS=4`)
    and the single-loop `muladd_const` partial leaves **5** (`xcii318` §5).
    A two-level nested `ENSURES_WHILE` skeleton emits at least the while-rule
    goals per level (5 each, XCII.318), so a residual below 10 before the leaf
    fold would be surprising; the exact value must be measured, not predicted.
- **Dry-run gate it would satisfy:** **S3 `nested_loop`** (one exposed
  analogue with an observed strict ledger + firing control). It would not
  satisfy the S3 `multiple_loops` or S3 `straight_line` sub-shapes; those need
  their own analogues (§4.2–§4.4).
- **Acceptance path if it closes:**
  1. official judge `OK` on the single exposed task (combine → run →
     collect; `judge.txt` exactly `OK`);
  2. genuine dependency-closed replay `PASS`, mask `[1,2,3]`, `nhyps=0`,
     `nfrees=0`;
  3. coverage `unsupported → official_accepted` for the one row; total
     **256/898** if `x86.bignum_madd` is still `superseded`, **257/898** if
     `x86.bignum_madd` has also closed;
  4. provenance label measured against
     `.bench/s2n-bignum/arm/proofs/bignum_montredc.ml` (`structural` or
     `mixed`, chosen by the token measurement, never assumed);
     `construction = generated`;
  5. append to `xcii25-dependency-closed-replay.json`,
     `xcii22-provenance-audit.json`, `evidence-dimensions.csv`,
     `evidence-keys.csv`, `artifact-bindings.csv`; update
     `coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`,
     `README.md`, `research/CLAIMS.md`;
  6. keep the sealed manifest/freeze invariant (`coverage-at-freeze.csv`,
     `frozen.json`); re-freeze only if the emitter changes.
- **Risks / what must not be claimed:**
  - No sealed target is probed; the sealed `x86.bignum_montredc` was not read
    or run.
  - The ARM analogue does **not** test the x86 backend; the x86 transfer
    (`x86.bignum_amontredc` / sealed `x86.bignum_montredc`) remains blocked on
    the XCII.327 backend.
  - The Montgomery fold (`d = z_0·w MOD B` plus the shifted window) and the
    corrective compare/subtract are the real arithmetic gap; a partial route
    may leave more than the while-rule goals.
  - Do not claim S3 `multiple_loops`, S3 `straight_line`, or S4 from this
    route.
  - Do not claim a residual count before the capture records it.

### 4.2 Next after that: S3 multiple-loop linear route on `arm.bignum_cmnegadd`

- **Analogue/object:** `arm.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT`,
  `.bench/s2n-bignum/arm/generic/bignum_cmnegadd.o`
  (sha256 `de8b200f429dd2cf6fabdebd6b1e79e913db6412a9c650d8be9f65e6dd4772f0`).
- **Why:** the exact-op exposed analogue of the sealed `x86.bignum_cmnegadd`
  (both S3 `multiple_loops`); 48 instructions, 2 loops. The
  store-conservation/`WriteFootprint`, positional and defect constructors apply
  directly; the missing pieces are a `LINEAR_FOLD_N` lemma and the sign /
  borrow roles.
- **Smaller calibration:** `x86.bignum_cmadd` (43 instructions, same 2-loop
  RMW shape) is the additive sibling; do it first if the signed window is the
  blocker, but it is not a sealed target.
- **Gate:** S3 `multiple_loops`.
- **Residual:** measure; the multi-tail `add`/`sub` partials in the tree leave
  2–4 subgoals (`xcii158`/`xcii159`), but the `LinearMinus` fold is new.

### 4.3 S3 straight-line large route on `x86.bignum_ksqr_16_32`

- **Analogue/object:** `x86.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT`,
  `.bench/s2n-bignum/x86/fastmul/bignum_ksqr_16_32.o`
  (sha256 `824016a26c0b8b47a72a1289dcedca07c867dab7bd459ef59ec541cd91f741ab`).
- **Why:** the same-family (`16_32`), S3 `straight_line` exposed analogue of
  the sealed `x86.bignum_kmul_16_32`; the `mulx` dual-carry constructor
  already closes six 4_8/6_12/8_16 x86 products. This is the cheapest S3
  `straight_line` route if the 16_32 window is admitted.
- **First milestone:** point `classify_mulx_dual_carry` at the 16_32 object;
  if it admits the window, the partial is the column-sum/assembly bridge, not
  a loop invariant. If it does not, record the exact classifier refusal
  (window / ALLPAIRS / scale) and stop.
- **Gate:** S3 `straight_line` (large). Not a loop route.
- **Risk:** the 16_32 body is 619 instructions; the dual-carry classifier may
  be scale-limited. Do not claim the 16_32 window is admitted until tested.

### 4.4 S4 route on `arm.bignum_modexp` (blocked; no small first milestone)

- **Analogue/object:** `arm.bignum_modexp.BIGNUM_MODEXP_CORRECT`,
  `.bench/s2n-bignum/arm/generic/bignum_modexp.o`
  (sha256 `c0cc7e52f67707b411b86ab42279bb2aa53cea5c68fb3ce86223e7ad546c9ec4`).
- **Why:** the exact-op exposed analogue of the sealed
  `x86.bignum_modexp` (both S4 `call_heavy`, 28 loops, 6 nested, 8 calls).
- **Blocker:** S4 is `call_heavy`; the sealed construction path refuses before
  obligations exist because it has no callee-summary composition rule
  (`xcii227`). Without a composition rule there is no invariant to certify, so
  the dry-run gate cannot be observed on this analogue. The smallest
  first milestone is not a partial route; it is the composition rule itself.
- **Alternative S4 analogue:** `arm.bignum_kmul_16_32` (S4 `call_heavy`,
  3 calls, same family as the sealed `arm.bignum_ksqr_16_32`) has the same
  composition blocker and no loop invariant.
- **Recommendation:** do not start S4 until a callee-composition rule is
  designed; do not claim S4 is reachable by the S3 routes.

### 4.5 Why not the other candidates first

- `x86.bignum_cdiv_exact` / `x86.bignum_divmod10` — S2. The S2 gate is already
  satisfied by `x86.muladd10`; they do not advance the remaining strata. They
  are the natural warm-ups for the word-division route after the Montgomery
  route.
- `x86.bignum_amontredc` — same route as `arm.bignum_montredc` but the x86
  backend is blocked (XCII.324); use it as the first x86 transfer, not the
  first milestone.
- `x86.bignum_montifier` — 290 instructions, 20 loops, 4 nested; the
  constant-power phase map is much larger than the Montgomery leaf.
- `x86.bignum_cmod` — S3 but no exposed S3 analogue; the only same-op analogue
  is S2. Building on `arm.bignum_cmod` would not satisfy the S3 gate for the
  large-single-loop shape.

---

## 5. Coverage math

Current state (`research/axis-a/coverage-summary.json`): **255/898**
`official_accepted` (arm 120, x86 135), 642 `unsupported`, 1 `superseded`
(`x86.bignum_madd.BIGNUM_MADD_CORRECT`).

Each proposed route is one exposed analogue and therefore one row. "Delta" is
the change if that single row closes; the totals are cumulative only where
stated. The sealed targets are **gated**, not proved: the primary count on a
sealed target is observed only in the registered pilot run.

| # | proposed route | exposed analogue (row) | delta | total if this is the only close | sealed target(s) gated by the registered run |
| --- | --- | --- | ---: | ---: | --- |
| 4.1 | S3 nested Montgomery | `arm.bignum_montredc` | +1 | 256 | `x86.bignum_montredc` |
| 4.2 | S3 multiple-loop linear | `arm.bignum_cmnegadd` | +1 | 256 | `x86.bignum_cmnegadd` |
| 4.2a | additive calibration | `x86.bignum_cmadd` | +1 | 256 | none directly (same shape as `cmnegadd`) |
| 4.3 | S3 straight-line product | `x86.bignum_ksqr_16_32` | +1 | 256 | `x86.bignum_kmul_16_32` |
| 4.4 | S4 pow-mod | `arm.bignum_modexp` | +1 | 256 | `x86.bignum_modexp` |
| — | S3 nested Montgomery (x86) | `x86.bignum_amontredc` | +1 | 256 | `arm.bignum_amontredc` |
| — | S3 nested const-pow | `x86.bignum_montifier` | +1 | 256 | `arm.bignum_montifier` |
| — | S3 multiple word division | `arm.bignum_cdiv` | +1 | 256 | `x86.bignum_cdiv` |
| — | S2 word division | `x86.bignum_divmod10` | +1 | 256 | `arm.bignum_divmod10` |
| — | S2 word division | `x86.bignum_cdiv_exact` | +1 | 256 | `arm.bignum_cdiv_exact` |
| — | S3 nested Montgomery (exact op) | `arm.bignum_montredc` (already 4.1) | — | — | `x86.bignum_montredc` |
| — | S4 call-heavy product | `arm.bignum_kmul_16_32` | +1 | 256 | `arm.bignum_ksqr_16_32` |
| — | S4 call-heavy product | `x86.bignum_ksqr_32_64.LOCAL_KSQR_16_32` | +1 | 256 | `arm.bignum_ksqr_16_32` |
| — | S4 call-heavy product | `arm.bignum_ksqr_32_64` | **0** (no coverage row) | 255 | `arm.bignum_ksqr_16_32` (construction only) |

Cumulative arithmetic, all conditional on every route closing:

- Current: **255**.
- Plus the two S2 word-division routes: 257.
- Plus the seven S3 routes (`arm.montredc`, `x86.amontredc`, `x86.montifier`,
  `arm.cmnegadd`, `arm.cdiv`, `x86.cmadd`, `x86.ksqr_16_32`): 264.
- Plus the four S4 coverage-bearing routes (`arm.modexp`, `arm.kmul_16_32`,
  `x86.ksqr_32_64.LOCAL_KSQR_16_32`, `x86.kmul_32_64.LOCAL_KMUL_16_32`): 268.
- If `x86.bignum_madd` also moves `superseded → official_accepted`: 269.
- `arm.bignum_ksqr_32_64` cannot add a row; it is not in `coverage.csv`.

The 12 sealed targets are **not** in this arithmetic. They are reached only by
the registered run; the exposed analogue is the dry-run gate for the stratum,
not a proof of the sealed target.

Stratum-level gate status after the recommended sequence:

| stratum | gate satisfied by | still needed |
| --- | --- | --- |
| S2 | `x86.bignum_muladd10` (done) | none (the word-division S2 analogues are extra, not required) |
| S3 | `arm.bignum_montredc` (4.1) | if the pilot is to be meaningful for the S3 sub-shapes: `arm.bignum_cmnegadd`/`x86.bignum_cmadd` (multiple), `x86.bignum_ksqr_16_32` (straight-large), and a large-single analogue for `x86.bignum_cmod` (none exposed) |
| S4 | none yet | a callee-composition rule plus `arm.bignum_modexp` or `arm.bignum_kmul_16_32` |

---

## 6. Reproduction

All commands are read-only and were run from `/mnt/1tb_kingston/Tekmerion`.

```
free -g
git --no-pager status --short
python3 -c 'import csv; ...'      # coverage.csv status queries (§1, §5)
python3 tools/classify_sealed_targets.py --out /tmp/recheck.json   # not run; the
  # classifier functions were imported directly for the exposed objects, so the
  # sealed manifest and its digest checks were not touched:
python3 - <<'PY'
import importlib.util
spec=importlib.util.spec_from_file_location("cl","tools/classify_sealed_targets.py")
m=importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
# disassemble(object, "llvm-objdump", arch) -> parse_disassembly ->
# candidate_loops -> nesting -> classify_shape -> assign_stratum
PY
llvm-objdump -d --no-show-raw-insn <object>   # shape census
sha256sum <object>                            # identity
```

Analogue object digests (committed `.o`):

| object | sha256 |
| --- | --- |
| `arm/generic/bignum_montredc.o` | `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412` |
| `x86/generic/bignum_amontredc.o` | `78751734959ed787a1bafced540c5a7feaf4b7eeeb05881d64f5b4f4c92a86f6` |
| `x86/generic/bignum_montifier.o` | `dbc069af240b7207ef8d2b6ace7a29d2792f057bb8f5b010bf7a61c267869a57` |
| `arm/generic/bignum_cmnegadd.o` | `de8b200f429dd2cf6fabdebd6b1e79e913db6412a9c650d8be9f65e6dd4772f0` |
| `x86/generic/bignum_cmadd.o` | `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` |
| `arm/generic/bignum_cdiv.o` | `af2d619a2dfab799f6b647efe94efbf7182ee2138232f78b8a0adbc1df6ba4d3` |
| `x86/generic/bignum_divmod10.o` | `8d764d21bd9b9371cd94a701bb2f8fc7ac034ca1761950158c2ebfdff1f0eb08` |
| `x86/generic/bignum_cdiv_exact.o` | `0547eb1b5924dbd176a74455e9843bd30ac128acd9b1badf9bbb4830fa9c9fda` |
| `x86/fastmul/bignum_ksqr_16_32.o` | `824016a26c0b8b47a72a1289dcedca07c867dab7bd459ef59ec541cd91f741ab` |
| `arm/generic/bignum_modexp.o` | `c0cc7e52f67707b411b86ab42279bb2aa53cea5c68fb3ce86223e7ad546c9ec4` |
| `arm/fastmul/bignum_kmul_16_32.o` | `544a9d52eeab9adaf510457edc86b72ca50bf21070d6587202bfe29332eb7954` |
| `arm/generic/bignum_cmod.o` | `f701a400e141e50218817d6e3a5931e1695b9112b6f5003b72885766663e86ac` |
| `x86/generic/bignum_muladd10.o` | `df6094493414a2d1326d48a9fbd98054c72a3a987f83191dacadf6c4b419b117` |

Classifier output for the census (actual run; `n` = decoded instructions,
`calls` = raw call instructions, `large` = `n >= 100`):

```
x86/generic/bignum_divmod10.o          n=23   loops=1 nested=0 calls=0 large=False  single_loop      S2
x86/generic/bignum_cdiv_exact.o        n=67   loops=1 nested=0 calls=0 large=False  single_loop      S2
x86/generic/bignum_muladd10.o          n=17   loops=1 nested=0 calls=0 large=False  single_loop      S2
x86/generic/bignum_amontredc.o         n=113  loops=5 nested=1 calls=0 large=True   nested_loop      S3
arm/generic/bignum_montredc.o          n=85   loops=6 nested=1 calls=0 large=False  nested_loop      S3
x86/generic/bignum_montifier.o         n=290  loops=20 nested=4 calls=0 large=True  nested_loop      S3
arm/generic/bignum_cdiv.o              n=131  loops=2 nested=0 calls=0 large=True   multiple_loops   S3
arm/generic/bignum_cmnegadd.o          n=48   loops=2 nested=0 calls=0 large=False  multiple_loops   S3
x86/generic/bignum_cmadd.o             n=43   loops=2 nested=0 calls=0 large=False  multiple_loops   S3
arm/generic/bignum_cmadd.o             n=40   loops=2 nested=0 calls=0 large=False  multiple_loops   S3
x86/fastmul/bignum_ksqr_16_32.o        n=619  loops=0 nested=0 calls=0 large=True   straight_line    S3
arm/generic/bignum_cmod.o              n=81   loops=1 nested=0 calls=0 large=False  single_loop      S2
arm/generic/bignum_modexp.o            n=417  loops=28 nested=6 calls=8 large=True  call_heavy       S4
arm/fastmul/bignum_kmul_16_32.o        n=733  loops=0 nested=0 calls=3 large=True   call_heavy       S4
x86/fastmul/bignum_ksqr_32_64.o        n=1024 loops=0 nested=0 calls=3 large=True   call_heavy       S4
arm/fastmul/bignum_ksqr_32_64.o        n=899  loops=0 nested=0 calls=6 large=True   call_heavy       S4
```

The 12 sealed rows are reproduced from `strata.json`:

```
S3 nested_loop     arm.bignum_amontredc      n=77   loops=5  nested=1 calls=0
S2 single_loop     arm.bignum_cdiv_exact     n=47   loops=1  nested=0 calls=0
S2 single_loop     arm.bignum_divmod10       n=19   loops=1  nested=0 calls=0
S4 call_heavy      arm.bignum_ksqr_16_32     n=541  loops=0  nested=0 calls=3
S3 nested_loop     arm.bignum_montifier      n=243  loops=20 nested=4 calls=0
S2 single_loop     arm.bignum_muladd10       n=16   loops=1  nested=0 calls=0
S3 multiple_loops  x86.bignum_cdiv           n=178  loops=2  nested=0 calls=0
S3 multiple_loops  x86.bignum_cmnegadd       n=48   loops=2  nested=0 calls=0
S3 single_loop     x86.bignum_cmod           n=107  loops=1  nested=0 calls=0
S3 straight_line   x86.bignum_kmul_16_32     n=936  loops=0  nested=0 calls=0
S4 call_heavy      x86.bignum_modexp         n=524  loops=28 nested=6 calls=8
S3 nested_loop     x86.bignum_montredc       n=121  loops=6  nested=1 calls=0
```

---

## 7. What this receipt does not claim

- No sealed target was probed, run, read, or closed. The 12 sealed query and
  proof files were not opened.
- No exposed analogue was built, captured, or judged. The residual counts are
  **not measured here**; the plan records the measurement and the calibration,
  and the milestone receipt must record the actual value.
- The x86 `madd` route remains a refusal (XCII.324); this receipt does not
  upgrade it.
- The S3 analogue does not satisfy the S3 `multiple_loops` or `straight_line`
  sub-shapes; S4 is not reachable without a callee-composition rule.
- The exposed-analogue acceptance, if it happens, is in-sample and
  `construction = generated`; it is not an independent-synthesis claim and it
  does not move the sealed manifest or the frozen target set.
