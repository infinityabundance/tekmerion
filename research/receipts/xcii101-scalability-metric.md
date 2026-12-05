# XCII.101 — Scalability metric: added emitter lines per newly supported family (T9.2.3)

This receipt records the T9.2.3 metric **for the current tree** (`staging` at
`df23f5a`), derived from the commits that actually introduced each family. Every
figure below comes from `git --no-pager show --numstat <sha>`; the sha is cited
next to the number, and the exact command output is reproduced in §5.

The metric is **added emitter lines per newly supported family**. "Emitter" is
`src/tools/emit.rs`; where a family also added a shared region/shape block in
`src/tools/shape.rs`, that block is reported **separately** so the shared surface
is not hidden inside the per-family emitter delta.

## 1. Table

| Family | Cycle | Commit (sha) | `emit.rs` added | `emit.rs` removed | `emit.rs` net | Other source introduced |
|---|---|---:|---:|---:|---:|---|
| ARM addition | XCII.85 | `2518f2786747fd5a51f95562947b1a4a2fc2e1cb` | **742** | 0 | +742 | — |
| ARM subtraction | XCII.88 | `7ce5f703ba968a36e66c35c454138766b1045453` | **212** | 206 | +6 | `derive.rs` +110; `proof_ir.rs` +77 / −5 |
| x86 addition | XCII.95 | `58ed4fae32bb74e570a10a2b8b48a2de056955e1` | **692** | 0 | +692 | — |
| x86 subtraction | XCII.97 | `e75efc0145b9835a3909bf189ca01414dc5a2749` | **904** | 152 | +752 | `single_limb_check.ml` +27 (two lemmas); `derive.rs` +5 / −4; `proof_ir.rs` +33 / −14 |
| Windows add+sub | XCII.99 | `dd566ab3f497d0d38535d7fea4f217dcc9933cba` | **85** | 14 | +71 | **`shape.rs` +380** (shared region block); `tests/` +179 |

"emit.rs added" is the raw insertion count from `--numstat`, not the net. The
net is shown because the subtraction families also deleted code: the ARM-sub
close was a **refactor** of the addition renderer (`212` in, `206` out, net +6),
and x86-sub rewrote `152` lines of the generic adapter.

For Windows the per-family cost is **`emit.rs` +85 (net +71) plus the shared
`shape.rs` block +380**; the two are not the same kind of growth. The `emit.rs`
delta is small because the add/sub emit path was reused; the 380-line `shape.rs`
block is new shared surface (verification-region declarations) that every later
architecture also pays into.

### Correction (5 December 2026) — T11.8.2

The figure `2.2×` in §2 is an arithmetic error: `904 / 742 = 1.218…`, i.e.
**≈1.22×** the 742-line ARM addition, not 2.2×. The §1 table is unchanged.
Ratios of each family's `emit.rs` added-lines figure to the ARM-addition
baseline (742), recomputed from the same `--numstat` values reproduced in §5:

| Family | `emit.rs` added | ÷ 742 |
|---|---:|---:|
| ARM addition | 742 | 1.00× |
| ARM subtraction | 212 | 0.29× |
| x86 addition | 692 | 0.93× |
| x86 subtraction | 904 | **1.22×** |
| Windows add+sub (emit only) | 85 | 0.11× |
| Windows add+sub (emit + shared `shape.rs`) | 465 | 0.63× |

Other ratios: x86-sub ÷ ARM-sub low = `904 / 212 = 4.26×` (the `4.3×` in §2
rounds correctly); x86-sub net (`+752`) ÷ ARM-add net (`+742`) = `1.01×`. The
direction of §2 is unaffected — the raw added-line count still rises after the
ARM-sub dip — but the x86-sub figure is 1.22× the ARM-add baseline, not 2.2×.

## 2. Is the number falling?

**No. It is rising, not falling.**

- The low point was the **ARM subtraction** family: `212` added lines (net +6),
  about `0.29×` the ARM-addition `742`. That was the only cycle where a new family
  reused an existing renderer and the raw insertion count fell.
- After that the number went **up**, not down: x86 addition `692`, x86
  subtraction `904`. The x86-sub cycle is the **high point** — `4.3×` the ARM-sub
  low, `≈1.22×` the ARM-add figure (`904/742`; the earlier `2.2×` was an
  arithmetic error — see the correction note in §1).
- Windows add+sub did not continue the fall either: it added `85` emitter lines
  **and** a `380`-line shared `shape.rs` block, i.e. it grew the shared surface
  rather than shrinking the per-family delta.

So across the five families the sequence of raw added emitter lines is
**742 → 212 → 692 → 904 → 85(+380 shared)**. The single dip at ARM-sub is not a
trend; it is the one case where the architecture did not need its own carry model.

## 3. The one structural reason

The x86 flag/carry model differs from ARM's, so the ARM arithmetic-close block
could not be reused.

- ARM `SBCS` produces the borrow directly as an inverted boolean carry; the
  existing single-limb and `CarryEncoding` machinery (XCII.84) already described
  that, so ARM subtraction reused the addition renderer (`212` in, `206` out).
- x86 `SUB`/`SBB` carry a separate CF flag and a distinct borrow-mask word; the
  plan-derived mask-carry algebra had to be re-expressed for that flag model. That
  is why x86 addition needed a new generic adapter (`692`) and x86 subtraction a
  plan-derived mask-carry renderer (`904`) instead of a thin delta on the ARM
  block. Windows then needed its own verification-region declarations in the
  shared `shape.rs` (`380`).

The metric is therefore bounded below by the number of **distinct carry/flag
models**, not by the number of instructions: until the flag model itself is
parameterised, each new architecture pays for a new renderer.

## 4. What T9.2 must extract to make it fall

For the number to fall, T9.2 must extract the architecture-independent part of a
close so a new family supplies only a thin adapter, not a renderer:

1. **A single plan-derived mask-carry shape** over an abstract flag model
   (`carry : bool`, `borrow : bool`, mask word vs inverted carry), so ARM and x86
   become two instances of one shape rather than two renderers.
2. **Operand-availability and cross-limb invariant lowering** lifted out of
   `emit.rs` into shared shape code, so `emit.rs` receives an already-lowered plan
   and its per-family delta approaches the ARM-sub floor.
3. **Region/shape declarations as data**, so a new architecture contributes a
   declaration table rather than a `380`-line `shape.rs` block.

Success criterion (unchanged from T9.2.3): added emitter lines per newly
supported family must fall while coverage rises. On the current tree it does
not; this receipt records that fact rather than a reframed null.

## 5. Derivation (verbatim command output)

```
$ for s in 2518f27 7ce5f70 58ed4fa e75efc0 dd566ab; do \
    git --no-pager show --numstat --format="%H %s" $s; done
```

```
===== 2518f27 =====
2518f2786747fd5a51f95562947b1a4a2fc2e1cb XCII.85: close arm.bignum_add (OK); fix the three XCII.84 obstructions

14	7	TODO.md
286	0	research/receipts/xcii85-add-close.md
742	0	src/tools/emit.rs
===== 7ce5f70 =====
7ce5f703ba968a36e66c35c454138766b1045453 XCII.88: close arm.bignum_sub through the shared arithmetic close (OK)

9	0	CHANGELOG.md
18	3	TODO.md
223	0	research/receipts/xcii88-arm-sub-close.md
110	0	src/tools/derive.rs
212	206	src/tools/emit.rs
77	5	src/tools/proof_ir.rs
===== 58ed4fa =====
58ed4fae32bb74e570a10a2b8b48a2de056955e1 XCII.95: x86 generic addition close via plan-derived adapter (T9.3.1 partial; sub open)

15	0	CHANGELOG.md
8	1	TODO.md
225	0	research/receipts/xcii95-x86-arith-close.md
692	0	src/tools/emit.rs
===== e75efc0 =====
e75efc0145b9835a3909bf189ca01414dc5a2749 XCII.97: close x86.bignum_sub via plan-derived mask-carry renderer (T9.3.1 partial; T10.1.6)

20	0	CHANGELOG.md
24	3	TODO.md
282	0	research/receipts/xcii97-x86-sub-close.md
5	4	src/tools/derive.rs
904	152	src/tools/emit.rs
33	14	src/tools/proof_ir.rs
27	0	tools/single_limb_check.ml
===== dd566ab =====
dd566ab3f497d0d38535d7fea4f217dcc9933cba XCII.99: declare Windows x64 verification regions; close Windows add/sub (T9.3.2)

20	0	CHANGELOG.md
17	1	TODO.md
291	0	research/receipts/xcii99-windows-regions.md
85	14	src/tools/emit.rs
380	0	src/tools/shape.rs
179	0	tests/xcii99_windows_region.rs
```

## 6. Where this must be reported

`T10.10.3` requires the metric to be recorded **in the same receipt as every new
close**. There is no close-receipt template file under `research/` on this tree
(searched with `find research -iname '*template*'`), so this note stands in its
place: **every future close receipt must carry the added-emitter-lines-per-family
figure, citing the commit sha and separating any shared `shape.rs` block from the
`emit.rs` delta.**
