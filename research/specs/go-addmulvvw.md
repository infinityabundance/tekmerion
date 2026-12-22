# XCII.353 / T11.55.6.1 — Specification of Go's `addMulVVW` family

- **Revision:** XCII.357 (T11.56.6.1) — corrections applied. §9 lists the eight required
  corrections and where each landed; the receipt is
  `research/receipts/xcii357-go-spec-corrections.md`. The XCII.353 draft is preserved in
  git at commit `b3adf95`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created).
- **Status:** specification corrected, still unrun. This document is the *published,
  mechanically-derivable specification* that must precede the run; the run itself is **not
  executed** (memory gate: `available 22` GB at XCII.357, below the AGENTS §7a 36 GB gate —
  see §0).
- **Scope of this document:** derive the mathematical specification of Go's
  `addMulVVW`/`mulAddVWW`/`addVV`/`addMulVVWW` carry-chain family from the documented generic
  fallback semantics and the known ABI, and state exactly which fields must be read from a
  *supplied compiled object* to bind the spec to a concrete machine routine. Every field that
  cannot be fixed without an object is tagged **`to-derive-from-object`**; every field that
  must come from the pinned upstream source release is tagged **`to-derive`** (§2.6).
- **Not claimed here:** any proof of a Go object, any benchmark, any differential test against
  a Go binary, any coverage row, any statement about a model vendor. No Go source or object
  exists in this repository and none was fetched (constraint: no network, no toolchain).

---

## 0. Resource state and why no run is executed

Read-only `free -g` at task start (the only command run against the host besides `git` and
the tiny reference model of §3.2, which allocates a few MB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          99           9           0          16          26
```

Available memory is **26 GB** at XCII.353, below the 36 GB = 3 × 12 GB gate of AGENTS §7a.
Accordingly this task performs **no** `cargo`, HOL Light, `tools/cap.sh`, capture, or sweep. The
reference model of §3.2 is a pure-Python integer model; it is not a build and allocates no more
than a few MB.

Measured again at the XCII.357 revision (verbatim, same command):

```
               total        used        free      shared  buff/cache   available
Mem:             125         102           5           0          15          22
Swap:            125          69          55
```

Available memory is **22 GB**, still below the gate: the XCII.357 revision likewise performs no
build, no Go toolchain run and no capture. Its only executable step is the committed Python
oracle of §3.2 (`target/debug/spec_go_addmulvvw_oracle`, ≈1 s, a few MB of RSS), which
validates the *model*, not a Go binary.

---

## 1. Mathematical specification

### 1.1 The function

For `N` 64-bit limbs and radix `B = 2^64`, the target routine has the Go signature

```go
func addMulVVW(z, x *uint, y uint) (c uint)
```

with `z` and `x` pointing at arrays of exactly `N` limbs, and `y` a single word. It computes

```text
Z' = (Z + X·y) mod B^N ,        c = (Z + X·y) div B^N
```

where `X = Σ_{i<N} B^i·x_i`, `Z = Σ_{i<N} B^i·z_i`, and `Z' = Σ_{i<N} B^i·z'_i` is the
array `z` after the call. The returned `c` is the final carry. `N` is fixed per symbol:
`N = 1024/64 = 16`, `1536/64 = 24`, `2048/64 = 32` for the three siblings.

### 1.2 Per-limb recurrence

Running the loop from `i = 0` to `N-1`:

```text
c_0 = 0
t_i = z_i + x_i·y + c_i
s_i = t_i mod B              (written back to z_i)
c_{i+1} = t_i div B
```

so that, per limb,

```text
s_i + B·c_{i+1} = z_i + x_i·y + c_i ,      s_i = Z'_i .        (R)
```

This is the single carry-stream recurrence. `s_i` is the new digit at position `i`; `c_{i+1}`
is the carry into position `i+1`; `c_0 = 0` because the routine takes no incoming carry.

### 1.3 Ranges and the final-carry bound

All operands are 64-bit limbs: `0 <= x_i, z_i < B`, and `0 <= y < B`. The carried state stays
below the radix:

```text
t_i = z_i + x_i·y + c_i
    <= (B-1) + (B-1)² + (B-1)
    =  B² - 1                                                    (T)
< B²
```

hence `c_{i+1} = t_i div B <= B-1 < B` by induction from `c_0 = 0`. So every limb of the
carry stream is a genuine digit.

**Final-carry bound.** Write `S = Z + X·y`. Since `Z <= B^N - 1` and `X <= B^N - 1`,

```text
S <= (B^N - 1) + (B^N - 1)·y = (B^N - 1)(y + 1) < B^N·(y + 1) ,
```

so `c = S div B^N <= y` (the quotient is an integer strictly below `y + 1`). Thus the exact
bound for the routine as called (`c_0 = 0`) is

```text
0 <= c <= y < B .                                                (C)
```

The coarse bound `c < B` holds unconditionally; the tight bound `c <= y` uses `c_0 = 0`. If
the same per-limb chain is reused with an incoming carry `c_0 = cin < B` (the `mulAddVWW`
case, §1.6), the total is `X·y + cin <= (B^N - 1)·y + (B - 1) < B^N·(y + 1)`, so `c_N <= y`
still holds and is tight (take `y = B - 1`). The XCII.353 text said the bound relaxed to
`y + 1`; that was loose, not wrong. The oracle's `mulAddVWW` arm asserts the tight `c <= y`
on every vector (§3.2, §3.3).

The reference model of §3.2 asserts both (T)-derived digit bounds and (C) on every vector.

### 1.4 The state-free fold it instantiates, and the operand forcing function

The arithmetic heart of §1.2 is a *fold* over the weighted digit sum. The repository already
has it kernel-checked. `tools/muladd_check.ml` (XCII.317) proves

```text
MULADD_FOLD_N
|- !B a n h s c cin.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k+1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin
```

`MULADD_FOLD_N` has **no additive destination term**: its right-hand side is the pure product
`a·H`. `addMulVVW` additionally adds the destination's prior content `Z`. The fold that carries
that term is `MONT_FOLD_N` (XCII.345), which is the additive-carry generalisation of
`MULADD_FOLD_N` (with `MULADD_FOLD_N` the `z ≡ 0` instance):

```text
MONT_FOLD_N
|- !B d n (m z s c : num->num) cin.
     0 < B /\ cin < B /\ d < B /\
     (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k+1) = (z k + d * m k + c k) DIV B) /\
     (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * z k)
           + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
```

**Instantiation for `addMulVVW`.** Set

```text
d    := y                       (the scalar multiplier, a single word)
m k  := x k                     (limb read of *x at index k)
z k  := z_k                     (destination limb before the write)
s k  := z'_k                    (destination limb after the write)
cin  := 0
```

Then the recurrence premises of `MONT_FOLD_N` are exactly (R), and its conclusion is

```text
nsum {k | k < N} B^k·z'_k  +  B^N·c_N  =  nsum {k | k < N} B^k·z_k  +  y·nsum {k | k < N} B^k·x_k
```

i.e. `Z' + B^N·c = Z + y·X`. Combined with the digit bounds (§1.3) and `c < B`, radix
representation uniqueness (`DIV`/`MOD`) turns this into the div/mod form of §1.1. **The generic
path's per-limb fold therefore needs no new mathematical lemma** — it is a substitution instance
of a kernel-checked theorem. The `state-free` core is `MULADD_FOLD_N`; the destination term makes
the applicable lemma `MONT_FOLD_N`.

**Operand forcing function.** The bridge from the machine operand to the fold's constant binder
`a` is the function

```text
force_y : num -> (num -> num) ,     force_y(y)(k) = y      for all k
```

i.e. the multiplier is forced to the *single word* `y`, not a limb-indexed stream. It is typed
by `y < B` (so `a <= B` holds) and by the ABI binding (§2) that `y` is the third argument.
`X` and `Z` are forced to the limb streams read from the two pointer arguments. This forcing is
the only place where machine state enters the mathematics; it is precisely the obligation stated
in §5 as the expected first residual.

### 1.5 The ADX path: one global potential over live quantities, not two folds

The amd64 fast path uses `MULX` (BMI2 widening multiply: implicit `RDX` multiplicand, product
split `hi:lo` into two GPRs) and the two ADX carry chains `ADCX` (carry flag, CF) and `ADOX`
(overflow flag, OF). It is tempting to say "two independent chains, therefore two independent
folds, therefore add the two conclusions". That inference is **not valid** and is withdrawn
from the XCII.353 draft: the two chains may *share accumulator words*, a `hi` half of one
product is added to a register that already holds part of the next column, and the CF/OF flags
are consumed and redefined at different points of the unrolled schedule. A fold is a complete
carry-propagation chain over a column set; the machine has two *flag* chains, not necessarily
two complete column folds.

What is valid is a conservation argument over the whole live state, one decoded transition at
a time.

**Column and weight assignment.** Let `L(s)` be the finite set of live arithmetic quantities at
decode state `s` inside the routine body. Each `v ∈ L(s)` is one of:

- an *unconsumed multiplicand limb* `x_k`,
- an *unabsorbed destination limb* `z_k` (a memory word),
- a *committed digit* (a destination word already stored by the routine),
- an *intermediate word* in a GPR: a product half `lo_k`/`hi_k`, or a partial column sum,
- a *flag* — the CF or OF bit, i.e. a one-bit quantity with `val = bitval`.

Each `v` carries a column `κ(v) ∈ {0, …, N}` and a multiplicity `μ_v`, and its weight is

```text
w_v = μ_v · B^{κ(v)} ,      μ_v = y for an unconsumed multiplicand limb,  1 otherwise .
```

The multiplicand limb therefore enters with weight `y·B^k` (it stands for a contribution not
yet multiplied), while a product half `lo_k` enters with weight `B^k` and `hi_k` with
`B^{k+1}` — this is the correction to the XCII.353 draft, which gave the two halves no
separate positional weights. A flag that will be added into column `k` has weight `B^k`. A
committed digit sits at its own column, `κ = k`, `μ = 1`.

**The global potential.**

```text
Φ(s) = Σ_{v ∈ L(s)} w_v · val_s(v) .                                          (Φ)
```

`Φ` is a plain `num` for every reachable state; no term is interpreted, and the two chain
flags are ordinary one-bit summands, so "which chain carries what" never enters the
definition — only the columns do.

**Per-transition conservation (the checked relation).** For every instruction of the routine
body, the decoded step `s → s'` satisfies `Φ(s') = Φ(s)`. Each such equality is a checked
arithmetic identity of one of three shapes:

1. **Widening multiply.** `MULX` replaces the contribution `y·B^k·x_k` by `B^k·lo_k + B^{k+1}·hi_k`,
   which is the DIV/MOD identity `x·y = (x·y MOD B) + B·(x·y DIV B)`, with `μ` carried into
   the weight. Kernel instance: the dividend identity underlying `MONT_FOLD_N`
   (`tools/montredc_check.ml`), with the multiplier forced to `y`.
2. **Carry-propagating add with a flag.** The accumulator `A = C + Zi + D` is rewritten as
   `A = B·C' + znew` and the digit is committed: this is `NESTED_CONSERVATION`
   (`tools/mul_forms_check.ml:761`, T11.30.8), a pure `num` rule for any `B`, `i` and
   decomposition, with the flag's `bitval` as the `+D` term (its range `0 ≤ bitval ≤ 1 < B` is
   the only side condition). The pure-carry steps (`ADCX`/`ADOX` with no addend beyond the
   flag) are the `D = 0` instance `CONSERV_ZERO` (`tools/mul_forms_check.ml:782`).
3. **Load/store of a destination limb.** A committed digit at weight `B^k` replaces the
   unabsorbed destination limb `z_k` at the same weight, by radix-representation uniqueness
   (`znew = A MOD B`, `0 ≤ znew < B`).

Because `Φ` is finite and the body terminates (§4 item 4), the telescope closes:
`Φ(start) = Φ(end)`. This — not a sum of two fold conclusions — is the invariant the engine
must recognise for the ADX path. A two-potential decomposition is the *special case* in which
the two chains happen to be complete folds over disjoint column sets; that case is detectable
from the schedule and is `to-derive-from-object` (§2.4 item 8), never assumed.

**Initial cut.** Nothing is committed and the live set is exactly the two input arrays:

```text
Φ(start) = Σ_{k<N} B^k·z_k  +  y·Σ_{k<N} B^k·x_k  =  Z + X·y  =:  D .
```

**Final cut and terminal weight.** At exit every digit is committed and the only live quantity
is the returned carry word at column `N`, i.e. weight `B^N` (not `B^{N+1}`):

```text
Φ(end) = Σ_{k<N} B^k·z'_k  +  B^N·c .
```

The high (OF) chain's last product half `hi_{N-1}` also belongs to column `N`, so its terminal
weight is `B^N` as well, and there is no carry out of column `N` because `c ≤ y < B` (§1.3).
The closing reconciliation is where both chains' leftovers land in that single column-`N`
quantity: if the schedule leaves two pending words at column `N`, they are **summed first**
into one word (an `adc`/`add` whose own carry is provably zero by the bound) and returned as
`c`. Two separate terminal carries `B^N·c^{lo}` and `B^N·c^{hi}` are not both available and
must not be asserted; this is the correction to the draft's §1.5.

**Conclusion.** `Φ(start) = Φ(end)` gives `Z' + B^N·c = Z + X·y`; with `0 ≤ z'_k < B` and
`0 ≤ c ≤ y < B`, radix representation uniqueness yields the div/mod form of §1.1. The
generic path is the one-chain special case, where `L(s)` keeps only the unconsumed `x_k`,
the unabsorbed `z_k`, the single accumulator at column `i`, and the one flag — and the
per-transition identities collapse to the `MONT_FOLD_N` induction of §1.4.

### 1.6 The siblings: `addVV`, `mulAddVWW`, `addMulVVWW`

The same fold family, generated by `go generate ./internal/asmgen` across architectures
(geometry per the generated asm interface; exact signatures, argument order and whether the
destination is *read* are **`to-derive`** from the pinned source release, §2.6):

| routine | equation | fold instance |
|---|---|---|
| `addVV` | `Z' = (X + Y) mod B^N`, `c = (X + Y) div B^N` | `MONT_FOLD_N` with `d := 1`, `m k := x k`, `z k := y k`, `cin := 0` |
| `mulAddVWW` | `Z' = (X·y + r) mod B^N`, `c = (X·y + r) div B^N` | `MONT_FOLD_N` with `d := y`, `m k := x k`, `z k := 0`, `cin := r` |
| `addMulVVWW` | `Z' = (X + m·Y + a) mod B^N`, `c = (X + m·Y + a) div B^N` | `MONT_FOLD_N` with `d := m`, `m k := y k`, `z k := x k`, `cin := a` |
| `addMulVVW` | `Z' = (Z + X·y) mod B^N`, `c = (Z + X·y) div B^N` | `MONT_FOLD_N`, `z` = destination pre-state, `cin = 0` |

**`addVV` — correction to the draft.** The draft instantiated `MULADD_FOLD_ONE` with
`h_i := x_i + y_i`. That is unsound as written: `MULADD_FOLD_ONE`
(`tools/muladd_check.ml:301`) requires `!k. k < n ==> h k < B`, and `x_i + y_i` reaches
`2B - 2`. The valid instantiation keeps both operand arrays as separate streams:

```text
MONT_FOLD_N  with  d := 1,  m k := x k,  z k := y k,  s k := z'_k,  cin := 0
premises     d = 1 < B,  x_k < B,  y_k < B,  cin = 0 < B     — all discharged
t_i = z_k + d·m_k + c_i = y_i + x_i + c_i                    — exactly the addVV limb step
conclusion   Z' + B^N·c = Y + 1·X = X + Y
```

so `addVV` is a `MONT_FOLD_N` instance with multiplier one, not a one-stream `h_i`-fold. The
symmetric choice `(m, z) := (y, x)` is equally valid. `MULADD_FOLD_ONE` is the right lemma
only when the addend is forced into the *carry stream* as a single word (as in `mulAddVWW` with
`cin = r`); it can never absorb a whole second limb stream, because a base-`B` digit cannot
hold a sum of two digits.

**`addMulVVWW` — correction to the draft.** `addMulVVWW_g` has **two** input arrays `X`, `Y`, a
word multiplier `m`, and an incoming word addend `a`; it is not `x·y + r` with a single input
array. The specified equation and recurrence are

```text
Z' = (X + m·Y + a) mod B^N ,        c = (X + m·Y + a) div B^N          (AWW)

c_0 = a
t_i      = x_i + m·y_i + c_i
s_i      = t_i mod B                       (written back to z_i)
c_{i+1}  = t_i div B
```

and the fold instance is `MONT_FOLD_N` with the fold's scalar `d := m` (the word multiplier —
distinct from the fold's limb-stream binder also spelled `m`, which is bound to the `Y`
limbs), `m k := y k`, `z k := x k`, `s k := z'_k`, `cin := a`. All premises hold:
`m < B`, `y_k < B`, `x_k < B`, `a < B`. The conclusion is `Z' + B^N·c = X + m·Y + a`.

Ranges: `t_i ≤ (B-1) + (B-1)² + (B-1) = B² - 1`, so every carried state is a digit.

**Final-carry bound (corrected, XCII.360 / T11.57.4.1).** Let `R = B^N`. Each of `X`, `Y` lies
in `[0, R)` and `m`, `a` are single radix digits, so `m ≤ B-1` and `a ≤ B-1`. For a fixed `m`,

```text
S = X + m·Y + a
  ≤ (R - 1) + m·(R - 1) + (B - 1)
  = (m + 1)(R - 1) + (B - 1)
  = R(m + 1) - (m + 1) + (B - 1)
  = R(m + 1) + (B - 2 - m)                                            (AWW-bound)
```

The residual is `B - 2 - m`, **not** `B - 1 - m`: expanding `(m+1)(R-1)` subtracts `m+1`,
not `m`, so the leftover is `(B-1) - (m+1) = B - 2 - m`. This one-off error was the XCII.357
defect. Two consequences follow.

* For `m ≤ B-2` the residual satisfies `0 ≤ B - 2 - m < B ≤ R` (since `R = B^N ≥ B` for
  `N ≥ 1`), so `floor((B-2-m)/R) = 0` and

```text
  c = S div R ≤ m + 1                 (m ≤ B - 2) .
```

* For `m = B-1` the residual is `-1`, i.e. `S ≤ R·B - 1 < R·B = R(m+1)`, hence
  `c ≤ m = B - 1`.

Independently, the per-limb recurrence of §1.2 keeps each carried state below the radix, so
`c` is always a genuine digit: `c ≤ B - 1`. Combining the two caps,

```text
0 <= c <= min(m + 1, B - 1) .                                                  (C_AWW)
```

**Attainment.** `c = m + 1` is attained exactly when `m ≤ B - 2`: take `X = Y = R - 1`,
`a = B - 1`, giving `S = R(m+1) + (B-2-m) ≥ R(m+1)`, so `c = m + 1`. At `m = B - 1` the value
`m + 1 = B` is not a radix digit and cannot occur; the cap is `B - 1 = m` (again `X = Y = R-1`,
`a = B-1` gives `S = R·B - 1`, `c = B - 1`).

The `+1` over `addMulVVW` is real: `X + a` alone can reach `B^N` (take `X = B^N - 1`,
`a = B - 1`, `m = 0`, giving `c = 1 > m`). This is *not* the `addMulVVW` bound `c <= y`; the
second array input changes it. The oracle asserts the corrected cap `c ≤ min(m+1, B-1)` on
every vector, exhaustive small-radix sweep, and carry-boundary corpus (§3.2).

Whether the destination array in `addMulVVWW` is written from scratch (as (AWW) states) or
read as an additional accumulator, and the argument order, are **`to-derive`** from the
pinned pure-Go fallback (§2.6). If the supplied source turns out to read the destination, the
equation acquires a `Z` term and the fold becomes the `addMulVVW` instance with `cin = a`
shifted accordingly; that amendment is made *before* the freeze, never after a run.

---

## 2. ABI and object binding

Nothing in this section may be asserted for a concrete object until it has been read from that
object. The layout below is the *expected* layout for Go's stack-based (ABI0) assembly
convention; every literal is tagged as a hypothesis to check.

### 2.1 Go's calling convention for these routines

Go assembly functions use the **stack-based ABI0 convention** by default: arguments and named
results are stored in the caller's frame at fixed offsets from the frame pointer `FP`, written
in source as `name+off(FP)`. For the signature `func addMulVVW(z, x *uint, y uint) (c uint)`
the *expected* ABI0 frame is

```text
z  +0(FP)      pointer to the N-limb destination  (8 bytes)
x  +8(FP)      pointer to the N-limb multiplicand (8 bytes)
y  +16(FP)     the scalar multiplier              (8 bytes)
c  +24(FP)     the returned carry                 (8 bytes)
```

with total argument-frame size `32` (the `$0-32` in a `TEXT` directive). **These four offsets
and the frame size are `to-derive-from-object`** — Go may pad or reorder, and a compiler-
generated ABIInternal variant uses registers instead (see below). There is **no callee-saved
register assumption**: Go's integer registers are caller-saved from the callee's point of view;
a leaf assembly routine is expected to clobber what it declares and preserve nothing implicitly.
The spec must not assume any register survives the call except as the object's own metadata
states.

Two possible calling conventions can appear in a supplied object:

- **ABI0 (stack-based)** — the layout above. This is what a `TEXT ·addMulVVW(SB),NOSPLIT,$0-32`
  assembly routine uses.
- **ABIInternal (register-based)** — compiler-emitted code, or assembly declared for the
  register ABI, passes integer arguments in registers (amd64: `RAX, RBX, RCX, RDI, RSI, R8, R9,
  R10, R11`; results in the first result registers; arm64: `R0, R1, ...`). Presence of an
  `.abi0` wrapper symbol, or of a `go:registerparams` / register-ABI declaration, is the
  discriminator. **Which convention this object uses is `to-derive-from-object`.**

### 2.2 Symbols and the limb count `N`

Go symbols are package-qualified, e.g.

```text
crypto/internal/fips140/bigmod.addMulVVW1024
crypto/internal/fips140/bigmod.addMulVVW1536
crypto/internal/fips140/bigmod.addMulVVW2048
```

(source spelling uses the middle dot `·addMulVVW1024`; the exact mangled ELF names, any `.abi0`
suffixes, and the package path are **`to-derive-from-object`**). The numeric suffix gives the
bit width and hence `N = 1024/64, 1536/64, 2048/64 = 16, 24, 32`. For an unrolled path this is
the only source of `N`; for a looped path `N` must be confirmed against the loop bound immediate
(**`to-derive-from-object`**, §2.4 item 6).

### 2.3 The three code paths

| path | ISA predicates | per-limb arithmetic |
|---|---|---|
| amd64 generic | `MULQ y`; `ADDQ off(z), lo`; `ADCQ $0, hi`; `ADDQ carry, lo`; `ADCQ $0, hi` | one widening multiply + two carry-propagating adds; single CF carry stream |
| amd64 fast | `MULX` (BMI2); `ADCX` (CF chain); `ADOX` (OF chain); heavily unrolled | two independent carry chains, two weighted potentials (§1.5) |
| arm64 | `MUL` / `UMULH` (widening); `ADDS` / `ADCS` (CF carry chain); four words per iteration | one widening multiply pair + carry-propagating adds, 4× unrolled |

The amd64 fast path is selected at runtime when the ADX feature is available; an object may
contain both paths and a feature-test branch. **Whether the supplied object contains the
generic path, the ADX path, or both (and the predicate of the branch) is `to-derive-from-object`.**

### 2.4 `to-derive-from-object` fields (exhaustive binding set)

The spec is bound to a concrete routine only when all of the following are read from the
supplied compiled object (and, for source-level facts the object strips, from the matching
supplied source):

1. **Symbol identities.** Exact mangled ELF names of `addMulVVW1024/1536/2048` (and any
   `.abi0`/wrapper symbols), their `st_value` (entry PC) and `st_size`. `to-derive-from-object`.
2. **Calling convention.** ABI0 vs ABIInternal, from symbol ABI metadata / wrapper presence.
   `to-derive-from-object`.
3. **ABI0 argument offsets.** The exact `FP` offsets of `z`, `x`, `y`, and the result `c`, and
   the declared frame size. `to-derive-from-object`.
4. **ABIInternal argument/result registers.** If register-ABI: the exact GPRs holding `z`, `x`,
   `y` and the result `c`. `to-derive-from-object`.
5. **Entry / return PCs.** The first and last instructions of the arithmetic region (prologue and
   epilogue excluded), so the simulation span is the routine body only. `to-derive-from-object`.
6. **Limb count `N`.** From the symbol suffix and, for a loop, the loop-bound immediate; for an
   unrolled path, the count of store/`MUL`/`MULX` sites. `to-derive-from-object`.
7. **Path identity.** Generic (`MULQ/ADDQ/ADCQ`), ADX (`MULX/ADCX/ADOX`), or arm64
   (`MUL/UMULH/ADDS/ADCS`); if both amd64 paths, the ADX feature-test predicate and branch.
   `to-derive-from-object`.
8. **ADX chain and column assignment.** For each accumulator word and each of the two flag
   chains: the column `κ(v)` at each live point, which chain (CF or OF) receives each product
   half, the unroll order, and the closing reconciliation sequence that produces `c`. The
   *columns*, not a chain-to-half slogan, are what §1.5 consumes; if the schedule admits a
two-fold decomposition (disjoint column sets), that must be established from the object, not
   assumed. `to-derive-from-object`.
9. **Store addressing.** Fixed displacements vs indexed (pointer induction); store width
   (expected 64-bit). `to-derive-from-object`.
10. **Memory regions.** Base of `z`, base of `x`, and evidence that no access leaves
    `[0, 8N)` words on either pointer. `to-derive-from-object`.
11. **Aliasing permissibility.** Whether the routine is ever called with `z == x` (in-place) and
    whether the disassembly's read-before-write order at each index supports it. `to-derive-from-object`.
12. **Termination evidence.** For a loop, the counter initial value and decrement; for an
    unrolled path, the fixed trip count. `to-derive-from-object`.

### 2.5 Disassembly predicates (what must be observed, not guessed)

- **Generic amd64** (one iteration): an unsigned widening `MULQ y` producing `RDX:RAX`; an
  `ADDQ off(z), %rax` adding the destination limb to the low half; `ADCQ $0, %rdx` adding the
  carry into the high half; `ADDQ carry, %rax` adding the incoming carry; `ADCQ $0, %rdx`. The
  presence of this exact five-instruction shape (modulo register choice) is the generic-path
  predicate.
- **ADX amd64:** at least one `MULX` whose two destinations are distinct 64-bit GPRs and whose
  source is the scalar `y`; at least one `ADCX` and one `ADOX`; both halves of every `MULX`
  consumed before the register is redefined; a final reconciliation that folds both chain
  carry flags. (This mirrors the existing `classify_mulx_dual_carry` predicate in
  `src/tools/shape.rs`, XCII.15, adapted to a *single scalar multiplicand* `y` rather than a
  limb-stream multiplicand.)
- **arm64:** `MUL`/`UMULH` pairs and `ADDS`/`ADCS` in a four-word unrolled body.

The predicates must be evaluated on the *supplied* object and their offsets are
`to-derive-from-object`; the list names the observations, it does not supply their values.

**ISA-model coverage, verified against the local clone.** The upstream s2n-bignum x86 model
covers `ADOX`; this was read from the local pinned checkout
`.bench/s2n-bignum` at `5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240` (the revision measured in
`research/receipts/v3-recount-5e0fc782.md`):

```text
x86/proofs/decode.ml:396   | (F, RepZ, SG0) -> SOME (ADOX reg rm,l)
                           (one line above, :395, decodes ADCX)
x86/proofs/x86.ml:839-843  let x86_ADOX = new_definition
                             `x86_ADOX dest src s =
                                let x = read dest s and y = read src s and c = bitval(read OF s) in
                                let z = word_add (word_add x y) (word c) in
                                (dest := (z:N word) ,,
                                 OF := ~(val x + val y + c = val z)) s`
x86/proofs/x86.ml:2841-2846  | ADOX dest src -> ... x86_ADOX (OPERAND64 dest s) ...   (execution)
x86/proofs/x86.ml:4741       ADOX in X86_OPERATION_CLAUSES (the clause enumeration)
x86/proofs/x86.ml:4771       INST_TYPE[`:32`,`:N`] x86_ADOX (32-bit backup)
```

Consequence for this target: **if Tekmerion refuses an ADX construct, the gap is in
Tekmerion's own decoder/semantics table, not in the HOL x86 model.** A refusal is therefore
never evidence about the upstream model; it is a defect in the local tool and must be
recorded as such (§7 item 4). The same reading gives `MULX` a definition (`x86_MULX4`,
`x86/proofs/x86.ml:1225`, execution at `:3127`, clause entry at `:4749`) and `ADCX` a
definition and clause entry (`x86_ADCX_ALT` in the same list at `:4741`).

### 2.6 Provenance: every field must be pinned to a supplied object or upstream revision

No field in this specification may rest on remembered fallback semantics. The XCII.353 draft
derived §1.2 from "the known generic fallback semantics"; at XCII.357 that is downgraded to a
*hypothesis* held pending the pinned source. The following table is the complete provenance
obligation. Every entry is **`to-derive`**: none is available in this repository, which
contains no Go toolchain, no Go source, no Go object and no network.

| # | field | status | must be pinned from |
|---|---|---|---|
| P1 | Go release / tag / commit SHA | `to-derive` | the released source tarball at a named tag, SHA-256 recorded |
| P2 | Compiled object (`.o`/`.a`/binary) and its SHA-256 | `to-derive` | the object produced from P1 by a recorded command |
| P3 | Build command and flags (go version, `GOARCH`/`GOAMD64`, `-trimpath`, `-buildmode`, ldflags) | `to-derive` | the build log that produced P2 |
| P4 | Pure-Go fallback source (`addMulVVW_g`, `addMulVVWW_g`, `addVV_g`, `mulAddVWW_g`) at SHA of P1 | `to-derive` | file paths + SHA-256 of each file at P1 |
| P5 | The generic recurrence and its argument order (R), including whether the destination is read | `to-derive-from-source` | P4 files; must be *read*, not recalled |
| P6 | Symbol names, ABI convention, offsets/registers, entry/return PCs, `N`, path selection | `to-derive-from-object` | P2 (§2.4 items 1–7, 9–12) |
| P7 | ADX live-set columns and reconciliation | `to-derive-from-object` | P2 (§2.4 item 8) |
| P8 | Spec document and oracle hashes at freeze time | `to-derive` | `sha256sum` of this file and `go_addmulvvw_oracle.py` in the freeze receipt |

Only after P1–P8 are recorded is the specification *bound*. Until then this document specifies
a *family*, not a routine, and no run may be admitted against it. The differential harness of
`research/specs/go_addmulvvw_difftest.md` is the mechanism that turns P4/P5 into a checked
agreement; it is `pending-toolchain` and has **not** been run.

---

## 3. Mechanical derivation procedure

The specification is *derived*, not hand-written, in the following fixed order. Steps 1–3 need
no object; steps 4–6 need the supplied object; step 7 is the cross-check.

1. **Fix the constants.** `B = 2^64`; `N` from the symbol suffix (`16/24/32`); `c_0 = 0`.
2. **Write the generic semantics.** The per-limb recurrence (R) with `c_0 = 0` is the
   *hypothesised* Go generic fallback: `z[i] += x[i]*y + carry; carry = ...` — read before
   write at each index, forward only. It is a hypothesis until read from the pinned pure-Go
   fallback (§2.6 P4/P5); it is **not** inferred from the object, and it must not be recalled
   from memory. If P5 disagrees, the specification is amended before the freeze.
3. **Instantiate the fold.** Substitute into the kernel-checked `MONT_FOLD_N` per §1.4:
   `d := y`, `m := x`, `z :=` destination-pre, `s :=` destination-post, `cin := 0`. Emit the
   HOL specification as a definition plus the two-part theorem
   `Z' = (Z + X·y) mod B^N  /\  c = (Z + X·y) div B^N`. The div/mod close uses (C) and
   radix-representation uniqueness. For the siblings the substitution is the §1.6 table
   (`addVV`: `d = 1`, both arrays as streams; `addMulVVWW`: `d = m`, `cin = a`).
4. **Read the object's binding.** Fill every `to-derive-from-object` field of §2.4 from the
   supplied object (symbols, convention, offsets/registers, entry/return PCs, `N`, path, chain
   and column data, store addressing, regions, aliasing, termination), and every `to-derive`
   field of §2.6 from the pinned source release.
5. **Select the path and emit its invariant.** Generic → the single `MONT_FOLD_N` instance.
   ADX → the global potential `Φ` of §1.5 over the decoded live set, closed by one
   `NESTED_CONSERVATION`/`CONSERV_ZERO` step per carry-propagating transition, with the two
   product halves carrying their own weights `B^k` and `B^{k+1}` and the terminal quantity at
   column `N`. arm64 → the generic four-word instance, unrolled.
6. **Bind memory to arrays.** Prove, per path, the correspondence
   `x_k = read64(x_ptr + 8k)`, `z_k = read64(z_ptr + 8k)` (pre-write), `s_k = write64(z_ptr + 8k)`
   and `c = return-slot` (or return register). This is the operand-forcing obligation.
7. **Cross-check with the reference model.** Run the native oracle
   `spec_go_addmulvvw_oracle` (`src/tools/go_addmulvvw_oracle.rs`, §3.2; retired prototype `go_addmulvvw_oracle.py` in `research/rust-port-deletions.json`) and compare with the supplied object's source
   semantics through the differential harness of `go_addmulvvw_difftest.md`. The oracle
   validates the *model*, not a Go binary; the harness is `pending-toolchain` until a toolchain
   and object are supplied. Both are checks, not proofs.

### 3.1 Why this is mechanical

Every step's input is either a constant fixed by the symbol (`N`), a sourced semantic (step 2,
from §2.6 P5), a kernel-checked lemma (step 3), or a field read from the object (step 4). No
step requires the author to invent an invariant: the generic invariant is `MONT_FOLD_N`, and
the ADX invariant is the global potential `Φ` of §1.5, whose per-transition steps are
themselves kernel-checked (`NESTED_CONSERVATION`, `CONSERV_ZERO`). The only authored artifact
is the *mapping* from object fields to the potential's columns and the fold's binders, which is
fully enumerated in §2.4 and §2.6.

### 3.2 Committed reference model, seed, and reproduction

The model is now the native `spec_go_addmulvvw_oracle` (`src/tools/go_addmulvvw_oracle.rs`, seeded); the retired Python `research/specs/go_addmulvvw_oracle.py` is recorded in `research/rust-port-deletions.json`. The XCII.353
scratch copy under the git-ignored `.bench/t115561/refmodel.py` is superseded and was never
committed; the native source is the authoritative model and the one whose hash goes into the
freeze receipt (§2.6 P8).

It is the generic recurrences of §1.2 and §1.6 with a parametrised radix, so it can be checked
at small radices (hand-auditable) and at `B = 2^64`, for all four shapes:

| shape | function | identities asserted on every vector |
|---|---|---|
| `addMulVVW` | `addmulvvw` | `Z' = (Z + X·y) mod B^N`, `c = (Z + X·y) div B^N`, (R) per limb, (C) `c <= y` |
| `addVV` | `addvv` | `Z' = (X + Y) mod B^N`, `c = (X + Y) div B^N`, `c <= 1` |
| `mulAddVWW` | `muladdvww` | `Z' = (X·y + r) mod B^N`, `c = (X·y + r) div B^N`, tight `c <= y` |
| `addMulVVWW` | `addmulvvww` | `Z' = (X + m·Y + a) mod B^N`, `c = (X + m·Y + a) div B^N`, (C_AWW) `c <= min(m+1, B-1)` |

Core loops, verbatim from the committed file:

```python
def addmulvvw(radix_bits, n, x_limbs, y, z_limbs):
    B = 1 << radix_bits
    z = list(z_limbs)
    carry = 0
    for i in range(n):
        t = z[i] + x_limbs[i] * y + carry
        assert 0 <= t < B * B, "carried state left [0, B*B)  (bound T)"
        z[i] = t % B              # s_i = t mod B
        carry = t // B            # c_{i+1} = t div B
    return z, carry


def addmulvvww(radix_bits, n, x_limbs, m, y_limbs, a):
    B = 1 << radix_bits
    assert 0 <= a < B
    z = [0] * n
    carry = a
    for i in range(n):
        t = x_limbs[i] + m * y_limbs[i] + carry
        assert 0 <= t < B * B
        z[i] = t % B
        carry = t // B
    return z, carry
```

**Reproduction command** (from the repository root; ≈1 s, a few MB of RSS, no build):

```
target/debug/spec_go_addmulvvw_oracle
```

Default sweep: seed **20261208**, radices `2^8, 2^16, 2^32, 2^64`, widths
`N ∈ {1,2,3,4,5,8,16}`, 2000 random cases per (radix, width) pair per shape. The `addMulVVW`
arm is therefore 4 × 7 × 2000 = **56 000** trials; the other three shapes add 56 000 each, for
**224 000** randomized trials in total, plus four published vectors and five edge vectors. Any
run that changes `--seed` or `--trials` is a different experiment and must say so.

XCII.360 (T11.57.4.3) adds two deterministic corpora that do **not** touch the RNG stream, so
the seeded totals and published vectors above are unchanged: an **exhaustive** enumeration over
`B ∈ {2,4,8,16}` with `N <= 3` (388 948 trials in total), and a **constructed carry-boundary**
corpus of maximal and alternating words at `B = 2^64` (2 736 trials). The random sweep
undersamples maximal-word interactions, which is exactly where the carry bounds bind.

The oracle **validates the model, not a Go binary**. The bounded differential against the
*generic algorithm as written in Go's source at a pinned SHA* is specified and now run in
`research/specs/go_addmulvvw_difftest.md` (XCII.360, `run-bounded`, 14 344 cases, 0 mismatches);
it still does not touch a compiled or assembly routine. The oracle is also not a proof: even the
exhaustive corpus is finite, and a finite case set cannot discharge §4's obligations. What it
does establish is that the corrected equations of §1.5–1.6 are internally consistent and that
the stated bounds hold exactly, including the two the draft got wrong.

### 3.3 Verbatim committed-oracle output (the vectors the HOL spec must match)

Produced by the command above at XCII.357 on `staging`, seed 20261208, exit status 0. The
`addMulVVW` block is byte-identical to the XCII.353 §3.3 output, so the previously-published
vectors stand; the `addVV`/`mulAddVWW`/`addMulVVWW` blocks are new and are the evidence for the
§1.6 corrections. XCII.360 leaves every line above byte-identical — neither new corpus draws
from the RNG — and appends the deterministic-corpus tail shown after the block.

```
random_trials_ok 56000
V_small_B=2^64 N=2
  X = ['0xffffffffffffffff', '0x2']
  y = 0x3
  Z = ['0x1', '0xfffffffffffffffe']
  Z' = ['0xfffffffffffffffe', '0x6']
  c = 0x1
V_1024_structured N=16
  X = ['0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  y = 0xffffffffffffffff
  Z = ['0x123456789abcdef', '0x2468acf13579bde', '0x369d0369d0369cd', '0x48d159e26af37bc', '0x5b05b05b05b05ab', '0x6d3a06d3a06d39a', '0x7f6e5d4c3b2a189', '0x91a2b3c4d5e6f78', '0xa3d70a3d70a3d67', '0xb60b60b60b60b56', '0xc83fb72ea61d945', '0xda740da740da734', '0xeca8641fdb97523', '0xfedcba987654312', '0x1111111111111101', '0x123456789abcdef0']
  Z' = ['0x123456789abcdf0', '0x2468acf13579bdd', '0x369d0369d0369cd', '0x48d159e26af37bc', '0x5b05b05b05b05ab', '0x6d3a06d3a06d39a', '0x7f6e5d4c3b2a189', '0x91a2b3c4d5e6f78', '0xa3d70a3d70a3d67', '0xb60b60b60b60b56', '0xc83fb72ea61d945', '0xda740da740da734', '0xeca8641fdb97523', '0xfedcba987654312', '0x1111111111111101', '0x123456789abcdef0']
  c = 0xffffffffffffffff
  Z+X*y = 0xffffffffffffffff123456789abcdef011111111111111010fedcba9876543120eca8641fdb975230da740da740da7340c83fb72ea61d9450b60b60b60b60b560a3d70a3d70a3d67091a2b3c4d5e6f7807f6e5d4c3b2a18906d3a06d3a06d39a05b05b05b05b05ab048d159e26af37bc0369d0369d0369cd02468acf13579bdd0123456789abcdf0
V_1024_random N=16 seed=20261208
  X = ['0x4f583846fc298b4f', '0x60f5bbdffbecb772', '0xf6b8b3849f6d942b', '0x1950c04d2d7d830d', '0x73843f4583ae642d', '0x8992e5ac58bae9d0', '0xc337e950f29b59dc', '0xad7d883bd36946b9', '0x9682af7a4b62112a', '0xf9f86a3154675223', '0x4546510a02af6340', '0xd5a4af11dc8cd9b5', '0x63b3418b27bdeba3', '0xdc83579319964d41', '0x66e220e0ab74d22e', '0x6e03b9167e28c4d9']
  y = 0xd200867340c45d82
  Z = ['0xff0269b25b4d3a22', '0x6ff9975be8a499bc', '0xd1b931d2778dfe8e', '0x35bd80349ab1b125', '0x722ca4659afe5c12', '0x417c8a8305bc9550', '0xde6f0f89ce5bbe24', '0x64de618ca8381005', '0x8de1ba5ab713873', '0xaa8c89247a769033', '0xa85e2c6bd33d0171', '0xd75d213f26ce6646', '0x27bd3326b986d22', '0xf5d3edddce319e5', '0x7d61cc49c18f2776', '0xce584383fc3c4489']
  Z' = ['0xff392878e87dab40', '0xa0ee08c3e9c99a60', '0x5d72d66170dd7be2', '0x837017756f2156bb', '0x67004a5ac00ced0e', '0x1ac412d53f9d6988', '0x64e3d6ab722142aa', '0xd137590a36a8857a', '0x11cfe73f1ba686de', '0xad049035ff0a655a', '0x3da53db7ed03c7b5', '0x2975f4df74bbf0e9', '0x63b645a7cb06e1db', '0x62a34c93b8b34f8f', '0xd56b46f7601335aa', '0xb4fbedadce0eb5bf']
  c = 0x5a3f479bede0aded
EDGE all_zero c = 0x0 bound c<=y: True
EDGE x_max_y_max_z_max c = 0xffffffffffffffff bound c<=y: True
EDGE x_max_y_max_z_zero c = 0xfffffffffffffffe bound c<=y: True
EDGE y_zero c = 0x0 bound c<=y: True
EDGE y_one_z_max c = 0x1 bound c<=y: True
addVV_random_trials_ok 56000
V_addVV_max N=4
  Z' = ['0xfffffffffffffffe', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  c = 0x1
mulAddVWW_random_trials_ok 56000
V_mulAddVWW_max N=4
  Z' = ['0x0', '0x0', '0x0', '0x0']
  c = 0xffffffffffffffff
addMulVVWW_random_trials_ok 56000
V_addMulVVWW_max N=4
  Z' = ['0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff', '0xffffffffffffffff']
  c = 0xffffffffffffffff
OK
```

XCII.360 append (deterministic corpora; every line above is unchanged):

```
exhaustive_trials_ok addmulvvw 38632
exhaustive_trials_ok addvv 4772
exhaustive_trials_ok muladdvww 9080
exhaustive_trials_ok addmulvvww 336464
exhaustive_trials_ok_total 388948
boundary_trials_ok addmulvvw 576
boundary_trials_ok addvv 144
boundary_trials_ok muladdvww 288
boundary_trials_ok addmulvvww 1728
boundary_trials_ok_total 2736
AWW_bound_witnesses B=2^64 N=4
  m = 0x0 c = 0x1 c_max = min(m+1,B-1) = 0x1 attains m+1: True
  m = 0x1 c = 0x2 c_max = min(m+1,B-1) = 0x2 attains m+1: True
  m = 0xfffffffffffffffe c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: True
  m = 0xffffffffffffffff c = 0xffffffffffffffff c_max = min(m+1,B-1) = 0xffffffffffffffff attains m+1: False
aggregate_trials_ok 615684
OK
```

The small vector is hand-auditable: `X = 3·2^64 − 1`, `y = 3`, `Z = 2^128 − 2^65 + 1`, so
`Z + X·y = 2^128 + 7·2^64 − 2`, giving `Z' = 7·2^64 − 2 = [0xfffffffffffffffe, 0x6]` and
`c = 1`. The structured vector attains the tight bound `c = y = 2^64 − 1` with `X` all-ones,
confirming (C) is tight. The randomized arms cover 56 000 cases per shape — 224 000 in total —
across radices `2^8 … 2^64` and `N ∈ {1,2,3,4,5,8,16}`.

Two consequences of the new blocks, both load-bearing for the corrected specification:

- `V_addVV_max` gives `Z' = 2^256 − 2` with `c = 1` for `x = y = 2^256 − 1`, which is exactly
the case a `MULADD_FOLD_ONE`-with-`h_i = x_i + y_i` model cannot state: the second operand is a
stream, not a digit. The `MONT_FOLD_N(d = 1)` instance of §1.6 reproduces it.
- `V_addMulVVWW_max` gives `c = 2^64 − 1 = m`, the cap `min(m+1, B-1)` at `m = B-1`; the value
`m + 1 = B` is not a digit and is unattainable there. The `+1` over `addMulVVW` is still real for
`m ≤ B-2`: with `m = 0`, `x = B^N − 1`, `y = 0`, `a = B − 1` the routine returns `c = 1 > m`.
The oracle asserts `c ≤ min(m+1, B-1)`; the draft's single-input equation had no such term at
all.

---

## 4. Proof obligations

The HOL specification, once derived, carries these obligations. They are stated so the run can
be judged against them; none is discharged here.

1. **Functional correctness.** From the per-limb recurrence (R), `c_0 = 0`, and the digit
   bounds (T): prove
   `Z' = (Z + X·y) mod B^N  /\  c = (Z + X·y) div B^N`.
   The weighted identity is `MONT_FOLD_N` (§1.4); the div/mod close is radix-representation
   uniqueness plus `c < B`. For the ADX path, prove `Φ(start) = Φ(end)` for the global
   potential of §1.5: one checked conservation step per decoded carry-propagating transition
   (`NESTED_CONSERVATION`, with `CONSERV_ZERO` for the pure-flag steps), the product halves at
   weights `B^k` / `B^{k+1}` and the terminal quantity at column `N`. The obligation is a
   *trace-local* one — every step, at the engine's own decode granularity — not a replay of a
   two-fold decomposition that the schedule may not admit. For the siblings it is the §1.6
   instance, including the `addVV` stream placement and the (AWW) addend.
2. **Memory safety.** For all `0 <= i < N`: the reads `x_i` and `z_i` lie within `[x, x+8N)` and
   `[z, z+8N)`; the write `z'_i` lies within `[z, z+8N)`; the returned carry is written only to
   its result slot. No access is above the array bound, and the routine writes exactly `N`
   limbs.
3. **Non-overlap / aliasing.** The whole-array formula of §1.1 holds when `z` and `x` are
   **disjoint**, and also when `z == x` *provided* each index is read before it is written
   (which the generic loop does: `x[i]` is read, then `z[i]` is written, at the same `i`, and
   later indices are untouched). Arbitrary partial overlap (`z = x + δ`, `0 < |δ| < N`) is
   **excluded** by the specification and must be either ruled out at each call site or handled
   by a separate theorem. Whether the object is ever called in-place is `to-derive-from-object`
   (§2.4 item 11).
4. **Termination.** The generic/arm64 path is a loop over a fixed `N` with a strictly decreasing
   counter; the ADX path is fully unrolled with a fixed trip count. Termination is a bound on a
   `num` counter or a fixed unrolled span — no recursion, no data-dependent exit.
5. **Constant-time is out of scope.** The functional specification says nothing about timing,
   memory-access pattern regularity, or secret-independence. In particular the ADX-vs-generic
   runtime branch is a *functional* selection here, not a security claim. Any constant-time
   property is a separate obligation and is explicitly **not** part of this specification.

---

## 5. Mapping to Tekmerion

- **Applicable constructors.** The generic path's fold is `MONT_FOLD_N` (XCII.345,
  `tools/montredc_check.ml`), which already carries the additive destination term, with
  `(d, m, z) = (y, x, destination-pre)`. `MULADD_FOLD_N` (XCII.317, `tools/muladd_check.ml`)
  is the `z ≡ 0` instance and matches `mulAddVWW` (with `cin = r`) and the
  `d = 1, m := x, z := y` instance matches `addVV`. `MULADD_FOLD_ONE` is **not** an `addVV`
  constructor: its `h_k < B` premise cannot hold for `h_i = x_i + y_i`. No new arithmetic
  lemma is needed for any of the four generic folds; each is a substitution instance.
- **What the ADX case needs.** Not a second fold, and not a dedicated `MULADD_FOLD_N_DUAL`
  carrying `(c_lo, c_hi)` and an offset `δ` — those were §1.5 of the withdrawn draft. It needs
  the **global potential `Φ`** over the decoded live set and one kernel-checked conservation
  step per transition. The arithmetic identities already exist: `NESTED_CONSERVATION`
  (`tools/mul_forms_check.ml:761`, T11.30.8) advances an outer weighted invariant by one stored
  limb with an arbitrary contribution `D`, and `CONSERV_ZERO` (`:782`) is its `D = 0` case;
  `MONT_FOLD_N` supplies the multiply-side DIV/MOD identity. What is new is a *bookkeeping*
  layer: enumerate `L(s)`, assign each live quantity its column and multiplicity (`μ = y` for
  an unconsumed multiplicand limb), and check the three transition shapes. If — and only if —
  the schedule makes the two chains complete folds over disjoint column sets, the same
  obligation reduces to two `MULADD_FOLD_N`-shaped inductions, which is a *derived* fact about
  the object, not a premise.
- **What the specification parser must support.**
  - Two pointer arguments + one scalar operand + one scalar return (carry), with the scalar
    operand forced to a constant stream (`force_y`, §1.4); for `addMulVVWW`, two pointer
    arguments, two word operands (`m`, `a`), one scalar return.
  - A fixed limb count `N` from the symbol, not a loop-derived bound (the ADX path is unrolled).
  - Forward-only, read-before-write per-index memory effects on the destination, and a
    read-only source array.
  - **Two** named carry flags (CF via `adcx`, OF via `adox`) as one-bit live quantities with
    their own columns, and a final cut that reconciles both into the single column-`N` word
    `c`. The parser must not require the two flags to form separate complete chains.
  - The `a ≤ B` / `y < B` typing of the forced scalar (so `MONT_FOLD_N`'s `d < B` premise is
    discharged), and `a < B` for the (AWW) addend.
- **Expected first residual.** The **operand-forcing / memory-correspondence** obligation
  (§3 step 6): `x_k = read64(x_ptr + 8k)`, `z_k = read64(z_ptr + 8k)` pre-write,
  `s_k = write64(z_ptr + 8k)`, and `c =` the return slot/register. On the generic path this is
  the first residual because the arithmetic close is already a lemma application. On the ADX
  path the first residual is expected to be the **live-set and column assignment** — which
  quantity is live at which program point, at which column, and where the final cut puts the
  column-`N` word — because that is the step the current constructors do not enumerate; the
  reconciliation itself is then a `NESTED_CONSERVATION`/`CONSERV_ZERO` instance.

### 5.1 The nine-case matrix and its metrics

The run is a 3 × 3 matrix: three widths × three paths. Every cell is **pending**; no cell has
been run, and no number may be filled in except from a run receipt. The engine is **unchanged
throughout**: one frozen engine commit and frozen-engine digest for all nine cells, no engine
edit between cells, and the digest recorded in each cell's receipt.

| # | width `N` | path | closure | mask | peak memory | construction time | primitive inferences | manual interventions | reused certificates |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 1024 (16) | generic | pending | pending | pending | pending | pending | pending | pending |
| 2 | 1024 (16) | ADX | pending | pending | pending | pending | pending | pending | pending |
| 3 | 1024 (16) | arm64 | pending | pending | pending | pending | pending | pending | pending |
| 4 | 1536 (24) | generic | pending | pending | pending | pending | pending | pending | pending |
| 5 | 1536 (24) | ADX | pending | pending | pending | pending | pending | pending | pending |
| 6 | 1536 (24) | arm64 | pending | pending | pending | pending | pending | pending | pending |
| 7 | 2048 (32) | generic | pending | pending | pending | pending | pending | pending | pending |
| 8 | 2048 (32) | ADX | pending | pending | pending | pending | pending | pending | pending |
| 9 | 2048 (32) | arm64 | pending | pending | pending | pending | pending | pending | pending |

Definitions, fixed now so the cells cannot be reinterpreted later:

- **closure** — whether the emitted proof closes with no hypotheses left (the §4 obligations
  all discharged), recorded as `closed` / `open:<residual>` / `capped` / `blocked:<reason>`.
- **mask** — whether the standard theorem mask holds with zero hypotheses (the same mask the
  fold assets report; `tools/montredc_check.ml` and `tools/muladd_check.ml` both end with it).
- **peak memory** — the `sampled_group_peak_rss_kb` and `max_process_vmhwm_kb` fields of the
  `tools/cap.sh` stderr line, quoted verbatim, with the cap used. A capped cell is recorded as
  `capped` and is not re-run uncapped.
- **construction time** — wall-clock for the cell's construction-plus-check, from the receipt,
  not estimated.
- **primitive inferences** — the inference count the engine reports for the cell.
- **manual interventions** — every human edit, hint file, tactic override or prompt restart
  needed; zero is a result, and each one is described.
- **reused certificates** — the trusted-base lemmas used unchanged, by name (`MONT_FOLD_N`,
  `MULADD_FOLD_N`, `NESTED_CONSERVATION`, `CONSERV_ZERO`, …). Growth of the trusted base is a
  decision record, never a side effect.

Because the matrix is 3 widths × 3 paths, the generic and ADX columns of one width share the
same arithmetic (only the invariant differs), which is what makes the table diagnostic: a
pattern in the `ADX` column that is absent from `generic` isolates the discovery step.

---

## 6. What the experiment is: external implementation transfer of familiar mathematics

This section replaces the XCII.353 "blind at L1/L2" framing. The experiment is **external
implementation transfer of familiar mathematics**, not blind synthesis, and the earlier
terminology invited a claim the design cannot support either way.

**What is familiar.** The mathematics is a per-limb carry fold over radix `B`: weighted digit
sums, DIV/MOD carry splits, a telescoping identity. This repository already has it
kernel-checked (`MONT_FOLD_N`, `MULADD_FOLD_N`, `NESTED_CONSERVATION`, `CONSERV_ZERO`) and has
used it on s2n-bignum targets. The engine is not being asked to invent arithmetic; it is being
asked to recognise the same arithmetic inside an implementation it has never seen — Go's
assembly and its runtime code-path selection.

**What is external.** The implementation is external: a different language, assembler, calling
convention, symbol mangling, build system and code-path selection. Nothing in the trusted base
was derived from a Go routine.

**Why "absence of a public proof" is neither necessary nor sufficient.** The property that
matters is **exposure**, not publication:

- A public formal proof of Go's assembly that the engine never saw does not reduce the engine's
  independence — the engine cannot copy what is not in its inputs.
- Conversely, a template, hint file, cache entry or corpus item shaped by a Go proof would
  compromise the experiment whether or not any public proof exists.
- Therefore "no public verification exists" is neither a requirement for admission nor
  evidence of independence, and it is no longer a load-bearing claim (§7 item 5).

What is recorded instead, at freeze time, is an **exposure statement**: a content search over
the engine's inputs (corpus, templates, hint files, caches, `research/`, `tools/`, `src/`) for
Go `addMulVVW`/`math/big`/`bigmod` material, its result, and a statement of what was supplied
by the operator. A content search over `research/`, `tools/`, `src/` at XCII.357 returns no Go
routine, no Go object and no Go proof: outside this specification set, the only matches are
commit-message references in receipt headers. That is the *exposure* record, and it is
checkable offline (the exact command and output are in the receipt, §4).

**How the two paths are reported.**

- The **generic path** is reported as **blind generalisation with certified-template
  construction**. The invariant is `MONT_FOLD_N`; the engine must generalise the template to a
  new operand shape (a word forced to a constant stream, a read-write array destination, a
  scalar-return carry). A success here is evidence of transfer and of template generalisation —
  it is *not* evidence of discovery, because the invariant was handed to it.
- The **ADX path** is the **discovery test**. No template in the trusted base names a live-set
  potential, a column assignment over two flag chains, or a column-`N` reconciliation; the
  engine must discover them from the disassembly (§1.5). This is the arm that measures
  something the repository did not already contain.

The trust question moves to the **specification**, which is why it must be published (this
file) and **frozen/timestamped before the run**: pin the engine commit and the frozen-engine
digest, pin this document's and the oracle's hashes (§2.6 P8), and register the run so that the
spec and engine cannot be adjusted after seeing the first residual (T11.55.6.2,
`tools/sealed_readbarrier.sh` for the physical barrier, T11.55.6.3).

**Residual trust.** Even with a published spec, the result rests on:

1. **The Go ABI and source binding.** That the supplied object at the bound symbols really
   implements the documented semantics, with the argument layout and the recurrence read from
   the pinned source (§2.4, §2.6 P1–P7). A wrong offset, a wrong `N`, or a remembered fallback
   binds the spec to the wrong routine.
2. **The ISA model.** That the HOL x86/arm64 semantics are faithful for `MULQ`/`MULX`/`ADCX`/
   `ADOX`/`ADDS`/`ADCS`/`MUL`/`UMULH`. The repository records that `adox` once lacked a
   semantics (XCII.2); coverage exists now (`x86/proofs/x86.ml:839`, §2.5) and must be confirmed
   on the *frozen* engine.
3. **The exposure statement.** That the recorded search covers the engine's real inputs, and
   that nothing Go-shaped was supplied out of band. This is an operator attestation plus a
   searchable artefact, not something a proof can establish.

The Python oracle of §3.2 is a *checking oracle for the specification only*; it is not trusted
as a proof and confers no soundness on the HOL result.

---

## 7. Risks

1. **Go's ABI.** ABI0 (stack) vs ABIInternal (register) changes every argument binding; a wrong
   choice silently binds to the wrong operand. Mitigation: read the convention from the object
   (§2.4 items 2–4); do not assume the `z+0(FP), x+8(FP), y+16(FP), c+24(FP)` layout.
2. **The ADX interleaving.** The potential of §1.5 is correct at the mathematics level, but the
   *live set*, the column of each quantity, which chain receives each product half, the unroll
   order and the closing reconciliation all vary with compiler version and are
   `to-derive-from-object`. A wrong column breaks the potential. Mitigation: derive the columns
   from the decoded schedule; do not assume a one-limb offset or a two-fold split.
3. **Unrolled loops.** The ADX path has no loop counter; `N` and the trip count come from the
   symbol suffix and the count of `MULX`/store sites. A miscount binds to a truncated routine.
   Mitigation: cross-check the suffix against the site count.
4. **Semantic coverage in *this* stack.** `ADOX` is covered by the upstream HOL x86 model
   (verified in the local clone at `5e0fc782`: `x86/proofs/decode.ml:396`,
   `x86/proofs/x86.ml:839-843`, execution at `:2841-2846`, clause entry at `:4741`; §2.5). If
   Tekmerion refuses an ADX construct, the gap is therefore in **Tekmerion's own decoder or
   semantics table**, not in the HOL model. Mitigation: confirm coverage on the frozen engine
   before the run, and record a refusal as a *blocker attributed to the local tool*, with the
   failing construct named. A refusal is not a residual and must not be reported as one.
5. **The exposure claim may be mis-stated.** The experiment does not require that no public
   proof exists; it requires that the engine's inputs contain no Go-shaped proof, template,
   hint or cache entry. If that exposure search is incomplete or something was supplied out of
   band, the result must be reported as *transfer with exposure*, not as independent. Mitigation:
   record the search scope and result in the freeze receipt (§6), and state what the operator
   supplied. "No public proof exists" is neither claimed nor needed.
6. **Aliasing.** If any call site passes partially overlapping `z` and `x`, the whole-array
   formula does not hold and the spec's non-overlap premise is violated. Mitigation: enumerate
   call sites or restrict the theorem to disjoint-or-identical arguments (§4 item 3).

---

## 8. What this document does not do / does not claim

- It does **not** prove, simulate, or adjudicate any Go object; no object exists in the tree and
  none was fetched.
- It does **not** run `cargo`, HOL Light, or any capture (memory gate, §0).
- It does **not** discharge a differential result for a *compiled* Go binary or an assembly
  routine. XCII.360 (`go_addmulvvw_difftest.md`, receipt
  `xcii360-go-spec-corrections.md`) ran a bounded differential against the **generic algorithm as
  written in Go's source at the pinned SHA**, text-copied into a scratch harness. That is not a
  compiled assembly routine, not an imported internal package, and not a proof.
- The committed oracle (§3.2) validates the *model*, not a Go binary, and is not a proof.
- It does **not** fix any ABI offset, register, symbol name, `N`-confirmation, live-set column,
  Go release, object hash or fallback commit for a concrete object; every such value is
  `to-derive` (§2.4, §2.6).
- It does **not** claim that no public verification of Go's routines exists, and does not need
  to; the experiment is an exposure-bounded transfer test (§6).
- It does **not** claim constant-time security; that is out of scope (§4 item 5).
- It does **not** modify `src/`, `tools/bridge.ml`, `BIGNUM_OPS`, any ledger, or any sealed
  artifact.

---

## 9. Revision record (XCII.357 / T11.56.6.1)

The XCII.353 review found eight defects. Each is listed with the correction and where it landed.
The receipt with the commands and verbatim output is
`research/receipts/xcii357-go-spec-corrections.md`.

| # | defect in XCII.353 | correction | where |
|---|---|---|---|
| 1 | `addVV` used `MULADD_FOLD_ONE` with `h_i := x_i + y_i`, violating `h_i < B` | `addVV` is `MONT_FOLD_N` with `d := 1`, `m := x`, `z := y`, `cin := 0`; the second array stays a stream | §1.6, §5; oracle `addVV` arm |
| 2 | `addMulVVWW` was specified as `z = x·y + r` with one input stream | corrected to `Z' = (X + m·Y + a) mod B^N` with the matching recurrence, `c_0 = a`, and `c ≤ m + 1` | §1.6 (AWW), (C_AWW); oracle `addMulVVWW` arm |
| 3 | the ADX case was "two independently complete folds whose potentials are added" | replaced by the global potential `Φ(s) = Σ_{v∈L(s)} w_v·val_s(v)` over live quantities with per-transition checked conservation; the two-fold split is a derived special case, not a premise; halves carry weights `B^k` / `B^{k+1}` | §1.5, §4 item 1, §5 |
| 4 | the high potential's terminal weight was inconsistent with the reconciliation (`B^{i+1}·c^{hi}`) | terminal quantity is at column `N`, weight `B^N`; both chains' leftovers are summed into the single column-`N` word `c` | §1.5 (final cut), §4 item 1 |
| 5 | provenance leaned on remembered fallback semantics | §2.6 provenance table P1–P8: Go release, object hash, build command, pure-Go fallback commit, ABI fields, live-set columns, spec/oracle hashes — all `to-derive` | §2.6, §3 step 2 |
| 6 | the experiment was called "blind" | restated as **external implementation transfer of familiar mathematics**; generic path = blind generalisation with certified-template construction, ADX = the discovery test; exposure, not the existence of a public proof, is the criterion | §6, §7 item 5 |
| 7 | no run matrix | nine-case matrix (3 widths × generic/ADX/arm64) with closure, mask, peak memory, construction time, primitive inferences, manual interventions, reused certificates; engine unchanged throughout | §5.1 |
| 8 | ISA coverage asserted from memory | `ADOX` verified in the local s2n-bignum clone at `5e0fc782` (`decode.ml:396`, `x86.ml:839-843`, `:2841-2846`, `:4741`) — a refusal is a local decoder gap, not an upstream model gap | §2.5, §7 item 4 |

Two further corrections were forced by the oracle while checking the above (they are small but
load-bearing for the bounds):

| # | item | correction |
|---|---|---|
| 9 | §1.3 said the incoming-carry reuse relaxes the final bound to `c_N ≤ y + 1` | the tight bound is still `c_N ≤ y` (`X·y + cin ≤ (B^N−1)y + B−1 < B^N(y+1)`); `y + 1` was loose, not wrong |
| 10 | — | the (AWW) bound needs `+1`: `c ≤ m + 1`, with witness `m = 0, X = B^N − 1, Y = 0, a = B − 1 ⇒ c = 1` |

**Not corrected, by design.** §2's ABI layout (`z+0(FP), x+8(FP), y+16(FP), c+24(FP)`, `$0-32`)
remains a hypothesis, correctly tagged; §3.2's earlier scratch model is superseded by the
committed oracle but its published `addMulVVW` vectors reproduce byte-identically (§3.3).
Nothing in `src/`, `tools/bridge.ml`, `BIGNUM_OPS` or any ledger was touched.

---

## 9a. Revision record (XCII.360 / T11.57.4.*)

The XCII.357 review (T11.57.4.1–.4.4) found four further defects. Receipt:
`research/receipts/xcii360-go-spec-corrections.md`.

| task | defect | correction | where |
|---|---|---|---|
| T11.57.4.1 | the (AWW) residual was written `B - 1 - m`, overstating the slack by one | corrected residual `B - 2 - m` with derivation; cap `c ≤ min(m+1, B-1)`; `c = m+1` attained iff `m ≤ B-2`, unattainable at `m = B-1` | §1.6 (AWW-bound), (C_AWW); oracle `addmulvvww` |
| T11.57.4.2 | the draft harness decoded `[]any` and passed it to `limbs([]string)` (no implicit conversion in Go) and stopped at width 16 | typed `json.RawMessage` case records; widths `{4,12,16,24,32}` | `go_addmulvvw_difftest.md` §3–§6; `research/specs/godiff/` |
| T11.57.4.3 | the oracle tested only uniform random vectors | added an exhaustive small-radix sweep and a constructed carry-boundary corpus; random sweep unchanged | oracle §9–§10 |
| T11.57.4.4 | no toolchain was pinned and no differential was run | pinned Go toolchain + `nat.go` SHA-256; ran bounded differential against the generic algorithm text-copied from `nat.go` | `go_addmulvvw_difftest.md`; receipt |

Still not claimed: no compiled Go binary, no assembly routine, no HOL theorem. `c ≤ m+1` from
the XCII.357 row remains a true (non-tight) corollary of the corrected cap.

---

## 9b. Status after XCII.364: compiled-object binding and execution differential

**Scope.** XCII.364 binds *one compiled object* and runs a deterministic execution
differential against the §1.2 recurrence. It adds no HOL theorem, changes no trusted
base and is not a sealed result. The pre-run freeze is
`research/specs/go-addmulvvw-freeze.json` (written before the differential); commands and
verbatim output are in `research/receipts/xcii364-go-assembly.md`. The object is built in
git-ignored scratch (`.bench/goasm/`) from a **verbatim** copy of the pinned
`nat_amd64.s` (copy SHA-256 equal to the GOROOT file), with minimal bodyless declarations
and the `supportADX` variable the assembly reads.

The statement in §8 that XCII.360 had "no compiled assembly routine" describes that task
and is superseded, for the limited claims below, by this section.

| §2.4 field | status now | evidence |
|---|---|---|
| 1. Symbol identities | **derived from the object** for the scratch module: body `goasmtest.addMulVVW1024` (`nat_amd64.o`, `st_value 0x1530`, `st_size 902`) and linked `goasmtest.addMulVVW1024.abi0` (`0x546100`, 902) | `go tool nm -size`, `readelf -sW` |
| 2. Calling convention | **derived**: ABI0 arithmetic body (`$0-32`) plus an autogenerated ABIInternal wrapper (51 bytes) in `_go_.o` | disassembly of both members |
| 3. ABI0 offsets / frame | **derived**: loads at `0x8(SP)`, `0x10(SP)`, `0x18(SP)` and store to `0x20(SP)` under `$0-32`; i.e. `z+0`, `x+8`, `y+16`, `c+24(FP)` | objdump |
| 4. ABIInternal registers | **derived** for this compiler: wrapper moves `AX,BX,CX` to the ABI0 frame and returns the result in `AX` | wrapper disassembly |
| 5. Entry / return PCs | **derived**: entry `0x546100`; generic RET at `0x5462f1`; ADX entry `0x5462f2`; ADX RET at `0x546485`; exclusive end `0x546486` | objdump |
| 6. Limb count `N` | **derived**: 16, from the symbol suffix and exactly 16 multiply sites per path (no loop counter) | objdump counts |
| 7. Path identity | **derived**: both paths present. `CMPB ·supportADX+0(SB), $0x01; JEQ adx`; generic `MULQ/ADDQ/ADCQ` and ADX `MULX/ADCX/ADOX` | objdump + symbol table |
| 8. ADX chain and columns | **partially derived**: the instruction order is observed (16× `MULX`→`ADCX` hi chain→`ADOX` z chain→store, then `ADCXQ SI,BX; ADOXQ SI,BX`); the formal κ-column assignment consumed by §1.5 is **still `to-derive-from-object`** | objdump excerpts |
| 9. Store addressing | **derived**: fixed displacements `0x0…0x78`, 64-bit stores | objdump |
| 10. Memory regions | **derived for the body**: every access is within `[0,0x78]` on both pointers, i.e. `[0,8N)` | objdump |
| 11. Aliasing | **partially derived**: at each index the `x` limb is read before the `z` limb is written, which is compatible with `z == x`; whether upstream ever calls it in place is **still `to-derive`** (call-site fact) | objdump + source |
| 12. Termination | **derived**: fully unrolled, 16 sites, no loop | objdump |

**Derived by execution, not by proof.** With `supportADX=0` and again with
`supportADX=1`, the compiled `addMulVVW1024` agreed with the §1.2 oracle on **55,772 cases
per path, 0 mismatches** (111,544 total executions of the 1024 routine; seed 20261208;
pattern cross-product plus seeded random and sparse corpora; guard limbs after the 16
result limbs were untouched). Supplementary runs on the same object's `addMulVVW1536`
(N=24) and `addMulVVW2048` (N=32) gave **96,668** and **151,388** cases per path,
respectively, 0 mismatches. The host CPU exposes ADX and BMI2, so both paths ran; the
paths are selected by writing the same `supportADX` byte the disassembly tests. A cap of
8G through `tools/cap.sh` was used; the group peak was 31.6 MB RSS.

**Still `to-derive` (unchanged by this task).** The *upstream* package-qualified symbols
(`crypto/internal/fips140/bigmod.addMulVVW1024`, …) and the upstream object hash/build;
dependence on `GOAMD64` and other toolchain settings; the formal κ-column mapping of §1.5;
the in-place call-site question; the pure-Go fallback at an upstream commit; and every
proof obligation of §4. Execution agreement is finite and is **not** a machine-code proof;
moreover, the generic source path was published in XCII.360, so this is not a blind
synthesis. No HOL theorem is claimed.

---

## 9c. ARM64 static binding (XCII.364 follow-up)

**Scope and limitation.** This section binds the arm64 sibling of the same family,
`crypto/internal/fips140/bigmod/nat_arm64.s`, from a cross-compiled object. The host is
amd64: the arm64 object was **not executed**, there is **no arm64 differential**, and no
arm64 engine run exists. Everything below is static binding.

| item | value |
|---|---|
| source | `/usr/lib/go/src/crypto/internal/fips140/bigmod/nat_arm64.s`, SHA-256 `e48ea304e2433cec8d480cac7d326cef2556eef5dc0852c0228c3c8280b55d53` |
| copied file | `.bench/goasm-arm64/nat_arm64.s`, same SHA-256 (verbatim copy) |
| build | `GOOS=linux GOARCH=arm64 CGO_ENABLED=0 /usr/bin/go build -trimpath -buildmode=archive -o pkg_arm64.a .` (GOARM64 default `v8.0`), offline |
| archive | `.bench/goasm-arm64/pkg_arm64.a`, SHA-256 `6f0c7d9342e521811f563a2671b792ed1f1a98b5c4e4d65dc9f54241f14cccdf`; reproduced byte-identically with a second `GOCACHE` |
| members | `nat_arm64.o` `69e753b92b1d4478747fc042310fc057b78e7c466cd293a3b468bab62dae6404`, `_go_.o` `ec979ae7ed4f0dedd84d5f25bdbd552668158407cfbe4e34b86386699c24d692` |
| cross-linked ELF | `.bench/goasm-arm64/testbin_arm64`, SHA-256 `eaf6dc6b…`, ARM aarch64, produced for symbol metadata only, never run |

**Symbols and binding.** `goasmtest.addMulVVW1024` in `nat_arm64.o` is a 16-byte stub at
`st_value 0xd13` (`st_size 16`); the linked name is `goasmtest.addMulVVW1024.abi0` at
`0x1383a0`, size 16. The stub is `MOVD $16, R0` followed by a tail `JMP addMulVVWx`; the
shared body `addMulVVWx` (a **global, non-package-qualified** symbol, because the source
writes `TEXT addMulVVWx(SB)`) is at object `0xd43` / size 144 and linked `0x1383b0` / 144.
The 144-byte extent includes 12 bytes of zero padding after the `RET` at `0x138430`;
the return PC is `0x138434` (object `0xdc7`). The stub tail-jumps from `0x1383a4` to
`0x1383b0`. The 1536 and 2048 stubs are likewise present in the object at `0xd23` and
`0xd33` (16 bytes each), setting R0=24 and R0=32; they were dead-code eliminated from the
metadata ELF, so only their object values exist.

| fact | value |
|---|---|
| ABI | stubs ABI0 `$0-32`; body `NOFRAME` and `NOSPLIT`, `$0`; autogenerated ABIInternal wrapper in `_go_.o` (48-byte symbol at `0x18be`) maps `R0,R1,R2` to the ABI0 frame and reloads the result into `R0`; the wrapper is dropped from the linked ELF |
| arguments | `z+0(FP)` → `8(RSP)`→R1, `x+8(FP)` → `16(RSP)`→R2, `y+16(FP)` → `24(RSP)`→R3, `c+24(FP)` → store R4 to `32(RSP)` |
| `N` | 16: the 1024 stub sets R0=16; the shared loop subtracts 4 per iteration and stops on `CBZ`, hence 4 iterations |
| multiply predicate | `MUL` (low 64) ×4 and `UMULH` (high 64) ×4 per 4-word iteration |
| carry predicate | `ADDS` ×2, `ADCS` ×6, `ADC` ×2 per 4-word iteration; `LDP.P`/`STP.P` advance x and z by 16 bytes |
| entry PC | stub `0x1383a0`; body `0x1383b0` |
| return PC | `0x138434` (exclusive); `RET` at `0x138430` |
| `supportADX` | declared in the scratch package for source parity (`B`, 1 byte in `_go_.o`) but **not referenced** by the arm64 assembly and absent from the linked ELF |

**Nine-case matrix.** Execution status only; the engine columns are deliberately empty.

| width | amd64 generic | amd64 ADX | arm64 |
|---|---|---|---|
| 1024 (N=16) | **executed**: 55,772 cases, 0 mismatches | **executed**: 55,772 cases, 0 mismatches | **static binding only**; not executed (host amd64) |
| 1536 (N=24) | **executed**: 96,668 cases, 0 mismatches | **executed**: 96,668 cases, 0 mismatches | **static binding only**; not executed |
| 2048 (N=32) | **executed**: 151,388 cases, 0 mismatches | **executed**: 151,388 cases, 0 mismatches | **static binding only**; not executed |

For all nine cases the Tekmerion engine columns — closure, axiom mask, construction time,
peak memory, primitive inferences, manual interventions — are **not run**: the Go target
is not wired into the engine. No numbers are reported for them because none were produced.
The amd64 cases are execution differentials, not engine proofs; the arm64 cases are static
bindings, not proofs at all.

---

## 9d. Upstream object identity, HOL decode, and ABI0 specification (XCII.364 follow-up 2)

**Scope.** This section adds binding and decode evidence only: the real stdlib object
built from GOROOT, a byte comparison with the scratch body, a full HOL decode of the
902 bytes, and the ABI0 specification read from the decoded frame. It is **not** a proof
closure, the arm64 sibling is still **not executed**, and the alias precondition remains
unresolved.

### Upstream object

| item | value |
|---|---|
| build | `env GOTOOLCHAIN=local GOPROXY=off ... /usr/bin/go build -buildmode=archive -o .bench/goasm-upstream/bigmod.a crypto/internal/fips140/bigmod`, offline |
| archive | `.bench/goasm-upstream/bigmod.a`, SHA-256 `e1a0c89a38b24ecc98dfdfd1ae9aebc330ed91da88ed918fa12e61261d0c97bb`, 377 608 bytes; reproduced byte-identically with a second `GOCACHE` |
| member `nat_amd64.o` | SHA-256 `8a4a884baf8750ab65d1fb33bbbb91397b2e6cef96722a10acdf931d5bfc7a08`, 10 249 bytes |
| symbol | `crypto/internal/fips140/bigmod.addMulVVW1024`, object `st_value 0x1662`, `st_size 902` (wrapper in `_go_.o` at `0x526ad`, 51 bytes) |
| body | 902 bytes, SHA-256 `e34e3cc9a7456f281f56adbb6ba1059d58fc5109122434539da942faf1e428e7`, file offset `0x16e7` |

**Byte comparison.** The scratch body (`.bench/goasm/extract/nat_amd64.o`, file offset
`0x15b5`, same 902-byte SHA-256) and the upstream body differ in **0 of 902 byte
offsets**: `BYTE_IDENTICAL`. In both objects the text blob starts `0x85` bytes before
the symbol value, so the file offset is `symbol_value + 0x85`. The comparison is of the
assembled object bytes, including the zero placeholder where the `supportADX` RIP
displacement is relocated; relocation records themselves were not compared.

### HOL decode

The 902 bytes were decoded with the pinned s2n-bignum x86 model
(`.bench/s2n-bignum/x86/proofs/decode.ml` plus `x86.ml`, loaded by `x86/proofs/base.ml`)
under HOL Light commit `d30e8239` and s2n-bignum commit `5e0fc782`, capped at 12 G:

| result | value |
|---|---|
| instructions decoded | **209** |
| bytes consumed | **902 / 902** |
| decode failures | **0** |
| `MULX` | 16 (first at offset 519) |
| `ADCX` | 17 (first at offset 524) |
| `ADOX` | 17 (first at offset 530) |
| last instruction | `RET` at offset 901 |

Every instruction decodes, including the VEX-encoded `MULX4`/`ADCX`/`ADOX` chain. The
local `go tool objdump` mis-decoded those VEX bytes in the amd64 scratch run; the HOL
model is the authority here. The decode reaching exactly 902 bytes and ending at `RET`
also corroborates the extraction boundaries of the body.

### ABI0 specification (from the decoded frame)

Frame `$0-32`, `N = 16` limbs of 64 bits (`B = 2^64`):

| argument | ABI0 location | decoded witness |
|---|---|---|
| `z` | `+0(FP)` = `8(RSP)` | offset 13: `MOV rcx, [rsp+8]` |
| `x` | `+8(FP)` = `16(RSP)` | offset 18: `MOV rbx, [rsp+16]` |
| `y` | `+16(FP)` = `24(RSP)` | offset 23: `MOV rsi, [rsp+24]` |
| `c` | `+24(FP)` = `32(RSP)` | offset 896: `MOV [rsp+32], rbx` |

The ADX path repeats the same frame reads at offsets 498/503/508. The result relation is

```text
Z' + B^N c = Z + X*y ,   X = sum x_i B^i ,  Z = sum z_i B^i ,  Z' = sum z'_i B^i
```

with the per-limb recurrence `s_i + B*c_{i+1} = z_i + x_i*y + c_i`, `c_0 = 0`,
`s_i = z'_i`, `c_N = c`; under the bounds of §1.3, `0 <= c <= y`. This is the same
equation as §1.2 and §1.3, now tied to the decoded frame rather than assumed.

**Alias precondition (not established here).** The 16-limb regions of `z` and `x` must
be either disjoint or the same pointer. Partial overlap (`z = x + k`, `0 < |k| < 8N`) is
not covered by the observed read-before-write order and must be excluded by a caller-side
specification. Read-before-write at each index is evidence for the exact-alias case, not
a proof of it.

### Limits of this section

- The execution differential of §9b used the scratch object; the upstream archive was
  **not executed**. Its 902-byte body is byte-identical, so the execution evidence is
  about the same machine bytes, but identity of the archive build is not itself an
  execution result.
- A successful HOL decode is not a refinement proof. No machine-code theorem, engine
  run, closure, axiom mask, or sealed result is claimed.
- The arm64 sibling remains statically bound only and was not executed (host amd64).
- The alias precondition and the in-place call-site question remain `to-derive`.
