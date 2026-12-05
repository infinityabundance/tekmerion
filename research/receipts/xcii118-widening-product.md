# XCII.118 — a typed widening product, and the madd obstruction moved to summation

**Tasks.** T11.21.6 (typed widening product) and the first half of T11.21.10
(ARM `madd`). The product `x*y` is now one atom in the linear conservation
system; its low and high machine words are separate channels
`ℓ` and `h` with the certified decomposition `x*y = ℓ + B*h`. `compose_body`
pairs the decoded `mul`/`umulh` writes from their operands (not from the
mnemonic alone) and composes a straight-line product-accumulate body. ARM
`bignum_madd` still refuses, but the product channel is no longer the
obstruction: the inner per-iteration recurrence now composes, and the precise
next missing fact is the summation of that recurrence over its own bound
(T11.21.7).

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          60           4           1          59          65
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          62           6           1          54          62
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 65/3 G) = 12G`. Every build, test and
clippy run went through `tools/cap.sh 12G --`; every emit through
`tools/cap.sh --timeout 300 4G --`, one at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  162G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran, and `.bench/` artefacts are not
committed.

---

## 2. T11.21.6 — the typed product and its channels

### 2.1 The atom and the decomposition

`src/tools/arith_derive.rs` gains a typed product quantity:

```rust
pub struct ProductTerm { pub left: String, pub right: String }

pub enum Quantity {
    Value(ValueTerm),
    Product(ProductTerm),   // x*y, one atom
    Carry(CarryValue),
    CarryLabel(String),
}
```

The operands are versioned SSA values (`x11@0`, `x12@0`), so the atom names the
values the multiply actually read, not a bare register. The product is never
expanded into operand cross-terms; the linear engine treats `Product(x,y)` as
one quantity.

The low and high words are a `ProductChannels` pair:

```rust
pub struct ProductChannels { pub product: ProductTerm, pub low: String, pub high: String }
```

with the certified decomposition

```
low + B*high - product = 0        i.e.   x*y = ℓ + B*h
```

(`decomposition()`), and the same relation read as a two-channel invariant
`product = ℓ + B*h`, weights `B^0` and `B^1` (`invariant()`).

### 2.2 Pairing is established from the operands

The pairing rule is data, not a mnemonic table:

| Arch | Instruction | Word | Sources | Destination |
| --- | --- | --- | --- | --- |
| ARM | `mul xD,xN,xM` | low | `xN,xM` | `xD` |
| ARM | `umulh xD,xN,xM` / `smulh` | high | `xN,xM` | `xD` |
| x86 | one-operand `mul` / `imul` | both | implicit `rax` and `r/m` | `rax` (low), `rdx` (high) |
| x86 | `mulx rH,rL,r/m` | both | implicit `rdx` and `r/m` | `rH` (high), `rL` (low) |

A low and a high pair only when they read **the same versioned operands** and
write **distinct destinations**. The SSA pass resolves reads before bumping the
destination, so `umulh x11,x11,x12` reads `x11@0` and writes `x11@1`, exactly
the `x11@0` that `mul x13,x11,x12` reads. This is what makes the pair valid and
the later `adcs x7,x7,x11` read the high word (`x11@1`) rather than the operand.

Refusals, all typed:

- `WideningProductUnpaired { mnemonic, operands, slot }` — a `mul` with no
  `umulh` consumer, or an `umulh` with no `mul`.
- `WideningProductAmbiguous { product, slot, candidates }` — more than one
  candidate partner, or an overlapping destination pair.
- `WideningProductUnchanneled { mnemonic, operands }` — a multiplier-like
  instruction that is not a 64x64->128 low/high pair (`madd`, `msub`, the
  32x32 widening forms, multi-operand `imul`).
- `ProductWordUnconsumed { word }` — a typed word that no composed equation
  consumes.

Loop-control arithmetic is not pulled into the chain: a non-carry-reading
`adds`/`subs` is lifted only when it consumes a typed product word. A carry read
whose producer is outside the composed chain is refused
(`CarryProducerNotModeled`), and a backward branch inside the slice is refused
(`NestedRecurrenceNotSummed`) because one iteration is not the whole loop.

### 2.3 Composition

`compose_product_body` starts from the decomposition and repeatedly composes
the accumulator with an equation that shares an eliminable quantity of the
opposite sign. The product atom and the boundary words have one sign only, so
they are never eliminated; the low/high channels and the carries are. Each
step is a checked `EliminationCertificate`, so the final certificate replays
from its own equations. For the straight-line body

```
mul   x13, x11, x12
umulh x11, x11, x12
adcs  x6,  x6,  x13
adcs  x7,  x7,  x11
```

the composed relation is exactly

```
B*x7@1 + x6@1 + B^2*c2 = x11@0*x12@0 + x6@0 + B*x7@0 + c0
```

one product atom and the two channels, with no `x11@0` or `x12@0` term.

`StepEquation`'s carries are now optional: `carry_in = None` for a fresh
`adds`, `carry_out = None` for an AArch64 `adc` (which does not write flags).
Architectural zero registers (`xzr`/`wzr`) are omitted from the linear form.

---

## 3. The four tests

All in `tests/tools_arith_derive.rs`:

| Test | Assertion |
| --- | --- |
| `a_mul_umulh_pair_yields_low_and_high_channels` | `widening_products` yields one pair for `x11@0*x12@0`, low `x13@1`, high `x11@1`; the invariant has two channels of weights `B^0` and `B^1`. |
| `the_product_is_linear_in_its_decomposition` | the composed relation has coefficient `-1` on the single product atom and no `x11@0`/`x12@0` term; the accumulator coefficients are `x6@1:+1`, `x7@1:+B`, `x7@0:-B`, `x6@0:-1`, `c2:+B^2`, `c0:-1`. |
| `an_unpaired_widening_multiply_is_refused` | a `mul` alone and a `umulh` alone are each `WideningProductUnpaired`; a `mul`/`umulh` over different operands is also refused. |
| `the_product_certificate_replays` | `certificate.check() == Ok(())` and the rendered relation is the boxed 128-bit accumulate form. |

Test tail:

```
running 26 tests
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;
```

---

## 4. T11.21.10 — ARM `madd` attempt

`arm.bignum_madd.BIGNUM_MADD_CORRECT` was retrieved into
`.bench/xcii118/madd/wd/` and emitted twice with the final binary (capped, one
at a time). Both runs exit `1` and print the same refusal, quoted verbatim:

```
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd
(phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); the typed product channel
is established (T11.21.6), but the composed mechanism still cannot express the whole routine:
the inner loop recurrence (counter ?) must be summed over its own bound before it can compose
with the outer loop; the inner body (counter X10) composes per iteration to
`2 EXP 64^2*x8@1 + x6@1 + 2 EXP 64*x7@1 = x11@0*x12@0 + x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0`;
the inner recurrence (counter X10) must be summed over its own bound before it can compose
with the outer loop. The missing composed facts are the inner-loop recurrence summed over its
own bound (T11.21.7) and the register-carried accumulator words as channels across the two
loops; the 64x64->128 product is no longer the blocker. Target rows stay superseded
(T11.7.1, T11.20.6).
```

The two iterations of the inner loop (counter `X10`) are exactly the typed
product plus the three-word accumulator; the relation above is the per-iteration
recurrence `A' = A + x*y` in the low/mid/high channels `x6,x7,x8`. It is not
summed: one iteration is not `k` iterations. `answer.txt` was not produced, so
`combine-answer-and-setup.py` / `run-answers.sh` were not run and no judge file
or `PROFILE` line exists to quote. No answer was emitted and no judge `OK` is
claimed.

**Next precise obstruction:** T11.21.7 — derive
`P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j` from the inner-loop transitions and use the
induction theorem in the outer composition; then the outer register-carried
accumulator words must be channels across the two loops. The 64x64->128 product
is established.

---

## 5. Non-regression

### 5.1 Six anchors byte-identical

Re-emitted from `.bench` with the final `target/debug/emit` /
`target/debug/emit_x86`, one capped process at a time:

```
$ sha256sum .bench/xcii118/anchors2_*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206 B
```

Each is `cmp`-identical to `.bench/xcii117/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

### 5.2 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 26 passed; 0 failed; 0 ignored;   (tools_arith_derive)
...
test result: ok. 6 passed; 0 failed; 1 ignored;    (doc tests)
cap.sh: group=... rc=0
```

Aggregate over every test invocation: **1138 passed, 0 failed, 7 ignored**;
rc = 0; no `FAILED` line and no `panicked at`. The ledger test
`axis_a_ledger` ran 7/7, including `accepted_count_matches_the_verdict_csvs`
(`exactly 253 official_accepted rows`), so the ledger is untouched at **253
accepted**.

### 5.3 Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.96s
cap.sh: group=... rc=0
```

rc = 0, no warning.

### 5.4 Diff

```
$ git diff --stat
 TODO.md                     |   39 +--
 src/tools/arith_derive.rs   | 1002 ++++++++++++++++++++++++++++++++++++++++++++++++------
 src/tools/emit.rs           |   68 ++++-
 tests/tools_arith_derive.rs |  200 ++++++++++---
 4 files changed, 1167 insertions(+), 142 deletions(-)
```

`src/tools/emit.rs` is wired only at the shared `madd` refusal path (it now
reports the inner per-iteration composition); no renderer was added and no
anchor path changed.

---

## 6. What remains

- **T11.21.7 — symbolic inner-loop summation.** The per-iteration recurrence
  composes; summing it over `k` is the remaining mathematical step for `madd`,
  together with carrying the outer accumulator words as channels.
- **T11.21.9 — DSFB-directed equation selection.** The product channels are
  eliminated by the residual/sign structure, but which equations to compose is
  still the decoded chain, not a residual-directed choice.
- **T11.21.8 — x86 `madd` decode.** Still refuses at the trimmed-constant exit
  offset (`ret` at `0x8e`, stated `pc + 0x84`); not attempted here.
- **T11.21.4 — three certificate layers.** The algebraic composition certificate
  replays; the semantic-lifting and inductive layers are not yet separate
  checkable objects.

The ARM and x86 `bignum_madd` rows stay `superseded`. No answer was emitted and
no judge `OK` is claimed.
