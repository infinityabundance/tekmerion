# LXVII — the sharing fast path was unsound under binders. Reproduced, fixed, re-measured.

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `e12cc44` + this change. Only `src/tools/proof_object.rs` is touched.
- **Severity:** critical. `alpha_eq` decides `TRANS`, `EQ_MP`, hypothesis removal, root statement
  validation and the type-extension witness comparison fixed in LXV. A wrong `true` there is a logical
  unsoundness, not a performance regression.

## 1. The reviewer was right, and it reproduces

I added the reviewer's test exactly as supplied and ran it on `e12cc44` **before** changing anything:

```
test tools::proof_object::tests::alpha_eq_shared_body_respects_binders ... FAILED
panicked at src/tools/proof_object.rs:4109:
lambda x. x is not alpha-equal to lambda y. x
```

The counterexample is real. `orda(env, a, b)` compares **in context**, not standalone: the same `Rc`
node `x` denotes a *bound* occurrence inside `\x. x` and a *free* occurrence inside `\y. x`. With
`env = [(x, y)]` already pushed, the shared body hits `Rc::ptr_eq` and returns `true` before `ordav` can
consult the environment — which would have answered `teq(x, y) = false`. My justification ("alpha-equality
is reflexive") was only true for closed terms; the relation implemented here is
"equal modulo the *same* binding interpretation", which node identity does not give.

## 2. The fix

The fast path is now conditioned on the environment:

```rust
fn orda(env, ndiff, a, b) -> bool {
    if *ndiff == 0 && Rc::ptr_eq(a, b) { return true; }
    ...
}
```

`ndiff` counts the in-scope binder pairs `(t1, t2)` that are **not** `teq`-equal. It is incremented when a
differing binder is pushed and decremented when it is popped.

**Soundness, in one line each.** If every pair satisfies `teq(t1, t2)`, then for any variable `v`,
`teq(v, t1) ⟺ teq(v, t2)`, so `ordav`'s first-matching-pair branch and its mismatched-binder branch can
never disagree; it therefore returns `true` at the first matching pair, or falls through to `teq(v, v)`.
The body induction carries the same property to every subterm (`Comb` by induction; `Abs` pushes a pair
that is identical when the two abstraction nodes are the same). Hence `orda(env, n, n) = true` whenever
`ndiff == 0`, and replacing that walk by `true` changes nothing. When `ndiff > 0` the shortcut is skipped
entirely and the original walk runs unchanged. The two implementations agree on every input.

Why not the reviewer's conservative `env.is_empty()`: it is sound but strictly weaker. `ndiff == 0` is a
*provable generalisation* — comparison under a binder that both sides name identically is still
environment-safe — so it keeps the pruning inside quantifiers, which is where the shared subterms are.
The measurement below shows the stricter condition costs about 1 %.

## 3. Tests (four, two new)

| test | covers |
|---|---|
| `alpha_eq_shared_body_respects_binders` | the reviewer's case: `\x.x` vs `\y.x` unequal both ways; `\x.x` ≡ `\y.y` |
| `alpha_eq_shared_body_under_partly_differing_binders` | (1) differing outer binder + identical inner binder + shared body → **equal**; (2) differing outer binder that *captures* the shared body → **unequal** both ways; (3) shared **closed** subterm under differing binders → **equal** |
| `alpha_eq_follows_innermost_shadowing` | pre-existing shadowing case (`XXI.B7`) |
| `alpha_eq_shared_and_rebuilt_are_both_equal` | pointer-shared and separately rebuilt equal terms; different constants rejected |

`cargo test --offline`: **487 passed, 0 failed**. `cargo clippy --offline --all-targets -- -D warnings`:
clean.

## 4. The benchmark, re-established after the correction

`.bench/kf01c/import/neg-from-trace.hlpo`, 869,725 reachable nodes, zero imports,
`--replay frontier --budget 50000000`. Five runs after the fix:

| run | wall | peak RSS |
|---|---:|---:|
| 1 | 670 ms | 141,332 KiB |
| 2 | 676 ms | 141,488 KiB |
| 3 | 673 ms | 141,488 KiB |
| 4 | 672 ms | 141,504 KiB |
| 5 | 673 ms | 141,220 KiB |
| **median** | **673 ms** | **141,488 KiB** |

All five print `VALIDATED` with `"statement_digest":"e4d125f1…"`, `"node_count":869725`, `"imports":0`,
`"peak_live_nodes":3343`.

| comparison | value |
|---|---:|
| pre-optimisation (LXVI) | 1,343 ms |
| **corrected** | **673 ms** → **2.00×** |
| unsound version (`e12cc44`) | 667 ms |
| **cost of the soundness condition** | **+0.90 %** (6 ms) |
| vs HOLTrace C 292 ms | **2.305×** behind |

The 2× survives because, on this derivation, alpha-equality rarely descends under binders whose names
differ between the two sides; the shortcut still fires everywhere else.

Other objects, corrected binary:

| object | pre-optimisation | corrected | speed-up |
|---|---:|---:|---:|
| sub (KF.00) | 257 ms | **223 ms** | 1.15× |
| neg (KF.00) | 218 ms | **188 ms** | 1.16× |
| add (KF.00b answer) | 313 ms | **271 ms** | 1.16× |
| add (KF.00b plain) | 305 ms | **267 ms** | 1.14× |

All still `VALIDATED`.

## 5. What this does not fix

- It fixes **one** identified unsoundness. It is not evidence that `alpha_eq` is now correct in general —
  the reviewer's broader point stands, and the response has to be systematic, not anecdotal:
  differential testing against an independent de Bruijn implementation and against HOL Light's own
  `alphaorder`, over generated terms with nested binders, shadowing, shared open subterms and
  free-versus-bound distinctions. That is queued as the next task.
- The profile (LXVI §1) predates the correction and was taken on a musl build; it should be re-taken
  before choosing the next optimisation, as the reviewer notes.
- The memory gap (3.05×) is untouched.

## 6. Process note

The optimisation in LXVI was shipped with a comment asserting a property that was false in context, and
with a test that only exercised binder-free terms. The test suite passed because the suite asked the
wrong question. The counterexample came from an external reviewer reading the code, not from the
project's own tests — that is a gap in process, not only in code, and the differential suite is the fix
for it.
