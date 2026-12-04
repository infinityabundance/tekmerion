# XCII.69 — Real-kernel residual closed loop (T7.1/T7.3/T7.4/T7.5), typed taxonomy (T7.2), addition attempt

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `0dbb388`
  (`git --no-pager log --oneline -1` at start:
  `0dbb388 (HEAD -> staging, origin/staging) XCII.68: verify generated shr_small answers, replay in stamp3, rebind the ledger`).
  The uncommitted WIP in `src/tools/{closed_loop,emit,residual}.rs`,
  `tools/residual_capture.sh` and the new `src/bin/residual_loop.rs` was audited,
  corrected and completed; nothing was discarded.
- **Resources:** `free -g` before the runs: total 125, **available 52 GB**
  (≥ 3× the 12 G cap); project volume 187 G free. Every build, test, clippy,
  capture, loop and sweep ran through `tools/cap.sh 12G --`, `-j1`, one at a
  time.

## Result (honest)

- **T7.1, T7.2, T7.3, T7.4, T7.5 are demonstrated with real-kernel evidence and
  tests.** The loop closed two real targets from captured residuals with no human
  intervention between attempts: `arm.bignum_iszero` in 3 attempts (2
  consecutive refinements) and `arm.bignum_mux` in 6 attempts (5 consecutive
  refinements). Both final attempts are accepted by the real HOL path
  (`tools/residual_capture.sh`, `===CLOSED===`).
- **The WIP contained a real defect**, now fixed: the capture script's
  `===CLOSED===` branch was dead (`p()` is the *goalstack list*, never `[]`), so
  closure was only inferred from the diagnostic string `No subgoals`. The script
  now inspects the top goalstate's goal list, and an exception can no longer
  count as a close.
- **The addition target is a precise negative.** `arm.bignum_add` is refused by
  `emit` *before any kernel attempt*: the multi-phase/multi-exit close is not
  emitted. The full discovered relation and the three uncovered exits are
  recorded below. No generated answer, no hash.
- **Non-regression is exactly the allowed set:** 249 accepted rows,
  `MATCH=243`, `MISMATCH=4` (the four p25519 rows; each `got` is its
  `answer_sha256_previous` in `xcii25`), `EMIT_FAILED=2` (`madd` ×2 by name).
  The four shift answers are byte-identical to their committed/XCI.67 hashes.
- **Gates green:** `cargo test --offline` (369 lib + all integration/doc suites,
  rc=0), `clippy --offline --all-targets -- -D warnings` (rc=0),
  `structure_routing_contract.sh` → `ROUTE_CONTRACT_OK`.

## 1. Audit per item (from the code, not the doc comments)

### T7.1 — residual-conditioned, not residual-triggered

- `residual::classify_goal` (`src/tools/residual.rs:2303`) is the **adapter**
  from a verbatim kernel goal to the typed `Residual`. It reads the goal's
  conclusion once, through `shape_of`, to parse statement shape, and emits a
  `ResidualKind` plus `ResidualMeta`.
- `refine_from_typed_residual` (`residual.rs:2616`) takes only
  `&ResidualContext` and `&Residual`. It branches on `residual.kind` and on
  `meta.dependencies` with `DependencyRole::Unaccounted`. It does not take,
  contain or inspect residual text. Examples:
  - `Algebraic` whose unaccounted symbol is `highdigits` → `Conjunct::HighDigits`;
  - `Inductive` whose unaccounted symbol is a `read <base>` frame →
    `Conjunct::SourceFrame`;
  - `Conservation` → `Conjunct::CarryWord`;
  - `ControlFlow { uncovered }` → `Conjunct::Exit(pc)` per uncovered site.
- `select_conjunct_for_residual` (`residual.rs:2718`) takes the captured `Goal`
  plus the invariant conjuncts and enabled set. It tokenises the **captured
  goal's symbols and hypotheses** (`ident_tokens` of `goal.conclusion` and the
  non-`MAYCHANGE` hypotheses) and picks the disabled conjunct with the most
  shared symbols and the most symbols not accounted for by a hypothesis. The
  candidates are the DSL invariant conjuncts, not diagnostic text. It is
  content-based, not destination-triggered.
- **`residual.rs:2254`** is `shape.lowdigits = toks.contains("lowdigits")` inside
  `shape_of`. That is the *statement-shape parser* used by `classify_goal` to
  decide whether a carrying loop's weighted destination equality is a
  `Conservation` residual. It records a syntactic shape; it is **not** the
  refinement decision and no refinement function reads it.
- **Discriminating control:** `tools::residual::tests::two_residuals_mentioning_the_destination_refine_differently`
  classifies two residuals that both mention the destination (`dv` / `X3`) but
  whose missing terms differ (`highdigits` vs the `X1` base frame); it asserts
  `{HighDigits}` vs `{SourceFrame}` and `ra.conjuncts != rb.conjuncts`.
  `conjunct_selection_is_driven_by_the_missing_symbol` asserts different
  conjunct indices for the two captures. `no_refinement_path_reads_residual_text`
  asserts the body of `refine_from_typed_residual` contains no `&str`,
  `.contains(` or `goal.conclusion`.
- **Verdict:** the refinement path is residual/typed-symbol conditioned. No
  remaining refinement path decides on a diagnostic `&str`.

### T7.2 — typed residual taxonomy

- `ResidualKind` (`residual.rs:470`) has exactly the ten mandated variants:
  `Algebraic{difference,relations}`, `Range{expression,required,available}`,
  `Conservation{boundary,unresolved,recurrence}`,
  `Inductive{invariant,transition,counterexample}`,
  `ControlFlow{uncovered,expression}`, `Memory{aliasing,frame,representation}`,
  `Relational{left,right,mismatch}`,
  `Semantic{unsupported,abstraction_mismatch}`,
  `Specification{inconsistency,missing_precondition,counterexample}`,
  `Unsupported{obligation,reason}`.
- Every `Residual` carries `ResidualMeta`
  (`expression, obligation, dependencies, provenance, evidence`), so T7.2.2 holds
  structurally, not by convention. In the live run the first iszero residual
  carried `deps=[("highdigits x","Unaccounted"),("value","Boundary"),("x","Frame")]`
  and provenance `[(None,Some("X1"),Some(0)),(None,Some("X3"),Some(0))]`.
- Canonical terms are hash-consed (`TermArena`), typed (`VarType`), exact
  (`Int(i128)`), with commutative normalisation; strings are only rendered for
  diagnostics. Test `canonical_terms_are_hash_consed_and_typed`.
- `every_taxonomy_variant_constructs_with_metadata` constructs all ten variants
  and asserts expression/obligation/dependencies/provenance on each.
- No unused variant was added: all ten are the mandated set.

### T7.3 — real kernel, no mock in the acceptance path

- `src/bin/residual_loop.rs`'s `HolProver::attempt` does exactly two things:
  1. runs the real emitter (`target/debug/emit[_x86] --mode answer`);
  2. runs `bash tools/residual_capture.sh <task> <arch> <answer>`, which compiles
     and executes the answer against the real HOL Light goal (`e (...)`) and
     prints the goal stack.
  The returned failure text is the capture transcript; `parse_capture_output`
  turns it into the typed `GoalStack`, `classify_goal` into a `Residual`, and
  `select_conjunct_for_residual` / `refine_from_typed_residual` decide the next
  candidate. There is no separately constructed diagnostic.
- **Mocks exist only under `#[cfg(test)]`:** `FakeProver` and the other test
  provers in `src/tools/closed_loop.rs` (tests module, `closed_loop.rs:480`
  onwards) and `ShiftProver` in `residual.rs`'s tests. The binary cannot reach
  them; it only names `HolProver`.
- **Defect found and fixed:** the WIP capture script tested `p() = []`, but
  `p()` returns `!current_goalstack` (a list of goalstates), so the test is never
  true when the goal is closed; the script printed `No subgoals` and the loop
  accepted that string. The script now does
  `let (_,gl,_) = hd (p()) in if gl = [] then ... "===CLOSED==="`, and
  `HolProver` treats any `===TACTIC EXCEPTION===` as a failure even if the stack
  is empty. `attempt_3` (iszero) and `attempt_6` (mux) now contain
  `===CLOSED===`; attempts 1–2 / 1–5 contain only `===RESIDUAL===`.
- **T7.3.3 (more than one family):** two families were closed — zero-test
  (`bignum_iszero`) and select/mux (`bignum_mux`).

### T7.4 — trajectory channels

- `trajectory_channels` (`closed_loop.rs:153`) computes `r_t = NF(L_t - R_t)` on a
  fixed `ResidualDomain` (obligation + atom basis + weights), `d_t = r_t -
  r_{t-1}`, `s_t = d_t - d_{t-1}`. When the domain changes it pushes a
  `NonAligned` refusal naming both domains and breaks the differencing chain.
- Tests: `drift_and_slew_are_computed_on_an_aligned_domain` (3,2,1 → d=-1,-1,
  s=0, descending=2, net=-2) and
  `subtraction_across_non_aligned_domains_is_refused` (a refusal, `d=None`, and
  differencing restarts only on the next aligned pair).
- `shuffled_control` (`closed_loop.rs:219`) rotates the residual bodies within
  each equal-domain run and compares descending drifts. It distinguishes a
  load-bearing alignment from a null (`shuffled_control_reports_plainly`,
  `shuffled_control_admits_a_null_result`), and it was run in both demos.

### T7.5 — trust as budget only

- `TrustLedger` (`closed_loop.rs:281`) records forecast vs observed reduction per
  mechanism and exposes `budget_for` in `1..=8`. It has **no** acceptance API;
  `trust_authorises_acceptance` is a named constant `false`, and `run_loop`
  never consults the ledger. In the demos it only records the deficit reduction.
- Test `trust_cannot_authorise_acceptance`: after 1000 successful forecasts a
  kernel-refusing `Prover` still leaves `closed=false`, and
  `trust_authorises_acceptance` is false. Budget is the only effect.

## 2. Real-kernel evidence — `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT`

Command (under `tools/cap.sh`):

```
target/debug/residual_loop \
  --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
  --source x --count k \
  --conjunct-names memory,frame,counter,highdigits \
  --enable memory,counter \
  --out-dir .bench/xcii69/loop_iszero --max-iterations 4
```

```
LOOP_RESULT closed=true iterations=3 residual_driven=true
cap.sh: group=3506213 rc=0 sampled_group_peak_rss_kb=950528 max_process_vmhwm_kb=883524
```

The deliberately deficient first candidate enables only `memory,counter`. The
full first-attempt residual (verbatim, also in
`research/fixtures/xcii69/trajectory_iszero.md`):

```
1 subgoal (1 total)

  0 [`k < 2 EXP 64`]
  1 [`val (word k) = k`]
  2 [`x < 2 EXP (64 * k)`]
  3 [`~(k = 0)`]
  4 [`aligned_bytes_loaded s3 (word pc) bignum_iszero_mc`]
  5 [`read NF s3 <=> ival (word_sub dv (word 0)) < &0`]
  6 [`read ZF s3 <=> val (word_sub dv (word 0)) = 0`]
  7 [`read CF s3 <=> 0 <= val dv`]
  8 [`read VF s3 <=> ~(ival dv - &0 = ival (word_sub dv (word 0)))`]
  9 [`read X3 s3 = dv`]
 10 [`read (memory :> bytes (a,8 * 0)) s3 = lowdigits x 0`]
 11 [`(MAYCHANGE [PC] ,,
       MAYCHANGE [events] ,,
       MAYCHANGE [NF] ,,
       MAYCHANGE [ZF] ,,
       MAYCHANGE [CF] ,,
       MAYCHANGE [VF] ,,
       MAYCHANGE [X0])
      s0
      s3`]
 12 [`read X0 s3 =
      (if ~(val (word_sub dv (word 0)) = 0) then word 0 else word 1)`]
 13 [`read PC s3 = word (pc + 32)`]

`(if dv = word 0 then word 1 else word 0) =
 (if x = 0 then word 1 else word 0)`
```

Attempt 2's residual (verbatim):

```
1 subgoal (1 total)

  0 [`k < 2 EXP 64`]
  1 [`val (word k) = k`]
  2 [`x < 2 EXP (64 * k)`]
  3 [`~(k = 0)`]
  4 [`j < k`]
  5 [`~(j = k)`]
  6 [`0 < k`]
  7 [`val (word j) = j`]
  8 [`word_sub (word (j + 1)) (word 1) = word j`]
  9 [`dv = word 0 <=> highdigits x (j + 1) = 0`]
 10 [`aligned_bytes_loaded s3 (word pc) bignum_iszero_mc`]
 11 [`read (memory :> bytes (a,8 * j)) s3 = lowdigits x j`]
 12 [`read (memory :> bytes64 (word_add a (word (8 * j)))) s3 =
      word (bigdigit x j)`]
 13 [`read X0 s3 = word j`]
 14 [`(MAYCHANGE [PC] ,,
       MAYCHANGE [X0] ,,
       MAYCHANGE [X2] ,,
       MAYCHANGE [events] ,,
       MAYCHANGE [X3])
      s0
      s3`]
 15 [`read PC s3 = word (pc + 20)`]

`val (read X3 s3) = 0 <=> bigdigit x j = 0 /\ highdigits x (j + 1) = 0`
```

Trajectory (attempt → typed residual → refinement → outcome):

| attempt | enabled | typed classification | refinement | kernel |
|---:|---|---|---|---|
| 1 | memory,counter | `Algebraic`, unaccounted `highdigits x` | enable conjunct 3 (highdigits) | **Failed** (exit equality) |
| 2 | memory,counter,highdigits | `Inductive`, unaccounted `read X1` | enable conjunct 1 (frame) | **Failed** (body goal) |
| 3 | memory,frame,counter,highdigits | — | — | **Closed** (`===CLOSED===`) |

Channels: `r = 2,1,0`; `d = -, -1, -1`; `s = -, -, 0`.
Shuffled control: **“aligned trajectory has 2 descending drift(s), shuffled has
1; alignment carries information.”**
Trust: `conjunct-selection observations=2 forecast_total=2 observed_total=2
budget=8` (budget only; acceptance is the kernel verdict).

Final answer SHA-256 `63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15`
(identical to the full emitted answer and to the `xcii22` audit entry).

## 3. Real-kernel evidence — second family `arm.bignum_mux.BIGNUM_MUX_CORRECT`

```
target/debug/residual_loop \
  --task arm.bignum_mux.BIGNUM_MUX_CORRECT --arch arm \
  --source m --dest z --count k \
  --conjunct-names dest,counter,flag,high,low_else,low_then,frame_y,frame_x \
  --enable dest,counter,flag \
  --out-dir .bench/xcii69/loop_mux --max-iterations 8
LOOP_RESULT closed=true iterations=6 residual_driven=true
```

Attempt 1 residual (verbatim; the full trajectory is
`research/fixtures/xcii69/trajectory_mux.md`):

```
1 subgoal (1 total)

  0 [`b < 2 EXP 64`]
  1 [`val (word b) = b`]
  2 [`k < 2 EXP 64`]
  3 [`val (word k) = k`]
  4 [`nonoverlapping_modulo (2 EXP 64) (pc,36) (val z,8 * k)`]
  5 [`x = z \/ nonoverlapping_modulo (2 EXP 64) (val x,8 * k) (val z,8 * k)`]
  6 [`y = z \/ nonoverlapping_modulo (2 EXP 64) (val y,8 * k) (val z,8 * k)`]
  7 [`m < 2 EXP (64 * k)`]
  8 [`n < 2 EXP (64 * k)`]
  9 [`~(k = 0)`]
 10 [`36 + 8 * k <= 2 EXP 64`]
 11 [`aligned_bytes_loaded s1 (word pc) bignum_mux_mc`]
 12 [`read ZF s1 <=> b = 0`]
 13 [`read X1 s1 = word 0`]
 14 [`read X2 s1 = z`]
 15 [`(MAYCHANGE [PC] ,, MAYCHANGE [events]) s0 s1`]
 16 [`read PC s1 = word (pc + 32)`]

`read (memory :> bytes (z,8 * k)) s1 = (if b = 0 then n else m)`
```

Attempts 2–5 leave the same verbatim residual — the whole `ensures` statement
(byte-identical in the committed fixture):

```
`forall b k x y z m n pc.
     nonoverlapping (word pc,36) (z,8 * val k) /\
     (x = z \/ nonoverlapping (x,8 * val k) (z,8 * val k)) /\
     (y = z \/ nonoverlapping (y,8 * val k) (z,8 * val k))
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_mux_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [b; k; z; x; y] s /\
              bignum_from_memory (x,val k) s = m /\
              bignum_from_memory (y,val k) s = n)
         (\s.
              read PC s = word (pc + 32) /\
              bignum_from_memory (z,val k) s =
              (if ~(b = word 0) then m else n))
         (MAYCHANGE [PC; X0; X1; X5] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events] ,,
          MAYCHANGE [memory :> bignum (z,val k)])`
```

Trajectory:

| attempt | refinement (content-selected) | kernel |
|---:|---|---|
| 1 | enable `high` (unaccounted `highdigits`) | **Failed** (merge) |
| 2 | enable `low_else` | **Failed** |
| 3 | enable `low_then` | **Failed** |
| 4 | enable `frame_y` | **Failed** |
| 5 | enable `frame_x` | **Failed** |
| 6 | — | **Closed** (`===CLOSED===`) |

Channels: `r = 5,4,3,2,1,0`; five consecutive `d = -1`.
Shuffled control: **“aligned trajectory has 5 descending drift(s), shuffled has
4; alignment carries information.”**
Trust: `observations=5 forecast_total=5 observed_total=5 budget=8`.

Final answer SHA-256 `d74e418b8b84cebfa25beef7aa7cd5a837a3098b8d71f35f6afe0b39b977a684`
(identical to the full emitted answer and to the `xcii22` audit entry).

**Scope statement.** The demonstrations exercise the *closed loop over the real
kernel*: the first candidate is deliberately ablated by
`TEKMERION_LOOP_CONJUNCTS`, and the residual at each attempt determines which
known invariant conjunct is restored. They do **not** claim discovery of a
previously unknown invariant from scratch; the point demonstrated is that the
retry is driven by the captured typed residual and adjudicated by the kernel.

## 4. Addition target (`arm.bignum_add.BIGNUM_ADD_CORRECT`)

```
./target/debug/residual_loop --task arm.bignum_add.BIGNUM_ADD_CORRECT \
  --arch arm --source a --dest z --count k \
  --conjunct-names memory,frame,counter,highdigits --enable memory,counter \
  --out-dir .bench/xcii69/loop_add --max-iterations 4
rc=1
```

The loop stops before any kernel attempt because the full emit is refused
(verbatim, also `research/fixtures/xcii69/addition_loop_refusal.txt`):

```
ROUTE_REASON reason=arith-residual form=add path=1/2 limbs=3 per_iteration=j=0: -1*z@0 + 1*a@0 + 1*b@0 + 1*c@0 - B^1*c@1 = 0; j=1: -B^1*z@1 + B^1*a@1 + B^1*c@1 - B^2*c@2 = 0; j=2: -B^2*z@2 + B^2*c@2 - B^3*c@3 = 0 relation=A_3 + B_3 + c_0 = Z_3 + B^3 c_3 boundary=B^3*c@3 initial=+c@0
ROUTE_REASON reason=arith-residual form=add path=2/2 limbs=3 ...
REFUSED at close: "arm.bignum_add.BIGNUM_ADD_CORRECT" parses as variable-length add
(phases=5 direction=down counter=X2 head=0x7c test=0x94 ret=0xdc); discovered 2
branch path(s) with relation `A_3 + B_3 + c_0 = Z_3 + B^3 c_3` boundary `B^3*c@3`
initial `+c@0`, but the multi-phase multi-exit close is not yet emitted
[exit0@0x68 phase=1 source_loads=1 pad=false; exit1@0xb8 phase=3 source_loads=1
pad=false; exit2@0xdc phase=4 source_loads=0 pad=true] - it must discharge each
exit's postcondition across the unequal-length high-limb tailsa carry-threading
close across the unequal-length high-limb tails and three exit PCs
```

Failing obligation per exit (the blocker): exit0 `@0x68` (phase 1, one source
load), exit1 `@0xb8` (phase 3, one source load), exit2 `@0xdc` (phase 4, pad,
zero source loads) — each requires the postcondition discharged across the
unequal-length high-limb tails and a carry-threading close across three exit
PCs. This is the XCII.67 blocker, unchanged and upstream of any kernel attempt;
no answer hash exists.

## 5. Per-task hashes and the four shift answers

| task | hash | note |
|---|---|---|
| `arm.bignum_iszero` | `63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15` | loop final = full = audit |
| `arm.bignum_mux` | `d74e418b8b84cebfa25beef7aa7cd5a837a3098b8d71f35f6afe0b39b977a684` | loop final = full = audit |
| `arm.bignum_add` | — | refused before emit |
| `arm.bignum_shl_small` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | before = after |
| `x86.bignum_shl_small` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | before = after |
| `arm.bignum_shr_small` | `148a9c817a79605241bbeed93f8fdc43d7c760381e9e81377a498d9ffb058c90` | before = after |
| `x86.bignum_shr_small` | `44e8c89d7e2f2133b29d93ae887de616c2fd8013b0baa720739981aedc937188` | before = after |

The four shift hashes were re-derived by re-emitting during the non-regression
sweep; each equals its `xcii22`/XCII.67 value.

Anti-cheat over the applied bodies (from the final `(fun g ->`):
`CHEAT_TAC=0`, `new_axiom=0`, `_CORE_CORRECT=0`, bare `ASSUME=0`
(`ASSUME_TAC` on hypotheses is used once and permitted). Statements unchanged;
no benchmark/setup/evaluator/object edits.

## 6. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 2900 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=2
```

The four mismatches are exactly the p25519 rows, and each `got` equals its
`answer_sha256_previous` in `xcii25-dependency-closed-replay.json`:

| task | got = previous |
|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

`EMIT_FAILED=2` is `arm.bignum_madd` and `x86.bignum_madd` only; every other
accepted row is byte-identical.

## 7. Gates

```
tools/cap.sh --timeout 2900 12G -- cargo test --offline
  rc=0; lib 369 passed; 89 test-result groups, 0 failed
tools/cap.sh --timeout 2900 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile; rc=0
tools/cap.sh --timeout 1700 12G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

## 8. WIP corrections made

- `tools/residual_capture.sh`: closure detection corrected
  (`hd (p())`'s goal list, not `p() = []`), so `===CLOSED===` is real.
- `src/bin/residual_loop.rs`: a `===TACTIC EXCEPTION===` is never a close;
  `context_from` uses a struct literal (clippy).
- `src/tools/config.rs`: `TEKMERION_LOOP_CONJUNCTS` declared in `ENV_VARS` and
  `ALL_ENV_VARS` (the env-contract test otherwise fails) and added to the test
  sample.
- `src/tools/residual.rs`: one doc-comment indentation lint.
- No behaviour change to any emitted answer in the default (unset) state; the
  non-regression above proves it.

## 9. Files and commit

- Added: this receipt; `research/fixtures/xcii69/{trajectory_iszero.md,
  trajectory_mux.md, addition_loop_refusal.txt}`.
- Changed (WIP finished): `src/tools/residual.rs`, `src/tools/closed_loop.rs`,
  `src/tools/emit.rs`, `src/tools/config.rs`, `src/bin/residual_loop.rs`,
  `tools/residual_capture.sh`.
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii69/**` is git-ignored; no `.o`; nothing
  under `.bench/` committed.
- Commit on `staging`: `XCII.69: real-kernel residual loop (T7.1/T7.3/T7.4/T7.5)`.

## 10. Next target

The addition blocker is the next deliverable, not a new family: emit a
multi-phase/multi-exit carry-threading close that discharges `exit0/1/2` across
the unequal-length high-limb tails. Once that close exists, the same loop can
iterate on the per-exit `ControlFlow { uncovered }` residuals (the typed
taxonomy already carries `ExitSite{pc,phase,covered}`). Until then no addition
loop is claimed.
