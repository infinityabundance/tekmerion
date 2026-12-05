# XCII.139 — a shared emitter for memory-summed positional relations, and the `madd` close (T11.26.1 / T11.7.1)

**Task.** XCII.138 left the `madd` close refusing because there was no shared HOL
emitter for a *memory-summed positional relation*. This receipt builds that
emitter as a typed, general renderer, wires the `madd` route through it, and
attempts the close. **The relation and its obligations now render from typed
terms; the close still refuses at the kernel instantiation** because the shared
path has no kernel step for the inner accumulator recursion or the terminal
`nsum`/`lowdigits` bridge. No judge `OK` is claimed.

---

## 1. Environment

`free -g` before the work (AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          51           0          38          89
Swap:            125          31          94
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          51           0          39          89
Swap:            125          31          94
```

Cap = `min(12 G, available/3) = min(12 G, 29 G) = 12 G`. Every build/test/clippy
and every `emit`/anchor run went through `tools/cap.sh`, one process at a time:
8 G for cargo build/test/clippy, 4 G for `emit`/anchors. No cap was raised
mid-run; no proof build ran; no network.

Disk (≥ 3 GB required):

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

---

## 2. The emitter (requirement 2)

New module `src/tools/arith_derive/positional.rs`:

- **`PositionalSum`** — one weighted positional summand `Σ_t B^t · body` with a
  signed coefficient.  `body` is a typed `ValueTerm` (a `MemoryElement` word or
  an inner `PartialSum`), `exponent` is the binder (`x9` for the `madd` outer
  loop), `bound` is the extent (`P`), and `coefficient` must be a monomial
  `±B^k`.  `PositionalSum::new` refuses anything else.
- **`CarriedEndpoint`** — the typed carried term `B^p · V`, where `V` is a
  polynomial in the decoded words (`x6@P + B·x7@P` for `madd`).  It records the
  promoted top word when the two-loop shape identifies it.
- **`EntryBoundary`** — the pre-loop words (`x6@0`, `x7@0`), omitted from the
  normal form only when the decoded preamble zeroes them.
- **`PositionalRelation`** — the typed relation plus the loop data (outer/inner
  `LoopBound`, the typed transition, the inner summary, the destination name).
  `from_outer` recovers it from `OuterComposition`: destination/source from the
  transition's `MemoryElement`s, the contribution from the inner summary's
  `PartialSum`, the carried endpoint from `propagated_carry()`, the entry from
  the weighted relation's `@0` words.
- **`render_positional_relation(rel) -> String`** — the single renderer.  It
  emits four sections from the typed relation:

  ```
  invariant:    Σ_t B^t·z'[t] + B^p·V_{p-1} = Σ_t B^t·z[t] + Σ_{i,j} x_i·y_j·B^{i+j}
  induction:    the inner summary, the per-pass step, and the preservation obligation
  exit:         P(P) ⇒ bignum_from_memory(z,P) = lowdigits(…,P), plus the terminal carry
  tactic:       the setup-supported schedule (ENSURES_WHILE_*, ARM_ACCSIM_TAC, NSUM/LOWDIGITS)
  ```

  The invariant is rendered by grouping the typed sums by their coefficient's
  sign (left/right), not by a fixed string.  `positional_relation_renders_from_typed_terms`
  mutates a typed summand and observes the text change.

`from_outer` and `entry_words_zeroed` are used by the `VarArith::Madd` arm of
`src/tools/emit.rs`; the change there is 37 insertions / 12 deletions confined
to that arm (no reformatting of the file).

### 2.1 What is general, and what is special-cased

**General** (reusable by `cmul`, `sqr`, schoolbook `mul`, `montmul`):

- the role classification (destination / source / contribution / carried /
  entry) from the typed `ValueTerm`s;
- the monomial weight extraction and the `±B^k` validation;
- the normal form of the invariant;
- the induction schema (inner summary + per-pass step ⇒ preservation);
- the boundary exit and the setup-supported tactic schedule.

A single-loop product is the same shape with one destination sum, one source sum
and contribution sums; a single-word carry is a `CarriedEndpoint` with one word,
and no endpoint is fine.

**Special-cased to the two-loop shape:**

- the carried endpoint is only *identified* when the outer composition exposes
  the promoted pair `V = low + B·high` with the inner top word promoted into the
  high word (`OuterComposition::propagated_carry()`).  Without it the emitter
  renders the `WeightedBoundary` terms it has and reports no promotion.
- the inner partial-range constructor (`ENSURES_WHILE_PAUP_TAC` vs
  `PADOWN_TAC`) is selected by the decoded start/stop of the inner index, not by
  the counter direction alone; the emitter names both variants and leaves the
  choice to the plan rather than guessing.
- the diagonal extent `N_k = min(k+1,m) − max(0,k+1−n)` remains a range fact from
  `range.rs`; it is not a rendering concern.

---

## 3. The attempted close (requirement 3)

Problem materialised locally (no network):

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii139/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
```

Emit attempt (capped):

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii139/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
REFUSED at close: ...
emit rc=1        answer.txt ABSENT
```

The emitter section of the refusal is:

```
invariant:
  2 EXP (64 * P) * (2 EXP 64*x7@P + x6@P) + seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]') P = seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]) P + seq_sum (\x9. 2 EXP (64 * x9) * seq_sum (\k. (x11 k * x12 k)) N) P
induction:
  inner summary: x6@N + 2 EXP 64*x7@N + 2 EXP 64^2*x8@N = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + seq_sum (\k. (x11 k * x12 k)) N
  per-pass step: 2 EXP 64*x6@1 + 2 EXP 64^2*x7@1 + x1[x9]' = x6@0 + 2 EXP 64*x7@0 + x1[x9] + seq_sum (\k. (x11 k * x12 k)) N
  obligation: (!k. P k /\ <per-pass step at k, under the inner summary> ==> P (k + 1)), counter x9 advancing up to P
exit:
  P(P) ==>
    bignum_from_memory(z,P) = lowdigits(seq_sum (\x9. 2 EXP (64 * x9) * x1[x9]) P + seq_sum (\x9. 2 EXP (64 * x9) * seq_sum (\k. (x11 k * x12 k)) N) P,P)
    terminal carry: 2 EXP (64 * P) * (2 EXP 64*x7@P + x6@P)
    promoted top word: x8 becomes the high word of the carried pair
tactic:
  ENSURES_WHILE_UP_TAC `P:num` <head> <test> <invariant>
  ENSURES_WHILE_P{AUP|ADOWN}_TAC <start> <stop> <head> <test> <inner invariant>
  ARM_ACCSIM_TAC / ARM_ACCSTEPS_TAC <exec> (<accumulate set>)
  terminal bridge: NSUM_CLAUSES, LOWDIGITS_CLAUSES, BIGDIGITSUM_WORKS
```

### 3.1 The exact failing goal / missing lemma

The relation is now the target normal form and the carried top word is covered.
The close still refuses because the shared path cannot turn the rendered
obligations into a kernel proof.  Concretely, two obligations have no emitted
kernel step:

1. **The inner accumulator recursion.**  The inner loop must be discharged by
   `ENSURES_WHILE_P*_TAC` over the decoded diagonal extent
   `N_k = min(k+1,m) − max(0,k+1−n)`, with the `ARM_ACCSIM_TAC` /
   `ARM_ACCSTEPS_TAC` accumulator relations for the `adds/adcs/adc` and
   `mul/umulh` chain.  The shared emitter renders the schedule and the invariant
   but not the inner body.
2. **The terminal `nsum`/`lowdigits` bridge.**  The exit goal is

   ```
   bignum_from_memory(z,val p) = lowdigits (a*b + c) (val p)
   ```

   and the kernel step that closes it is the pair

   - `BIGDIGITSUM_WORKS` — `a = Σ_{i<m} bigdigit a i · B^i` (and the same for
     `b`), and
   - `NSUM_NSUM_PRODUCT` — `Σ_{i<m,j<n} B^{i+j}·bigdigit a i ·bigdigit b j = a*b`,

   together with `NSUM_SUPERSET` (extending the `i+j < p` diagonal set to the
   full product under `m+n ≤ p`) and the `lowdigits` rewrite of the original
   destination.  These exist in the HOL Light library
   (`database.ml`/`thecops.ml`) but the shared emitter has no typed binding that
   instantiates them against the composed relation.

The corrected carried-window is still replayed in the same refusal: `A < B^3`
replays `Proved` with residue `3138550867693340381917894711603833208041954350195162480640`
= `(B³−B)/2`, and the propagated carry is `V_k = 2 EXP 64*x7 + x6`.  The blocker
is **proof plumbing, not the mathematics**.

Because `answer.txt` is absent, `combine-answer-and-setup.py` and
`run-answers.sh` were deliberately not run: there is no answer to combine or
evaluate, and an empty answer would be neither an `OK` nor a `PROFILE`.  Both
`madd` rows stay `superseded` (T11.7.1); the ledger is untouched at 253.

---

## 4. The four tests (requirement 4)

All in `tests/tools_arith_derive.rs`:

| test | what it pins |
|---|---|
| `the_positional_relation_renders_from_typed_terms` | the invariant equals the typed normal form; mutating a typed `MemoryElement` array (`x1` → `q7`) changes the rendered text, so it is not a template; the induction and exit sections are present |
| `the_relation_covers_the_carried_top_word` | `V = 2 EXP 64*x7@P + x6@P`, `B^P·V` in the invariant, the promoted top word `x8` in the exit |
| `the_general_shape_rejects_a_non_positional_weight` | a coefficient `2` and a coefficient `B + 1` are refused as `NonPositionalWeight`; `B` is accepted |
| `the_emit_path_uses_the_shared_close` | `emit.rs` builds `PositionalRelation::from_outer` and calls `render_positional_relation` inside the `VarArith::Madd` arm; exactly one renderer call; no `BIGNUM_MADD` name and no `fn madd_` proof body |

---

## 5. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | new: `PositionalSum`, `CarriedEndpoint`, `EntryBoundary`, `PositionalRelation`, `PositionalRefusal`, `render_positional_relation`, `entry_words_zeroed` |
| `src/tools/arith_derive/mod.rs` | `mod positional;` and `pub use positional::*;` |
| `src/tools/emit.rs` | the `VarArith::Madd` arm routes through the shared emitter; the refusal names the exact missing kernel step (37 insertions / 12 deletions in that arm) |
| `tests/tools_arith_derive.rs` | the four tests above |

Standing in the tree:

```
$ git diff --numstat src/tools/emit.rs
37      12      src/tools/emit.rs
```

No other part of `emit.rs` changed: the six anchor answers are byte-identical
(§7).

---

## 6. Test and clippy tails

Targeted suite:

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 109 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2087306 rc=0 ...
```

Full suite (103 result lines, `.bench/xcii139/cargo-test.log`):

```
result_lines=103 passed=1237 failed=0 ignored=7
test accepted_count_matches_the_verdict_csvs ... ok
test the_general_shape_rejects_a_non_positional_weight ... ok
test the_emit_path_uses_the_shared_close ... ok
test the_relation_covers_the_carried_top_word ... ok
test the_positional_relation_renders_from_typed_terms ... ok
```

The 1,233 of XCII.138 plus the 4 new tests.  `accepted_count_matches_the_verdict_csvs`
passes, so the ledger is untouched at **253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.42s
cap.sh: group=2091037 rc=0 ...
```

rc = 0, no warning.

---

## 7. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this tree, then all six anchors re-emitted
from `.bench`, one capped process at a time, into `/tmp/anchors139/` (nothing
under `.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors139/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.  The `emit.rs` change is
confined to the `VarArith::Madd` arm; no anchor path reaches it.

---

## 8. What this does **not** prove

- **No kernel proof ran.**  The invariant, induction and exit obligations are
  rendered from typed terms; none was discharged.  No `OK`, no `PROFILE`, no
  answer size, no answer SHA — because there is no answer.
- **The close did not complete.**  The exact gap is §3.1: the inner accumulator
  recursion and the terminal `BIGDIGITSUM_WORKS`/`NSUM_NSUM_PRODUCT` bridge.
- **The transition equations remain decoded, not kernel-certified in this
  receipt.**  Binding the decoded instructions to the HOL primitive semantics is
  T11.25.7.
- **Scope.**  Base `B = 2^64`, `p` a 64-bit word count, equality case
  `m+n ≤ p`.  Nothing is claimed for `m+n > p`.
- **Honest classification.**  The emitter is general for the memory-summed
  positional shape; the promoted-carry identification and the inner partial-range
  choice are the two-loop special cases named in §2.1.
