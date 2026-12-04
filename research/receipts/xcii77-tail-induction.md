# XCII.77 — Tail-induction alignment and emission; the true first obstruction is `InductiveStep(main)`, not the tail [T7.23]

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `2aa1f4f`
  (`git --no-pager log --oneline -1` at start:
  `2aa1f4f (HEAD -> staging, origin/staging) XCII.76: multi-exit tail obligations; kernel-checked seam (T7.22); tail exhaustion; zero-fill pad`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 16 GB**; project
  volume 176 G free. `cap = min(12G, available/3) = min(12G, 5.33G) → 5G`. Every
  build, kernel capture, gate and sweep ran through `tools/cap.sh --timeout <s> 5G --`,
  one at a time. Test/clippy builds used `CARGO_PROFILE_TEST_DEBUG=0
  CARGO_PROFILE_DEV_DEBUG=0` (the 5 G cap needs it, per XCII.75).
- **Result (honest — the objective was NOT reached).**
  - **The tail-induction alignment is implemented, tested and emitted.** A new
    `proof_ir::TailStep` derives, purely from a tail `PhaseSum`, the global first
    limb `from`, the exclusive end `to`, the local count `to - from`, the walking
    operand, the exhausted operand, and the carried register; the invariant is
    stated at the **global** index `from + i`, so its `i = 0` case is exactly the
    seam relation the principal phase left as its outgoing boundary. Both tails of
    all four targets emit it (§2).
  - **The alignment is verified against the human proof's loop counts** *under the
    branch hypotheses* (§3): `n ≤ m ⇒ MIN(m,n) = n`, so the a-tail count
    `m - MIN(m,n) = m - n` and global index `MIN(m,n) + i = n + i` — exactly the
    reference's `ENSURES_WHILE_UP_TAC (m - n) … n + i`; the b-tail is the mirror.
  - **The tail is NOT the first undischarged obligation.** Driving the partial
    candidate through the real kernel (3 attempts), the residual is the **principal
    loop body (`InductiveStep(main)`, over `min(m,n)`)** plus the post-loop
    exit disjunction (`LoopExit`) — see §4. The emitter's own refusal names
    `InductiveStep(main)`, not the tail (§5). XCII.76 §7's "first undischarged
    obligation is `InductiveStep(tail)`" was imprecise; the tail induction sits
    *downstream* of a principal body that is itself unproved.
  - **`arm.bignum_add` is not closed, and no answer SHA-256 exists** for any of the
    four. Every target refuses at `InductiveStep(main)`, which is a *different*
    obligation than `InductiveStep(tail)` (the XCII.77 stop condition's letter), but
    the requested tail discharge was not achieved and no closure is claimed.
  - **Non-regression:** 249 accepted rows, `MATCH=243`, `MISMATCH=4` (the four
    p25519 identities), `EMIT_FAILED=2` (`madd` ×2). The four shift answers are
    byte-identical. Gates pass.

## 1. What changed

`src/tools/proof_ir.rs` (additions only, +173 lines):

- New `TailStep { from, to, count, longer, exhausted, carry, add }` with the
  constructors `while_count`, `global_index`, `memory_suffix`, `conservation`.
- New `PhaseSum::tail_step(a, b) -> Option<TailStep>`: derives the alignment from
  the phase sum and the two operand names. Returns `None` for a non-`Tail` phase
  (the principal loop or the zero-fill pad) or a tail whose relation names no
  operand limb.
- Three unit tests: `tail_step_states_the_invariant_at_the_global_index`,
  `tail_step_is_none_for_a_non_tail_phase`, plus the existing bound test updated
  for the `(MIN m n)` spelling. `cargo test` lib: **386 passed**.

`src/tools/emit.rs` (additions only, +32 lines):

- `lower_arith_close`, in the per-phase obligation loop, now emits a
  `TAIL_INDUCTION …` record and a `TAIL_EXHAUSTION_USE …` record for every
  `Phase::Tail` phase (the alignment data, the aligned invariant, and the fact
  that the exhausted operand's remaining limbs are zero by the tail-exhaustion
  lemma). This is stdout only; the emitted answer text is unchanged, so every
  accepted row is byte-identical (§9).

Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
`research/axis-a/**`. No `.o`; nothing under `.bench/` committed.

## 2. The emitted tail induction (quoted from the emit log)

`arm.bignum_add.BIGNUM_ADD_CORRECT`, both tails (the a-tail, then the b-tail):

```
TAIL_INDUCTION form=add longer=a exhausted=b from=MIN (m) (n) to=m count=(m) - (MIN (m) (n)) global_index=(MIN (m) (n)) + (i) carry=CF while_count=(m) - (MIN (m) (n)) invariant=[bignum_from_memory (word_add x (word(8 * ((MIN (m) (n)) + (i)))),m - ((MIN (m) (n)) + (i))) = highdigits a ((MIN (m) (n)) + (i)) /\ 2 EXP (64 * ((MIN (m) (n)) + (i))) * bitval(read CF s) + bignum_from_memory(z,(MIN (m) (n)) + (i)) s = lowdigits a ((MIN (m) (n)) + (i)) + lowdigits b ((MIN (m) (n)) + (i))]
TAIL_EXHAUSTION_USE exhausted=b from=MIN (m) (n) highdigits_zero=true
TAIL_INDUCTION form=add longer=b exhausted=a from=MIN (m) (n) to=n count=(n) - (MIN (m) (n)) global_index=(MIN (m) (n)) + (i) carry=CF while_count=(n) - (MIN (m) (n)) invariant=[bignum_from_memory (word_add y (word(8 * ((MIN (m) (n)) + (i)))),n - ((MIN (m) (n)) + (i))) = highdigits b ((MIN (m) (n)) + (i)) /\ 2 EXP (64 * ((MIN (m) (n)) + (i))) * bitval(read CF s) + bignum_from_memory(z,(MIN (m) (n)) + (i)) s = lowdigits a ((MIN (m) (n)) + (i)) + lowdigits b ((MIN (m) (n)) + (i))]
TAIL_EXHAUSTION_USE exhausted=a from=MIN (m) (n) highdigits_zero=true
```

This is the **preservation proof's data**, derived from `PhaseSum.bounds` — not a
transcribed tactic. The counter runs locally `0 .. count`; every memory and carry
term is stated at the global index `from + i`, so the tail's `i = 0` case is the
seam. The exhausted operand's `highdigits … = 0` is the `TAIL_EXHAUSTION` fact
(`a < 2^(64n) ∧ n ≤ j ⇒ highdigits a j = 0`, proved with 0 hypotheses in XCII.76),
used rather than assumed.

`arm.bignum_sub` emits the same two tails with `form=sub` and the borrow form
`bignum_from_memory(z,·) = 2 EXP (64·(from+i)) * bitval(read CF s) + lowdigits a · - lowdigits b ·`.
`x86.bignum_add` is byte-identical to `arm.bignum_add` in the tail records except
the register letters (`x`/`y`, `CF`). `x86.bignum_sub` emits the same with the
borrow register `RAX`. All four are in §5.

## 3. The alignment derivation and its cross-check

For a tail phase with lower `L` and upper `U`:

- `from = L`, `to = U`, `count = U - L`, `global_index(i) = L + i`;
- the memory region is the **suffix** `(base + 8·(L+i), U - (L+i))` — the
  remaining limbs of the longer operand, not a prefix;
- the conservation term is at weight `2 EXP (64·(L+i))`.

The brief's suspected failure mode ("the tail counter starts at the prefix end,
and the memory region is the suffix") is exactly what `tail_step` derives: the
counter starts at `L = MIN(m,n)` (the principal phase's outgoing index), the
memory is the suffix over `[L, U)`, and the invariant is stated at the global
index so the principal's outgoing boundary at `L` is the tail's `i = 0`
assumption.

**Cross-check against the reference's loop counts (consulted, not transcribed).**
The human `bignum_add.ml` states, for the a-tail (`n ≤ m`), `ENSURES_WHILE_UP_TAC
(m - n) pc+0x48 pc+0x5c` with index `n + i`; for the b-tail (`m ≤ n`),
`ENSURES_WHILE_UP_TAC (n - m) pc+0x98 pc+0xac` with index `m + i`. Under the
branch hypotheses `MIN(m,n)` is respectively `n` and `m`, so the emitted
`while_count` and `global_index` coincide with the reference's — the derivation is
correct exactly on the branch that reaches each tail.

## 4. The real trajectory (real kernel; residual)

```
TEKMERION_CAPTURE_CAP=5G TEKMERION_CAPTURE_TIMEOUT=600 \
 tools/cap.sh --timeout 3200 5G -- ./target/debug/residual_loop \
   --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm --source x --dest z --count m \
   --conjunct-names frame,highdigits,carry --enable frame \
   --out-dir .bench/xcii77/loop_add --max-iterations 3 --partial
LOOP_RESULT closed=false iterations=3 residual_driven=true trajectory=.bench/xcii77/loop_add/trajectory.md
cap.sh: group=3761622 rc=0 sampled_group_peak_rss_kb=700328 max_process_vmhwm_kb=659948
```

| attempt | enabled | residual NF | typed residual | outcome |
|---:|---|---:|---|---|
| 1 | `frame` | 2 | `specification … missing_precondition=bignum prefix` | Failed |
| 2 | `frame,highdigits` | 2 | `conservation … deps=[(carry, Unaccounted)]` | Failed |
| 3 | `frame,highdigits,carry` | 6 | `control-flow … obligation=loop-exit` (exit disjunction) | Failed |

Attempt 3's residual is 2 subgoals: (i) the principal `ENSURES_WHILE_DOWN_TAC`
step `forall i … ensures (X2 = m-(i+1)) → (X2 = m-i)` plus the pointer-difference
step, and (ii) the exit `ensures (pc+148, X2 = m-0) → (PC ∈ {+104,+184,+220} ∧
z = (a+b) MOD 2^(64p) ∧ …)`. Both are **upstream of the tail**: the principal body
is not yet proved, so the tail while-tactic is never reached. The typed classifier
labels the whole residual `loop-exit` because the last conjunct is the exit.

Trajectory channels (from `trajectory.md`):

| t | r_t | d_t | s_t |
|---:|---:|---:|---:|
| 1 | 2 | - | - |
| 2 | 2 | 0 | - |
| 3 | 6 | 4 | 4 |

Shuffled control: correct final NF=5, shuffled final NF=5 (no false advantage).
Trust: `residual-refinement observations=2 forecast_total=2 observed_total=-4
budget=1`; trust cannot authorise acceptance — the verdict is `Prover::attempt`
alone. No attempt printed `===VERDICT===`.

## 5. Per-target evaluation

`emit --mode answer` (arm) / `emit_x86 --mode answer` (x86), each under the 5 G cap:

| task | obligations | first undischarged (verbatim) | answer SHA-256 |
|---|---:|---|---|
| `arm.bignum_add` | 26 | `InductiveStep(main)` | none (REFUSED) |
| `x86.bignum_add` | 26 | `InductiveStep(main)` | none (REFUSED) |
| `arm.bignum_sub` | 26 | `InductiveStep(main)` | none (REFUSED) |
| `x86.bignum_sub` | 28 | `InductiveStep(main)` | none (REFUSED) |

`ARITH_EXIT` records (unchanged from XCII.76): arm add `0x68/0xb8/0xdc`, x86 add
`0x5c/0x9e/0xb4`, arm sub `0x68/0xb8/0xd4`; x86 sub has two shared pad exits
`0x65/0xa5` plus the interior a/b tails. Tail records per target:

- `x86.bignum_add`: identical to arm add's two tail records (registers `x`/`y`).
- `arm.bignum_sub`: two tails, `form=sub`, borrow form, `carry=CF`.
- `x86.bignum_sub`: two tails, `form=sub`, `carry=RAX`.

All four refuse at `InductiveStep(main)`, **not** `InductiveStep(tail)`.

## 6. Exit discharge (item 3) — status

The per-exit `LoopExit` postcondition (`bignum_from_memory(z,p) = (a±b) MOD
2^(64p)` plus the carry/borrow return) is emitted per exit (XCII.76 §2). It is
**not discharged**: it is the post-loop continuation, downstream of the principal
step, which is itself the first open obligation (§4). No exit is claimed proven.

## 7. Provenance (four properties)

No complete add/sub answer exists, so the properties apply to the artifacts
produced (the `TailStep` derivation and its emitted records):

1. **Emitted by the compiler / derived from the plan:** yes — `TailStep` is derived
   from `PhaseSum.bounds` and the operand names; the invariant is generated, not
   read from any proof file.
2. **What was consulted:** the XCII.76 and XCII.75 receipts; the decoded
   `shape::LoopPlan` and the object disassembly
   (`.bench/s2n-bignum/arm/generic/bignum_add.o`); and the human proof
   `.bench/ix89/human/arm/proofs/bignum_add.ml` **only to cross-check the loop
   counts** (§3: `n ≤ m ⇒ MIN = n`), not transcribed. **No upstream proof body is
   emitted**; the `TAIL_INDUCTION`/`TAIL_EXHAUSTION_USE` text is generated data.
3. **Transfer:** the same `TailStep` serves all four add/sub targets (arm/x86,
   add/sub) and is family-independent; it reads only the phase sum.
4. **Foundational validity:** the tail-exhaustion fact it cites (`TAIL_EXHAUSTION`)
   and the seam cancellation (`SEAM_CANCEL_ADD/SUB`) were kernel-proved with
   `hyp = []` in XCII.76. The tail *tactic* is not yet discharged (the principal
   body precedes it), so there is no tail-induction replay to perform this cycle.

## 8. Shift answers (before = after)

Re-emitted with the current binary; SHA-256 identical to the accepted XCII.67/76
values:

| task | SHA-256 | before = after |
|---|---|---|
| `arm.bignum_shl_small` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | yes |
| `x86.bignum_shl_small` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | yes |
| `arm.bignum_shr_small` | `148a9c817a79605241bbeed93f8fdc43d7c760381e9e81377a498d9ffb058c90` | yes |
| `x86.bignum_shr_small` | `44e8c89d7e2f2133b29d93ae887de616c2fd8013b0baa720739981aedc937188` | yes |

## 9. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 3000 5G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=2
```

The four mismatches are exactly the p25519 rows (each `got` = its
`answer_sha256_previous`); `EMIT_FAILED=2` is `arm.bignum_madd` and
`x86.bignum_madd` only. The script exits 1 on the four known mismatches — the
recorded XCII.69 baseline, not a new regression.

## 10. Token coverage

No add/sub answer exists, so answer-vs-upstream coverage is **N/A** for a closure.
The emitted `TAIL_INDUCTION`/`TAIL_EXHAUSTION_USE` text is generated from plan data
and contains no `bignum_add.ml` proof text. The partial candidate's tactic text is
unchanged from XCII.75 (coverage 0.6593 against the whole inlined reference file),
which measures shared harness tokens, not a copied argument.

## 11. Gates (actual)

```
tools/cap.sh --timeout 1800 5G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --offline
  rc=0; lib 386 passed (incl. the 2 new tail_step tests); every suite ok
tools/cap.sh --timeout 1800 5G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile; rc=0
tools/cap.sh --timeout 1800 5G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

## 12. Cap used

`C = 5G = min(12G, floor(16G/3))`; `--timeout` as shown per command. Every build,
kernel capture, gate and sweep ran through `tools/cap.sh`, one at a time. The
residual-capture child honours `TEKMERION_CAPTURE_CAP=5G` (it refuses to raise the
inherited limit otherwise). Cap lines recorded: build `group=3757804 rc=0
peak=1992016`; loop `group=3761622 rc=0 peak=700328`; test `group=3776145 rc=0`;
clippy `group=3785607 rc=0`; contract `group=3786960 rc=0`; non-regression
`group=3787073 rc=1` (the four known p25519 mismatches).

## 13. Files and commit

- Added: this receipt.
- Changed: `src/tools/proof_ir.rs` (`TailStep`, `PhaseSum::tail_step`, two tests);
  `src/tools/emit.rs` (`TAIL_INDUCTION`/`TAIL_EXHAUSTION_USE` emission in
  `lower_arith_close`).
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii77/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.
- Commit on `staging`: `XCII.77:`.

## 14. Next target / corrected frontier

The first undischarged obligation is **`InductiveStep(main)`** — the principal
loop body over `min(m,n)` on each branch (the clamp preamble, the `MIN m p ≤ MIN n p`
case split, the per-limb `adcs`/`adc` step arithmetic, and the pointer-difference
step) — followed by the per-exit `LoopExit`. The tail induction is now derived,
aligned and emitted (`TailStep`), ready to be rendered as an `ENSURES_WHILE_UP_TAC`
body once the principal body closes. Closing the target therefore requires
generating that principal body from the decoded branch layout, not the tail; the
tail is not the blocker. `madd` (two-word carry) and `cmul` reuse the same
`PhaseSum`/`LoopExit` lowering; the `_WINDOWS` variants remain out of scope.
