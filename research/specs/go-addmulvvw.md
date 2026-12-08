# XCII.353 / T11.55.6.1 — Specification of Go's `addMulVVW` family

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created).
- **Status:** specification drafted, no build, no proof run, no capture. This document is
  the *published, mechanically-derivable specification* that must precede the blind run;
  the run itself is **not executed** (memory gate: `available 26` GB, below the AGENTS §7a
  36 GB gate — see §0).
- **Scope of this document:** derive the mathematical specification of Go's
  `addMulVVW`/`mulAddVWW`/`addVV`/`addMulVVWW` carry-chain family from the known generic
  fallback semantics and the known ABI, and state exactly which fields must be read from a
  *supplied compiled object* to bind the spec to a concrete machine routine. Every field that
  cannot be fixed without an object is tagged **`to-derive-from-object`**.
- **Not claimed here:** any proof of a Go object, any benchmark, any coverage row, any
  statement about a model vendor. No Go source or object exists in this repository and none
  was fetched (constraint: no network).

---

## 0. Resource state and why no run is executed

Read-only `free -g` at task start (the only command run against the host besides `git` and
the tiny reference model of §3.2, which allocates a few MB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          99           9           0          16          26
```

Available memory is **26 GB**, below the 36 GB = 3 × 12 GB gate of AGENTS §7a. Accordingly
this task performs **no** `cargo`, HOL Light, `tools/cap.sh`, capture, or sweep. The reference
model of §3.2 is a pure-Python integer model; it is not a build and allocates no more than a
few MB.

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
case, §1.6), the bound relaxes to `c_N < B` and, more tightly, `c_N <= y + 1`.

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

### 1.5 The ADX two-chain case: two weighted potentials in one invariant

The amd64 fast path uses `MULX` (BMI2 widening multiply: implicit `RDX` multiplicand, product
split `hi:lo` into two GPRs) and the two independent ADX carry chains `ADCX` (carry flag, CF)
and `ADOX` (overflow flag, OF). Because the chains are independent, two accumulations proceed
in parallel. The single invariant of §1.4 resolves into **two weighted potentials whose sum is
the same invariant**.

`MULX` splits each product `x_k·y = hi_k·B + lo_k`. `lo_k` lands in column `k` (weight `B^k`);
`hi_k` lands in column `k+1` (weight `B^{k+1}`). Assign one chain to each half; let
`c^{lo}_k`, `c^{hi}_k` be the two carry streams. Define

```text
P^{lo}_i = nsum_{k<i} B^k·s^{lo}_k   + B^i·c^{lo}_i          (CF chain,  weight B^k)
P^{hi}_i = nsum_{k<i} B^{k+1}·s^{hi}_k + B^{i+1}·c^{hi}_i    (OF chain,  weight B^{k+1})
```

Each potential independently satisfies a `MULADD_FOLD_N` shape (with `a = y`, `h = x`, and its
own half of the product). The combined invariant carried by the routine is their sum:

```text
P_i := P^{lo}_i + P^{hi}_i
     = nsum_{k<i} B^k·z_k + y·nsum_{k<i} B^k·x_k  =: R_i .
```

i.e. **one invariant, two weighted potentials**: the `B`-shift (`δ = 1` limb) between the two
chains is absorbed into the weight of the `hi` potential, and the observable output is the
column-wise merge of the two digit streams. The final reconciliation instructions (the closing
`adcx`/`adox` plus the residual `adc` that folds the last carries) are where the two terminal
carries `B^N·c^{lo}_N` and `B^N·c^{hi}_N` are combined into the single returned `c`.

This is the model the engine must recognise: a *sum* of fold potentials, not one fold. The
concrete assignments — which chain sees `lo` vs `hi`, the exact offset `δ`, the unroll order,
and the merge sequence — are **`to-derive-from-object`** (§2.4, §2.5). The generic (non-ADX)
path is the single-potential `P_i = R_i` and is the direct §1.4 instance.

### 1.6 The `math/big` siblings

The same fold family, generated by `go generate ./internal/asmgen` across architectures
(geometry per the generated asm interface; exact signatures **`to-confirm-from-source`**):

| routine | shape | fold instantiation |
|---|---|---|
| `addVV` | `z = x + y`, returns carry | addition fold: `MULADD_FOLD_ONE` (`a = 1`) with `h_i := x_i + y_i`, `cin = 0` |
| `mulAddVWW` | `z = x·y + r`, `r` a word addend | `MULADD_FOLD_N` with `a = y`, `h = x`, `cin = r`, `z ≡ 0` |
| `addMulVVWW` | `z = x·y + r`, additive addend `r` | additive-carry fold: `MONT_FOLD_N` (or §1.4) with the `r` term as `z` and/or `cin` |
| `addMulVVW` | `z += x·y` (this target) | `MONT_FOLD_N`, `z` = destination pre-state, `cin = 0` |

`addVV` is the one member whose per-limb operand is a *sum of two limb streams* rather than a
product; it still reduces to the `a = 1` fold with `h_i = x_i + y_i`. `mulAddVWW` is the clean
`MULADD_FOLD_N` instance because it has no prior destination content, only the incoming addend
`r = cin`. `addMulVVW` is the `MONT_FOLD_N` instance because of the additive destination.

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
8. **ADX chain assignment and offset.** Which chain (CF or OF) receives each product half, the
   weight offset `δ` (in limbs) between the chains, the unroll factor, and the closing
   reconciliation instruction sequence that produces `c`. `to-derive-from-object`.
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

---

## 3. Mechanical derivation procedure

The specification is *derived*, not hand-written, in the following fixed order. Steps 1–3 need
no object; steps 4–6 need the supplied object; step 7 is the cross-check.

1. **Fix the constants.** `B = 2^64`; `N` from the symbol suffix (`16/24/32`); `c_0 = 0`.
2. **Write the generic semantics.** The per-limb recurrence (R) with `c_0 = 0` is the Go generic
   fallback: `z[i] += x[i]*y + carry; carry = ...` — read before write at each index, forward
   only. This is documented, not inferred from the object (§1.2).
3. **Instantiate the fold.** Substitute into the kernel-checked `MONT_FOLD_N` per §1.4:
   `d := y`, `m := x`, `z :=` destination-pre, `s :=` destination-post, `cin := 0`. Emit the
   HOL specification as a definition plus the two-part theorem
   `Z' = (Z + X·y) mod B^N  /\  c = (Z + X·y) div B^N`. The div/mod close uses (C) and
   radix-representation uniqueness.
4. **Read the object's binding.** Fill every `to-derive-from-object` field of §2.4 from the
   supplied object (symbols, convention, offsets/registers, entry/return PCs, `N`, path, chain
   data, store addressing, regions, aliasing, termination).
5. **Select the path and emit its fold instance.** Generic → single `MONT_FOLD_N` instance.
   ADX → two `MULADD_FOLD_N`-shaped potentials plus their sum (§1.5). arm64 → the generic
   four-word instance, unrolled.
6. **Bind memory to arrays.** Prove, per path, the correspondence
   `x_k = read64(x_ptr + 8k)`, `z_k = read64(z_ptr + 8k)` (pre-write), `s_k = write64(z_ptr + 8k)`
   and `c = return-slot` (or return register). This is the operand-forcing obligation.
7. **Cross-check with the reference model.** Run the Python model of §3.2 against the object (or
   its source) on the published vectors and random cases. The model is a *checking oracle for
   the specification*, not a proof.

### 3.1 Why this is mechanical

Every step's input is either a constant fixed by the symbol (`N`), a documented semantic (step
2), a kernel-checked lemma (step 3), or a field read from the object (step 4). No step requires
the author to invent an invariant: the invariant of §1.4 is `MONT_FOLD_N` and that of §1.5 is
its two-potential sum. The only authored artifact is the *mapping* from object fields to fold
binders, which is fully enumerated in §2.4.

### 3.2 Python reference model (self-contained) and test vectors

The model below is the generic fallback semantics of §1.2 with a parametrised radix, so it can
be checked at small radices (hand-auditable) and at `B = 2^64`. It was run once at task time
(scratch copy `.bench/t115561/refmodel.py`, thousands of randomized cases; `.bench/` is
git-ignored and not committed). The output is reproduced verbatim in §3.3.

```python
import random


def addmulvvw(radix_bits, n, x_limbs, y, z_limbs):
    """Generic per-limb semantics.

    z += x * y (mod B**n); returns the final carry c = (Z + X*y) // B**n.
    B = 2**radix_bits; z_limbs is not mutated (a copy is returned).
    """
    B = 1 << radix_bits
    mask = B - 1
    z = list(z_limbs)
    carry = 0
    for i in range(n):
        t = z[i] + x_limbs[i] * y + carry
        z[i] = t & mask          # s_i = t mod B
        carry = t >> radix_bits  # c_{i+1} = t div B
    return z, carry


def from_limbs(radix_bits, limbs):
    B = 1 << radix_bits
    v = 0
    for l in reversed(limbs):
        v = (v << radix_bits) | l
    return v


def check(radix_bits, n, x, y, z):
    B = 1 << radix_bits
    z2, c = addmulvvw(radix_bits, n, x, y, z)
    # whole-array identity: Z' = (Z + X*y) mod B^n, c = (Z + X*y) div B^n
    X = from_limbs(radix_bits, x)
    Z = from_limbs(radix_bits, z)
    S = Z + X * y
    assert from_limbs(radix_bits, z2) == S % (B ** n), "low part mismatch"
    assert c == S // (B ** n), "carry mismatch"
    assert c <= y, "carry bound c <= y violated"          # bound (C)
    carry = 0
    for i in range(n):
        t = z[i] + x[i] * y + carry
        # per-limb identity (R): s_i + B*c_{i+1} = z_i + x_i*y + c_i
        assert B * (t // B) + (t % B) == t
        assert z2[i] == t % B
        carry = t // B
    return z2, c


def rand_case(radix_bits, n, rng):
    B = 1 << radix_bits
    x = [rng.randrange(B) for _ in range(n)]
    z = [rng.randrange(B) for _ in range(n)]
    y = rng.randrange(B)
    return x, y, z


if __name__ == "__main__":
    # 1. Randomized cross-check against Python big integers, several radices.
    rng = random.Random(20261208)
    trials = 0
    for bits in (8, 16, 32, 64):
        for n in (1, 2, 3, 4, 5, 8, 16):
            for _ in range(2000):
                x, y, z = rand_case(bits, n, rng)
                check(bits, n, x, y, z)
                trials += 1
    print("random_trials_ok", trials)

    # 2. Small hand-auditable vector (N=2, B=2^64).
    x = [0xffffffffffffffff, 0x0000000000000002]
    y = 0x3
    z = [0x0000000000000001, 0xfffffffffffffffe]
    z2, c = check(64, 2, x, y, z)
    print("V_small_B=2^64 N=2")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 3. 1024-bit case (N=16), a structured all-ones-ish vector.
    n = 16
    x = [0xffffffffffffffff] * n
    y = 0xffffffffffffffff
    z = [(0x0123456789abcdef * (i + 1)) & 0xffffffffffffffff for i in range(n)]
    z2, c = check(64, n, x, y, z)
    print("V_1024_structured N=16")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))
    print("  Z+X*y =", hex(from_limbs(64, z) + from_limbs(64, x) * y))

    # 4. 1024-bit case (N=16), deterministic pseudo-random vector.
    x = [rng.randrange(1 << 64) for _ in range(n)]
    y = rng.randrange(1 << 64)
    z = [rng.randrange(1 << 64) for _ in range(n)]
    z2, c = check(64, n, x, y, z)
    print("V_1024_random N=16 seed=20261208")
    print("  X =", [hex(v) for v in x])
    print("  y =", hex(y))
    print("  Z =", [hex(v) for v in z])
    print("  Z' =", [hex(v) for v in z2])
    print("  c =", hex(c))

    # 5. Edge cases for the carry bound.
    n = 4
    edge = [
        ("all_zero", [0] * n, 0, [0] * n),
        ("x_max_y_max_z_max", [2**64 - 1] * n, 2**64 - 1, [2**64 - 1] * n),
        ("x_max_y_max_z_zero", [2**64 - 1] * n, 2**64 - 1, [0] * n),
        ("y_zero", [2**64 - 1] * n, 0, [2**64 - 1] * n),
        ("y_one_z_max", [2**64 - 1] * n, 1, [2**64 - 1] * n),
    ]
    for name, x, y, z in edge:
        z2, c = check(64, n, x, y, z)
        print("EDGE", name, "c =", hex(c), "bound c<=y:", c <= y)
```

### 3.3 Verbatim model output (the vectors the HOL spec must match)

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
```

The small vector is hand-auditable: `X = 3·2^64 − 1`, `y = 3`, `Z = 2^128 − 2^65 + 1`, so
`Z + X·y = 2^128 + 7·2^64 − 2`, giving `Z' = 7·2^64 − 2 = [0xfffffffffffffffe, 0x6]` and
`c = 1`. The structured vector attains the tight bound `c = y = 2^64 − 1` with `X` all-ones,
confirming (C) is tight. The randomized arm covers 56 000 cases across radices `2^8 … 2^64`
and `N ∈ {1,2,3,4,5,8,16}`.

---

## 4. Proof obligations

The HOL specification, once derived, carries these obligations. They are stated so the run can
be judged against them; none is discharged here.

1. **Functional correctness.** From the per-limb recurrence (R), `c_0 = 0`, and the digit
   bounds (T): prove
   `Z' = (Z + X·y) mod B^N  /\  c = (Z + X·y) div B^N`.
   The weighted identity is `MONT_FOLD_N` (§1.4); the div/mod close is radix-representation
   uniqueness plus `c < B`. For the ADX path, prove the two-potential sum equals the same
   `R_N` (§1.5) and the merge yields `c`.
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

- **Applicable constructor.** The generic path's fold is `MONT_FOLD_N` (XCII.345,
  `tools/montredc_check.ml`), which already carries the additive destination term, with
  `(d, m, z) = (y, x, destination-pre)`. `MULADD_FOLD_N` (XCII.317, `tools/muladd_check.ml`)
  is the `z ≡ 0` instance and matches `mulAddVWW` (with `cin = r`); `MULADD_FOLD_ONE` matches
  `addVV` with `h_i = x_i + y_i`. No new arithmetic lemma is needed for the generic
  `addMulVVW` fold; it is a substitution instance.
- **What the two-chain ADX case needs.** The single `MONT_FOLD_N`/`MULADD_FOLD_N` instance
  models one weighted potential. ADX needs the **sum of two potentials** with a one-limb weight
  offset (§1.5). Two routes: (a) apply the fold twice, once per chain (each to its product half),
  and add the two conclusions with an additive-combination lemma over the disjoint column sets;
  or (b) a dedicated `MULADD_FOLD_N_DUAL` asset that carries `(c_lo, c_hi)` and offset `δ`
  directly and concludes the summed invariant. Route (a) reuses the existing theorem verbatim;
  route (b) is one new induction, structurally the same as `MULADD_FOLD_N` plus a second stream.
  Either way the engine must recognise two carry streams and the closing reconciliation, and
  must support a *sum* of potentials as a single invariant.
- **What the specification parser must support.**
  - Two pointer arguments + one scalar operand + one scalar return (carry), with the scalar
    operand forced to a constant stream (`force_y`, §1.4).
  - A fixed limb count `N` from the symbol, not a loop-derived bound (the ADX path is unrolled).
  - Forward-only, read-before-write per-index memory effects on the destination, and a
    read-only source array.
  - **Two** named carry flags (CF via `adcx`, OF via `adox`) as distinct carry streams, each
    with its own weight offset, plus the merge step that folds both terminal carries into the
    returned carry.
  - The `a ≤ B` / `y < B` typing of the forced scalar (so `MONT_FOLD_N`'s `d < B` premise is
    discharged).
- **Expected first residual.** The **operand-forcing / memory-correspondence** obligation
  (§3 step 6): `x_k = read64(x_ptr + 8k)`, `z_k = read64(z_ptr + 8k)` pre-write,
  `s_k = write64(z_ptr + 8k)`, and `c =` the return slot/register. On the generic path this is
  the first residual because the arithmetic close is already a lemma application; the binding
  of memory limbs to the fold's `m`, `z`, `s` binders is what remains. On the ADX path the
  first residual is expected to be the **chain merge** — reconciling the two terminal carries
  into `c` — because that is the step the single-potential constructors do not yet model.

---

## 6. Independence and trust

**Why this is blind at both levels.** The engine has no HOL proof of Go's `addMulVVW`,
`mulAddVWW`, `addVV`, or `addMulVVWW` to read, and no template learned from one. This
repository contains no Go object, no Go proof, and no reference to `addMulVVW`/`math/big`
(a content search over `research/`, `tools/`, `src/` returns only unrelated `FIPS 180-4`
SHA-256 mentions). Therefore:

- **L1 (no proof to read):** there is no human- or machine-checked proof of these routines in
  the engine's input set, so the answer cannot be copied at the statement level.
- **L2 (no learned template):** no prior proof of this family shaped a constructor, because no
  such proof was ever in the corpus; the engine must derive the two-chain invariant from the
  object and the published spec, not from a memorised pattern.

The trust question thus moves to the **specification**, which is why it must be published (this
file) and **frozen/timestamped before the run**: pin the engine commit and the frozen-engine
digest, pin this document's hash, and register the run so that the spec and engine cannot be
adjusted after seeing the first residual (T11.55.6.2, `tools/sealed_readbarrier.sh` for the
physical barrier, T11.55.6.3).

**Residual trust.** Even with a published spec, the result rests on:

1. **The Go ABI binding.** That the supplied object at the bound symbols really implements the
   documented semantics with the read-from-object argument layout (§2.4). A wrong offset or a
   wrong `N` binds the spec to the wrong routine.
2. **The ISA model.** That the HOL x86/arm64 semantics are faithful for `MULQ`/`MULX`/`ADCX`/
   `ADOX`/`ADDS`/`ADCS`/`MUL`/`UMULH`. The repository records that `adox` once lacked a
   semantics (XCII.2); coverage exists now but must be confirmed on the *frozen* engine.
3. **The "no prior verification exists" claim.** See §7 item 5 — this is the load-bearing
   assumption for blindness and must be checked (network) before the run; it cannot be verified
   offline.

The Python model of §3.2 is a *checking oracle for the specification only*; it is not trusted as
a proof and confers no soundness on the HOL result.

---

## 7. Risks

1. **Go's ABI.** ABI0 (stack) vs ABIInternal (register) changes every argument binding; a wrong
   choice silently binds to the wrong operand. Mitigation: read the convention from the object
   (§2.4 items 2–4); do not assume the `z+0(FP), x+8(FP), y+16(FP), c+24(FP)` layout.
2. **The ADX interleaving.** The two-chain model (§1.5) is correct at the mathematics level, but
   the *assignment* of chain to product half, the weight offset `δ`, the unroll order, and the
   merge sequence all vary with compiler version and are `to-derive-from-object`. A wrong `δ`
   breaks the summed invariant. Mitigation: derive `δ` and the merge from the disassembly; do
   not assume `δ = 1`.
3. **Unrolled loops.** The ADX path has no loop counter; `N` and the trip count come from the
   symbol suffix and the count of `MULX`/store sites. A miscount binds to a truncated routine.
   Mitigation: cross-check the suffix against the site count.
4. **ISA-model coverage.** If the frozen engine's x86 ADX or arm64 widening-multiply semantics
   is incomplete (the historical `adox`-without-semantics bug), the proof is vacuous or refuses
   for the wrong reason. Mitigation: confirm coverage on the frozen engine before the run; a
   refusal attributable to missing semantics is a *blocker*, not a residual.
5. **The blindness claim may be wrong.** "No formal verification of these routines exists" is a
   review assertion, not something this repository can confirm offline (no network, no Go
   source). If a formal proof of Go's assembly exists and is public, the L1 blindness claim
   fails and the target must be re-evaluated. This must be checked (with network) and recorded
   in the run's freeze receipt before the run is admitted. Until then, "blind at L1/L2" is a
   **conditional** claim.
6. **Aliasing.** If any call site passes partially overlapping `z` and `x`, the whole-array
   formula does not hold and the spec's non-overlap premise is violated. Mitigation: enumerate
   call sites or restrict the theorem to disjoint-or-identical arguments (§4 item 3).

---

## 8. What this document does not do / does not claim

- It does **not** prove, simulate, or adjudicate any Go object; no object exists in the tree and
  none was fetched.
- It does **not** run `cargo`, HOL Light, `tools/cap.sh`, or any capture (memory gate, §0).
- It does **not** fix any ABI offset, register, symbol name, `N`-confirmation, chain offset, or
  store addressing for a concrete object; every such value is `to-derive-from-object` (§2.4).
- It does **not** confirm the "no prior verification exists" claim; that is a residual trust
  item to be checked (with network) before the run (§6, §7 item 5).
- It does **not** claim constant-time security; that is out of scope (§4 item 5).
- It does **not** modify `src/`, `tools/bridge.ml`, `BIGNUM_OPS`, any ledger, or any sealed
  artifact.
