# LXVIII — P1: differential alpha-equivalence testing, and proof that the suite catches the bug

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `c4c967a` + this change. Only `src/tools/proof_object.rs` changes, additively
  (+1,057 lines, 0 removed, all inside `mod tests`). Scratch under `.bench/p1alpha/` (git-ignored).
- **Why:** `alpha_eq` decides `TRANS`, `EQ_MP`, hypothesis removal, root statement validation and the
  type-extension witness check. The unconditional sharing shortcut was unsound and was caught by an
  external reviewer, **not** by the suite — the suite only asked about binder-free terms. This closes the
  process gap with an independent oracle.

## 1. The oracle is a second implementation, not a wrapper

`oracle_term` canonicalises **one term at a time**: it walks the term with a stack of in-scope binders and
replaces each bound occurrence with a de Bruijn index (distance to the nearest binder with the same name
*and* type); free variables keep `(name, type)`; `Abs` retains only the binder type. Two terms are
alpha-equal iff their canonical forms are structurally equal.

It never keeps a (left, right) pair environment, never walks two terms in lockstep, never calls `teq`, and
never uses `Rc::ptr_eq`. Type comparison is re-implemented (`OracleTy`) rather than reusing `Ty`'s
`PartialEq`. So it cannot inherit the bug it is meant to detect.

## 2. The generated differential

- RNG: xorshift64\*, seed `0x9E3779B97F4A7C15` (sampling RNG `0xD1B54A32D192ED03`). Deterministic.
- Depth ≤ 6; variable pool `x, y, z, w` as **shared pool nodes**, so binder/occurrence collisions are
  literal `Rc` collisions; constants `c, f, g : bool -> bool`, `T, F : bool`, `=`.
- Forms include typed application, general `Comb`, `Abs` over bool variables, deliberate double use of a
  subterm, and `(= a b)`. A `bank` of up to 512 earlier subterms is reused by `Rc` clone, including under
  later and different binders — the shape that broke.
- Corpus: 800 bases × 3 = **2,400 terms**; 1,600 constructed pairs + 800 × 120 = 288,000 random ordered
  pairs = **289,600 comparisons**, each checked forward and reverse → **579,200 `alpha_eq` calls**.
  Expected split 8,432 equal / 281,168 unequal.
- Wall time **31–38 ms**, so it is CI-cheap.

Plus `alpha_eq_oracle_targeted_families`: 23 hand-built pairs (92 assertions) covering shadowing, shared
open subterms captured on one side only, shared closed subterms, binder-type mismatches, and symmetry.

## 3. Mutation check — the suite must be able to fail

Five mutants applied to a **copy** of the crate under `.bench/p1alpha/mutant/`; never the tracked file.

| mutant | change | caught by |
|---|---|---|
| **M1** unconditional pointer fast path | `*ndiff == 0 && Rc::ptr_eq` → `Rc::ptr_eq` | **both** differential tests |
| M2 `Abs` accepted when binder names match | `if n1 == n2 { return true }` | **both** |
| M3 binder environment walked outermost-first | `env.iter().rev()` → `env.iter()` | targeted only; **generated corpus misses it** |
| M4 binder type guard dropped | `ty_eq(ty1, ty2)` → `ty_eq(ty1, ty1)` | targeted only; **generated corpus misses it** |
| M5 free-variable fallback accepts anything | `teq(x1, x2)` → `true` | **both** |

M1's failing generated case, verbatim:

```
DIFFERENTIAL MISMATCH: generated shared open body
  a = (\x:bool#1. (const f:(fun bool bool)#3 <#1>)#2)#0
  b = (\y:bool#1. (const f:(fun bool bool)#3 x:bool#4)#2)#0
  alpha_eq = true
  oracle = false
  direction = forward
```

`<#1>` is the same `Rc` as the binder `#1`: the terms are `\x. f x` and `\y. f x` **sharing the body
node** — exactly the reported bug.

**Orchestrator re-ran M1 independently:** reapplying the sed to the scratch copy and running
`alpha_eq_oracle_generated_corpus` gives `test result: FAILED`, `cap.sh rc=101`, with the same
`oracle = false / alpha_eq = true` mismatch. The suite detects the real bug.

**Stated plainly, not papered over:** M3 and M4 escape the *generated* component and are caught only by
the targeted table. M4 is outside the generator's scope by construction (binders are `bool`-typed only).
M3 is in scope, but random pairs rarely land on an alpha-equal shadowed pair — which is precisely why the
targeted shadowing family exists. Neither escapes the suite.

## 4. Differential against HOL Light's own `alphaorder`

50 curated pairs, `needs "arm/proofs/base.ml"` under `.bench/hol-light-stamp2`, `rc=0`,
`HOL_TABLE_DONE pairs=50`. Encoding 0 = alpha-equal, 1 = not.

| # | HOL | `alpha_eq` | oracle |
|---|---|---|---|
| 1–27 | — | — | — |
| **28** | `\a.\b.(x = y)` vs `\a.\b.(b = a)` → **1** | **1** | **1** |
| 29–50 | — | — | — |
| **all 50** | **0 disagreements** | | |

The full 50-row table is at `.bench/p1alpha/table_side_by_side.md`; an independent recount over that file
gives `pairs: 50 disagreements: 0`. Pair 28 is worth keeping in mind: equality is a constant and argument
order is syntactic, so HOL reports non-equality — the Rust table stores HOL's verdict rather than a
"logically symmetric" guess.

## 5. State

- `cargo test --offline`: **490 passed, 0 failed** across 56 suites (was 487; three tests added).
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- Additive diff only: `1057 0 src/tools/proof_object.rs`.

## 6. Limits

- The generator uses `bool`-typed abstractions only. Multi-sorted binder behaviour is covered by the
  targeted table and the 50 HOL Light pairs, not by the 289,600 random comparisons.
- The random corpus produces ~2.9 % equal pairs; the targeted families carry the burden for the
  alpha-equal-but-shadowed cases (see M3).
- The HOL Light table is a fixed 50-pair set, run once. It is a reference check, not a proof.
- `alpha_eq` is still a hand-written function with a proof-by-comment for its fast path. The reviewer's
  suggestion to treat it as a foundational component with a refinement proof remains open (P8).
