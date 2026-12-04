# XCII.75 — Level-3 residual loop: no complete initial proof (T7.18), executable typed refinement (T7.19), measured residual (T7.20), strict adjudication (T7.24)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `d323c84`
  (`git --no-pager log --oneline -1` at start:
  `d323c84 (HEAD -> staging, origin/staging) XCII.74: withdraw the audit's unsound expansion argument; harden S3 equivalence, full-environment freeze, full-corpus S1`).
  Verified unchanged before work.
- **Resources.** `free -g` before the work: total 125, **available 13 GB**
  (project volume 178 G free). Per this cycle's brief the cap is
  `C = min(12G, available/3)` = **4 G**. Every build, test, gate, kernel attempt
  and non-regression sweep ran through `tools/cap.sh --timeout <s> 4G --`, one at
  a time. The full `cargo test` **compilation** (`opt-level=1`, `debuginfo=2`) did
  not fit the 4 G address-space cap: `rustc-LLVM ERROR: out of memory` at ~2.4 G
  RSS. The gate was then built with `CARGO_PROFILE_TEST_DEBUG=0
  CARGO_PROFILE_DEV_DEBUG=0` (a test-artefact build setting, not a source change);
  it passed. The 4 G cap was not raised.
- **Result (honest).**
  - **T7.24 implemented.** Acceptance requires a successful capture-process exit
    **and** an explicit `===VERDICT=== status=checked theorem=<name>` line. The
    prose fallback (`No subgoals`) is gone from the claim-bearing path. The
    verdict is a private-field type; a diagnostic is a distinct type with no
    conversion. Tests pass (4 rejection/acceptance cases + type separation).
    Verified on a real close: the full `arm.bignum_iszero` answer printed
    `===VERDICT=== status=checked theorem=BIGNUM_ISZERO_CORRECT`.
  - **T7.19 implemented.** `refine_from_typed_residual` now returns
    `TypedRefinement` (`Candidate` | `Refusal`), not `Option`; every one of the
    ten `ResidualKind` variants is handled (eight yield a candidate, `Semantic`
    and `Unsupported` yield a typed reason). The live loop selects the next
    conjunct through `select_typed_conjunct`, which admits only the conjunct
    names the typed refinement chose; the lexical score only breaks ties.
  - **T7.20 implemented.** The trajectory measure is read out of each captured
    goal on a fixed basis (`poly-discrepancy`, `range-unresolved`,
    `conservation-boundary`, `inductive-obligation`, `unaccounted-dependency`,
    `uncovered-exit`, `memory-obligation`, `relational-mismatch`,
    `specification-merge`, `unsupported`). It no longer counts disabled known
    conjuncts. The shuffled control was rewritten as a search over shuffled
    residual **information** (`shuffled_search_control`); on the `arm.bignum_add`
    trajectory it reports **no advantage** (see §4), stated plainly.
  - **T7.18 demonstrated and precisely obstructed.** The loop starts on
    `arm.bignum_add.BIGNUM_ADD_CORRECT` with a candidate built from the decoded
    plan + the statement only (no `full.answer`). Attempt 1 fails and exposes the
    missing memory prefix; the loop adds `highdigits`; attempt 2 exposes the
    missing weighted carry boundary and the loop adds `carry`; attempt 3 exposes
    the three uncovered exit PCs (`0x68`, `0xb8`, `0xdc`) — the multi-exit tail
    postconditions — which the emitter cannot render. **No answer hash exists;
    the proof is not closed and nothing was routed to the evaluator.**
  - **Non-regression:** 249 accepted rows, `MATCH=243`, `MISMATCH=4` (the four
    p25519 identities, each `got` = its XCII.25 `answer_sha256_previous`),
    `EMIT_FAILED=2` (`madd` ×2). The four shift answers are byte-identical.

## 1. T7.24 — strict adjudication

New `src/tools/verdict.rs`. The only producer of a verdict is

```rust
pub fn adjudicate(exit_code: Option<i32>, exit_success: bool, transcript: &str)
    -> Result<CheckedVerdict, Rejection>
```

`CheckedVerdict` has a private field and no public constructor; `Diagnostic` is a
different type and there is no `From<Diagnostic>` for `CheckedVerdict`. Rejection
is fail-closed on: non-successful exit (`ProcessFailed`), a recorded tactic
exception (`TacticException`), no explicit verdict (`MissingVerdict`), and a
malformed / non-`checked` verdict (`MalformedVerdict`). The `No subgoals` string
is not consulted anywhere on this path.

`tools/residual_capture.sh` now emits, only from the branch where the top goal
stack has no remaining subgoals:

```
===VERDICT=== status=checked theorem=<last dot-component of the task id>
```

and prints the OCaml exception text (diagnostic only) on a tactic exception.

`HolProver::attempt` calls `adjudicate(capture.status.code(),
capture.status.success(), &transcript)`; `Ok` is the *only* close. A run with a
captured residual is a diagnostic failure; anything else fails closed.

Tests (`src/tools/verdict.rs`): prose-only + non-zero exit → rejected; prose-only
+ zero exit → rejected; tactic exception + verdict → rejected; zero exit + explicit
verdict → accepted; malformed verdict → rejected; a `compile_fail` doctest shows a
`Diagnostic` cannot be used as a `CheckedVerdict`.

## 2. T7.19 — executable typed refinement

`src/tools/residual.rs`:

```rust
pub enum TypedRefinement {
    Candidate(Refinement),
    Refusal { kind: &'static str, reason: String },
}
pub fn refine_from_typed_residual(ctx: &ResidualContext, r: &Residual) -> TypedRefinement
```

The exhaustive match (helper `typed_refinement`, so the public function's body
reads no residual text) maps every `ResidualKind`:

| kind | outcome |
|---|---|
| `Algebraic` | `HighDigits` / `SourceFrame` / `CarryWord` |
| `Range` | `Counter` |
| `Conservation` | `CarryWord` |
| `Inductive` | `SourceFrame` / `CarryWord` / `MemoryPrefix` |
| `ControlFlow` | one `Exit(pc)` per uncovered site (or refusal if none) |
| `Memory` | `MemoryPrefix` |
| `Relational` | `MemoryPrefix` |
| `Specification` | `HighDigits` / `MemoryPrefix` |
| `Semantic` | refusal (typed reason) |
| `Unsupported` | refusal (typed reason) |

`Conjunct::canonical_name()` and `Refinement::candidate_names()` give the
executable label (`memory`, `frame`, `counter`, `highdigits`, `carry`, `return`,
`exit`). `select_typed_conjunct(goal, candidates, names, enabled, refinement)`
admits only candidates whose name the typed refinement chose and uses the lexical
score (`shared*2 + missing`) **only** to order those; it returns `None` rather
than choosing an untyped conjunct. The live loop calls this and records the typed
decision.

Tests (all green): two residuals differing only in the typed missing term produce
different `candidate_names()`; with two identical candidate strings (equal lexical
score) the typed decision selects the correct index; all ten `ResidualKind`s
return a candidate or a non-empty typed refusal (8 candidates, 2 refusals).

## 3. T7.20 — the measured residual

`src/tools/closed_loop.rs`: `measure_from_residual`, `merge_residual_terms`,
`RESIDUAL_BASIS`. Each captured goal becomes `ResidualTerms { measure, exact,
provenance }`; a multi-goal residual is merged by summing the absolute category
coefficients. `exact` lists the canonical term strings with coefficients;
`provenance` lists `instr=.. reg=.. limb=..`. The measure does not read the
enabled-conjunct set.

On the `arm.bignum_add` run the trajectory NF is **2 → 2 → 6**. The rise is
honest: adding the boundary term did not improve the total mathematics, it exposed
three new uncovered exit obligations. (The old measure would have shown a
definitional 3 → 2 → 1 decrease.)

### 3.1 The genuine shuffled control

`shuffled_search_control(&measures)` runs the same reduction search twice: the
correct run observes `measure[t]` and attacks its dominant category from the true
workload; the shuffled run observes `measure[(t+1) mod n]` (residual information
from a different point of the trajectory) and still applies the attack to the true
workload. The two trajectories are freshly computed, not a permutation of the
statistic.

Actual output on the `arm.bignum_add` measures:

```
Shuffled-residual search control: residual search: correct final NF=5, shuffled final NF=5; correctly ordered residual information shows no advantage
- correct path: [7, 6, 5]
- shuffled path: [7, 6, 5]
```

**The correct trajectory shows no advantage on this data.** The finding is
reported as-is.

## 4. T7.18 — no complete candidate, the `arm.bignum_add` trajectory

### 4.1 The partial-answer path

`emit --mode partial` (enabled by `TEKMERION_PARTIAL=1`, terms selected by
`TEKMERION_PARTIAL_TERMS`) builds a candidate from the decoded plan and the
parsed statement only:

- the `C_ARGUMENTS` registers (read as 64-bit, because the short-spec parser types
  the length variables as `num`);
- the loop counter register the plan decoded (`X2`, the statement variable `m`);
- the head/test offsets (`0x7c`, `0x94`);
- a frame + counter invariant, optionally extended by `highdigits` (the memory
  prefix **without** the boundary carry) and by `carry` (the `bitval`-weighted
  boundary).

It applies `ENSURES_WHILE_DOWN_TAC` only in the non-zero branch and leaves the
zero-trip branch and every loop obligation as residuals. The omitted obligations
are printed verbatim:

```
PARTIAL_OMITTED form=add terms={"frame"} obligations=[InductiveStep(main); CarryConservation/BorrowConservation; LoopExit(pc+0x68); LoopExit(pc+0xdc); zero-trip] reason=the multi-exit carry-threading discharge is not rendered
```

No complete answer is read or referenced. The loop's initial candidate is
`frame`; refinement adds **new relations**, not withheld conjuncts of a known
invariant.

### 4.2 The run

```
tools/cap.sh --timeout 7000 4G -- target/debug/residual_loop \
  --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm \
  --source x --dest z --count m \
  --conjunct-names frame,highdigits,carry --enable frame \
  --out-dir .bench/xcii75/loop_add --max-iterations 4 --partial
LOOP_RESULT closed=false iterations=3 residual_driven=true trajectory=.bench/xcii75/loop_add/trajectory.md
```

Every attempt is a real HOL Light run through `tools/residual_capture.sh` under
the 4 G cap. No attempt printed `===VERDICT===` (grep count 0 in each
`attempt_*.capture`), so none was accepted.

| attempt | candidate | typed residual (verbatim tag) | outcome / residual |
|---:|---|---|---|
| 1 | `frame` | `specification … obligation=loop-prefix deps=[("highdigits", "Unaccounted")]` | Failed; exit `ensures` with frame-only invariant. Residual NF 2. |
| 2 | `frame,highdigits` | `conservation … obligation=loop-boundary deps=[("carry", "Unaccounted")]` | Failed; prefix present, boundary absent. Residual NF 2. |
| 3 | `frame,highdigits,carry` | `control-flow uncovered=[ExitSite { pc: Some(104) … }, ExitSite { pc: Some(184) … }, ExitSite { pc: Some(220) … }] obligation=loop-exit` | Failed; typed `{"exit"}` is not in the candidate library. Residual NF 6. |

The attempt-1 residual (verbatim, head) is the initialisation obligation over the
original precondition; the attempt-3 goal ends at the disjunction the initial
candidate cannot reach:

```
`ensures arm
 (\s. … read X2 s = word (m - m) …)
 (\s.
      (read PC s = word (pc + 104) \/
       read PC s = word (pc + 184) \/
       read PC s = word (pc + 220)) /\
      bignum_from_memory (word z,p) s = (a + b) MOD 2 EXP (64 * p) /\
      2 EXP (64 * p) * val (read X0 s) + bignum_from_memory (word z,p) s =
      lowdigits a p + lowdigits b p) …`
```

**The exact obstruction:** the three per-exit tail postconditions (PC + 0x68,
+ 0xb8, + 0xdc) across the unequal-length high-limb tails, and the carry threading
between them. The typed refinement names `ControlFlow { uncovered: [3 exits] }`;
the candidate library has no `exit` term, so the loop stops rather than fabricate
one. This is the XCII.67/XCII.69 blocker, now reached *after* two real attempts
and two real refinements instead of before the first attempt.

## 5. Per-task hashes and the four shift answers

| task | hash | before = after |
|---|---|---|
| `arm.bignum_shl_small` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | yes (XCII.69) |
| `x86.bignum_shl_small` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | yes |
| `arm.bignum_shr_small` | `148a9c817a79605241bbeed93f8fdc43d7c760381e9e81377a498d9ffb058c90` | yes |
| `x86.bignum_shr_small` | `44e8c89d7e2f2133b29d93ae887de616c2fd8013b0baa720739981aedc937188` | yes |
| `arm.bignum_add` | — | partial candidate only; no answer |

Re-emitted with the current binary and compared by `sha256sum` to the XCII.69
values; all four equal.

## 6. Token coverage and the four provenance properties

Token coverage (`python3 .bench/xcii42/prov.py`):

| answer | upstream | body tokens | LCS | coverage |
|---|---|---:|---:|---:|
| `arm.bignum_shl_small` (unchanged) | `body_arm_shl.txt` | 1192 | 1162 | **0.9748** |
| `arm.bignum_add` attempt 3 (partial) | `ml_files/arm/bignum_add.ml` | 135 | 89 | **0.6593** |

The add figure compares a 135-token partial tactic against the **whole inlined
reference file** (library text included), so it measures shared *harness* tokens
(`X_GEN_TAC`, `C_ARGUMENTS`, `ENSURES_WHILE_DOWN_TAC`, …), not a copied
mathematical argument. The relation terms (`highdigits`, `bitval`) were generated
from the decoded plan, not read from the reference.

The four provenance properties are the invariants of `src/tools/provenance.rs`,
all exercised by `cargo test`:

1. **Layout invariance** — two line layouts of the same token stream measure
   identically (`two_line_layouts_of_the_same_tokens_measure_identically`).
2. **Wrapper exclusion** — the `try` wrapper is not counted as proof text
   (`the_try_wrapper_is_not_counted_as_proof_text`).
3. **Comment transparency** — HOL comments contribute no tokens
   (`comments_do_not_contribute_tokens`).
4. **String-literal safety** — a comment marker inside a string literal is not a
   comment (`a_string_literal_comment_marker_is_not_a_comment`), and the
   classifier uses the measured anchor bounds
   (`the_classifier_uses_the_measured_anchor_bounds`).

## 7. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 3600 4G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=2
```

The four mismatches are exactly the p25519 rows; each `got` equals its
`answer_sha256_previous` in `xcii25-dependency-closed-replay.json`:

| task | got = previous |
|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

`EMIT_FAILED=2` is `arm.bignum_madd` and `x86.bignum_madd` only; every other
accepted row is byte-identical. (The script exits 1 because of the four known
mismatches; that is the recorded XCII.69 baseline, not a new regression.)

## 8. Gates

```
tools/cap.sh --timeout 3600 4G -- env CARGO_PROFILE_TEST_DEBUG=0 \
  CARGO_PROFILE_DEV_DEBUG=0 cargo test --offline
  rc=0; lib 382 passed; every bin/integration/doctest group 0 failed
tools/cap.sh --timeout 2400 4G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile; rc=0
tools/cap.sh --timeout 1800 4G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

The test build needs `debuginfo=0` to fit 4 G; without it `rustc-LLVM` aborts
(`Allocation failed`) at ~2.4 G RSS. Reported as a measured requirement, not
worked around by raising the cap.

## 9. Cap used

`C = 4G` (= `min(12G, 13G/3)`), `--timeout` as shown per command. Every kernel
attempt, build, gate and sweep ran through `tools/cap.sh`. One proof/capture at a
time. `tools/residual_capture.sh` takes `TEKMERION_CAPTURE_CAP` (default 12G) so a
tighter caller cap is honoured rather than raised.

## 10. Files and commit

- Added: this receipt; `src/tools/verdict.rs`.
- Changed: `src/tools/residual.rs` (typed refinement, loop-level `ensures`
  classification, `select_typed_conjunct`), `src/tools/closed_loop.rs` (measured
  residual, merge, shuffled search), `src/bin/residual_loop.rs` (strict
  adjudication, partial mode, multi-goal refinement scan, measured trajectory),
  `src/tools/emit.rs` (`--mode partial`, `arith_partial_tactic`),
  `src/tools/config.rs` (`TEKMERION_PARTIAL`, `TEKMERION_PARTIAL_TERMS`),
  `src/tools/mod.rs`, `tools/residual_capture.sh` (verdict line, exception text,
  configurable cap).
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii75/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.
- Commits on `staging`: `XCII.75: strict adjudication (T7.24), executable typed
  refinement (T7.19), measured residual (T7.20)`; then `XCII.75: partial-candidate
  path and the arm.bignum_add trajectory (T7.18)`.

## 11. Next target

The three per-exit tail postconditions across the unequal-length high-limb tails
(`LoopExit` at 0x68/0xb8/0xdc) and the carry threading between them. Until that
close exists, `arm.bignum_add` is obstructed, not closed, and no answer is
claimed. `x86.bignum_add` and `sub` were not started this cycle.

## 12. T8.4.5 — an unobservable residual is not a solved residual

**Defect (4 Dec review).** `measure_from_transcript` returned
`ResidualTerms::zero(task)` both when the captured transcript failed to parse and
when the parsed goal stack was empty.  The first case silently records an
*unreadable* capture as a **zero residual**, i.e. as evidence the residual fell
to zero.  A residual that cannot be observed must never be represented as a
solved one.

**Fix.** The return type is now the typed enum

```rust
enum CapturedResidual {
    Observed(ResidualTerms),
    Closed,
    Unobservable(String),
}
```

`measure_from_transcript` returns `Unobservable("capture transcript did not
parse")` on a parse failure, `Closed` only for a parsed stack with no goals, and
`Observed(merge_residual_terms(..))` otherwise.

**Semantics enforced (all three channels).**

- `Observed` contributes the measured residual.
- `Closed` contributes zero, and only because a parsed stack genuinely has no
  goals; it is immediately printed as `0 (closed)`.
- `Unobservable` is excluded from every computed series: it contributes no
  `ResidualMeasure` to `trajectory_channels`, and in the trust-ledger loop it
  records no delta and leaves `prev_missing` untouched, so it can never be
  counted as a fall.  It is never `0`, never a fall, and never infers closure.
  The attempt text prints `unobservable (<reason>)`, and the trajectory states
  `N of M attempt(s) unobservable; excluded from the channel series.`

**Compile repair.** The half-finished WIP did not build:

- `E0308` at the attempts table: `ResidualMeasure::normal_form()` returns `i128`,
  but the tuple was typed `(String, ..)`; fixed with `.to_string()`.
- `E0609` in the trust-ledger loop: it still did `terms.measure.normal_form()`
  on the enum.  Rewritten to match `CapturedResidual`, as above.

**Test.** `tests::an_unparsable_capture_is_unobservable_and_not_zero`
(`cargo test --bin residual_loop`) asserts that `"not a capture"` yields
`Unobservable` with a non-empty reason, and panics if it is `Observed` or
`Closed`.

**Gates (actual output).**

```text
cargo check --offline                         -> Finished; rc=0
cargo test --bin residual_loop an_unparsable_capture_is_unobservable_and_not_zero
  test tests::an_unparsable_capture_is_unobservable_and_not_zero ... ok
  1 passed; 0 failed
cargo test --offline -j2                       -> all suites ok; rc=0
tools/cap.sh: group=3837557 rc=0 sampled_group_peak_rss_kb=195256
cap.sh cargo clippy --offline --all-targets -- -D warnings -> Finished; rc=0
tests/ix89/structure_routing_contract.sh ...  -> ROUTE_CONTRACT_OK
```

All heavy commands ran through `tools/cap.sh --timeout <s> 4G --` (cap =
`min(12G, available/3)`), one at a time, with
`CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0`.  The cap was not raised.
