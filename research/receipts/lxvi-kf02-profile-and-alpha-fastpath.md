# LXVI — KF.02: the profile, and the first 2× (4.60× deficit → 2.28×)

> **Append-only correction (2026-11-29, LXVII).** The `Rc::ptr_eq` fast path described below was
> **unsound under binders** and is superseded. Reviewer counterexample: `\x. x` vs `\y. x` share the
> variable node but are not alpha-equal, one binding it and the other leaving it free; the unconditional
> shortcut returned `true`. Fixed in LXVII by conditioning the shortcut on a counter of in-scope binder
> pairs that differ (`ndiff == 0`). Re-measured after the fix: **673 ms** (median of five), i.e. the
> sound condition costs **+0.90 %** and the **2.00×** survives; gap to HOLTrace is **2.305×**. The
> performance conclusion below stands; the soundness claim in §2 does **not**, and is withdrawn.

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `318156d` + this change. Profile artefacts under `.bench/kf02/` (git-ignored);
  the only tracked change is `src/tools/proof_object.rs`.
- **Result:** on the fixed identical-derivation workload, replay falls **1,343 ms → 667 ms (2.01×)** and
  the gap to HOLTrace's C reader falls **4.60× → 2.28×**, from a five-line, provably decision-preserving
  change. Peak RSS is unchanged (141.4 MB), so the memory deficit (3.05×) is untouched.

## 1. Where the 4.6× went (callgrind, 33.65 G instructions)

`perf` is unavailable here (`perf_event_paranoid=2`), and this host's glibc 2.44 is compiled with
unconditional AVX-512, so neither Valgrind nor QEMU can run the shipped binary at all. The profile is
therefore from a **musl-static build of the same crate**; the shipped glibc binary's own numbers are
reported separately and unchanged. Musl's byte-wise `memcmp` and allocator inflate the absolute figures,
so the *shares* are used for attribution and the *counts* for the argument.

Self-cost buckets (callgrind, sums to 100 %):

| bucket | share | notes |
|---|---:|---|
| `alpha_eq` (`orda` + its inlined pieces) | **31.07 %** | 10.45 G instructions |
| allocator (malloc/free/alloc/dealloc) | **26.74 %** | 30.25 M allocations for a 20 MB object |
| `memcmp` + `bcmp` | **21.53 %** | **88.06 %** of the calls come from `alpha_eq` |
| clone (`String`, `Vec<Type>`, `Rc`) | 3.86 % | `fun_ty` is the main producer |
| `sha2` | 3.85 % | the root/statement digests — necessary |
| derived `Term`/`Type` equality | 3.12 % | |
| drop glue | 2.61 % | |
| hashing | 1.60 % | the frontier `HashMap` |
| substitution | 1.21 % | |
| `type_of`/`mk_eq`/`fun_ty` self | 0.80 % | but `type_of` is 9.10 % inclusive |

Load-bearing counts, per reachable node (869,725 nodes):

| quantity | per run | per node |
|---|---:|---:|
| `alpha_eq` top-level calls | 924,246 | 1.063 |
| **`alpha_eq` node visits** | **364,428,123** | **419.0** |
| `type_of` calls | 1,968,991 | 2.264 |
| `vsubst` calls | 5,703,866 | 6.558 |
| `Term::eq` (derived structural) | 35,206,524 | 40.48 |
| `memcmp` calls | 188,562,268 | 216.8 |
| allocations | 30,250,793 | 34.78 |
| bytes allocated (cumulative) | 1,111,003,283 | 1,277 B |

**The dominant cost is alpha-equality as a full structural walk, and the string comparisons it drives.**
Together ~50 % of the run is term/type equality. Encoding, I/O and SHA-256 are not the problem: the
`Interner` is not on the validation path at all (0 calls), and `sha2` is 3.85 % of which most is the
single root digest.

For reference, HOLTrace's C reader on the same 872,821 records: **4,641,530,406 instructions**, i.e.
**5,318 per record** against Tekmerion's **38,687** — a **7.27×** instruction ratio. Under a common libc
the wall ratio is 6.26× (1.878 s vs 0.300 s), which is consistent with the instruction ratio; the
published 4.60× is the glibc-vs-glibc figure and is the one that matters for the comparison of record.

## 2. The change

`alpha_eq::orda` recursed into `Comb`/`Abs` with no sharing test, even though the object's terms are an
interned `Rc` table with heavy subterm sharing. Two additions:

```rust
fn orda(env, a, b) -> bool {
    if Rc::ptr_eq(a, b) { return true; }          // short-circuit, decision unchanged
    ...
}
fn ty_eq(a: &Ty, b: &Ty) -> bool { Rc::ptr_eq(a, b) || a == b }   // used for Const/Abs types
```

**Why this is sound.** Alpha-equality is reflexive: two references to the same term object denote the
same term, so they are alpha-equal. The branch is a pure short-circuit — for distinct nodes the existing
structural walk runs unchanged, so the predicate is identical to the unoptimised version on every input.
It cannot make two different terms compare equal, and it cannot make an equal pair compare unequal. The
`ty_eq` fast path is the same argument on `Type`.

No check is removed, weakened or reordered. The digest, axiom, import, type-extension-witness, hypothesis
and root checks are untouched.

## 3. Measurement

Fixed workload: `.bench/kf01c/import/neg-from-trace.hlpo`, 869,725 reachable nodes, zero imports,
`--replay frontier --budget 50000000`.

| | before | after |
|---|---:|---:|
| run 1 | 1,343 ms | 667 ms |
| run 2 | 1,369 ms | 657 ms |
| run 3 | 1,343 ms | 669 ms |
| **median** | **1,343 ms** | **667 ms** |
| peak RSS | 141,364 KiB | 141,372 KiB |
| peak live nodes | 3,343 | 3,343 |
| **speed-up** | — | **2.01×** |
| **vs HOLTrace 292 ms** | **4.60× behind** | **2.28× behind** |
| records/second | 647,600 | **1,303,785** |

All three accept: `VALIDATED … "statement_digest":"e4d125f1…","node_count":869725,"imports":0`.
A fourth confirmation run gave 679 ms with the same digest.

### The other objects, before → after (same binary change)

| object | before | after | speed-up |
|---|---:|---:|---:|
| sub (KF.00) | 257 ms | **231 ms** | 1.11× |
| neg (KF.00) | 218 ms | **197 ms** | 1.11× |
| add (KF.00b answer) | 313 ms | **278 ms** | 1.13× |
| add (KF.00b plain) | 305 ms | **280 ms** | 1.09× |

Honest reading: the benefit is concentrated on the **converted `.50`** object (2.01×) and modest
elsewhere (~1.1×). That is itself informative — the `.50`-derived derivation shares fewer subterms at
replay time, so alpha-equality was doing more work there. It also means the 292 ms target should not be
extrapolated from the 2.01×: the comparison of record is the converted object, and that is the one that
improved most.

## 4. Regression test

`alpha_eq_shared_and_rebuilt_are_both_equal` builds a 64-deep term, compares it with a pointer-shared
clone (fast path) and with a separately rebuilt structurally identical term (structural path), in both
directions, and confirms a different constant is still rejected. 485 tests pass; clippy clean.

## 5. What the profile says to do next, in order of measured cost

1. **`type_of` recomputation and type rebuilds** (9.10 % inclusive; `fun_ty` alone 8.38 %, 885,570 calls):
   `type_of` re-walks the term spine on every call and `fun_ty` deep-clones both `Type`s, driving
   12.85 M `String::clone` and 11.3 M `Vec<Type>::clone`. Memoising the type on each immutable term node,
   or sharing `Rc<Type>` inside `Type::App`, addresses most of the allocator/clone/drop ~33 % bucket.
2. **Frontier bookkeeping** (1.60 % hashing, plus `Thm` clones and a 3.5 MB `remaining.clone()` per run):
   a slab indexed by node id, borrowing parents instead of cloning them.
3. **Canonical typed arenas** (the structural fix): if terms are canonicalised at the object boundary,
   id-equality becomes *sufficient* for the common case, and alpha-equality is only needed where terms are
   rebuilt. That is the route to parity and beyond — but note it is only sound **in addition to** the
   structural test, never as a replacement, unless the representation guarantees canonical ids.
4. The remaining memory gap is 3.05×; nothing in this receipt addresses it. `--replay retained` measured
   1,552 ms / 794 MB vs frontier 1,343 ms / 141 MB *before* this change, so frontier retention is already
   buying 5.6× memory at a 16 % time cost.

## 6. Limits

- One theorem, one family, in-sample; the profile is one object.
- Instruction counts are from musl builds; glibc's SIMD `memcmp` and allocator change the shares, so the
  *ordering* of the buckets is trustworthy and the percentages are not directly transferable.
- The 2.01× is measured, but it is one optimisation on one workload; no claim is made that the remaining
  2.28× is reachable by further micro-optimisation alone.
