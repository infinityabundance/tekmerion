# XCII.162 — the `madd` prologue decode is fixed, the inner relation is threaded; the bundle stays open (T11.29.6 / T11.26.1)

**Status: the accumulate-set defect is fixed and receipted, the outer additive
relation is now threaded through the inner `P` invariant, and the destination
sub-block non-overlap is emitted before the exit store. The sealed capture still
leaves four subgoals, so the evaluator is not run, no judge `OK` is claimed, both
`madd` rows stay `superseded`, the ledger is untouched at 253, and the six
published anchors are byte-identical. The initial `b.ls` symbolic PC, the body
accumulator/`nsum` algebra, the exit store self-modification, and the zero-trip
pass remain.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                        # first check, before any capture
               total        used        free      shared  buff/cache   available
Mem:             125          89          28           0           8          36
Swap:            125         125           0

$ free -g                        # during / after the runs
               total        used        free      shared  buff/cache   available
Mem:             125          94          25           0           6          30
```

An earlier reading in the same session showed `available` as low as **2.8 GB**
(the Zed editor held ~100 GB anonymous RSS); by the time the captures ran it had
recovered to ≥15 GB. The cap was chosen from the measured demand, not the 12 GB
default: the prior `madd` captures peak at **~187 MB** (`max_process_vmhwm_kb`
187764), so every HOL capture here ran through `tools/cap.sh … 900M`, and the
short Rust builds through `tools/cap.sh … 3G` (peak ~1.0 GB). Both satisfy
`available ≥ 3 × cap` at run time. One capture/one proof at a time, no network,
reusing the stamped kernel `.bench/hol-light-stamp3` and the prelude
`.bench/xcii34/gen` with no rebuild. `.bench/` is git-ignored.

---

## 2. The four fixes

### 2.1 Prologue set omits `adc x8,xzr,xzr` — fixed (derivation)

The generic `derive_accumulate` deliberately drops a materialisation with no
real-register source. That is right for a dead `adc d,xzr,xzr`, but inside a
multiply-accumulate body the step **is** the high word of the carry chain when
`d` is a known accumulator word. `derive::is_top_word_carry_materialisation`
(`src/tools/derive.rs`) recognises the form, and `decoded_madd_accumulate`
(`src/tools/emit.rs`) re-admits it only when `d` is in the decoded accumulator
set. The generic path is unchanged, so the `add`/`sub` reference lists and all
six anchors do not move.

```
$ target/debug/emit … --mode answer
ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [2;3;4] (1--16)     # was [2;3]
ARM_ACCSIM_TAC BIGNUM_MADD_EXEC [3;5;6;7] (1--8)
```

Lever contract: `tests/tools_derive.rs::the_emitted_accumulate_set_equals_the_decoded_set`
now asserts the prologue set is `[2;3;4]`, and that
`check_accumulate_contract("madd-prologue", &[2,3], &[2,3,4])` **is an error** —
the omission class this defect belongs to is refused, not silently emitted.

### 2.2 Initial ensure — symbolic `b.ls` (not closed)

The decoded prologue contains the diagonal-skip conditional at `pc+0x38`. After
that step the PC is the symbolic `if` term, so the next fetch fails:

```
read PC s11 = if ~(val(…x11…) <= val(…x12…) /\ ~(val(word_sub …x12… …x11…) = 0))
              then word (pc + 116) else word (pc + 60)
```

A split simulation (steps `1--11`, resolve, `12--16`) was implemented and
exercised; the branch-resolution subgoal could not be closed and the split itself
raised `mk_comb: types do not agree` before the first fetch, so it was reverted
rather than left as a broken candidate. The branch is provably not taken because
`0 < MIN (i+1) m − ((i+1)−n)`, but a mid-simulation case split is required. This
remains **open** (goal 3 below).

### 2.3 Body ensure — accumulator + one-term `nsum` append (not closed)

`ARM_ACCSIM_TAC [3;5;6;7] (1--8)` runs all eight steps and leaves one goal in
three conjuncts (verbatim, §4). The `GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL`
rewrites were added to the body close (the accumulator facts are now available to
the rewriter), but the one-term `nsum` append and the 192-bit congruence are still
not discharged. The in-answer `ACC_BOUND_3WORD` and `EQUAL_FROM_CONGRUENT_REAL`
are present and cited, but the exact `z`-witness for the congruence was not
constructed. This remains **open** (goal 2 below).

### 2.4 Exit + zero-trip — outer relation threaded, store non-overlap emitted (not closed)

The inner invariant did not carry the outer additive relation, so the exit could
not reach the outer relation at `i+1`. Fix:

- `PositionalRelation::outer_invariant_ghosted` lowers the outer invariant with
  the entry ghosts `l0`,`h0` in place of the live (overwritten) words
  `X6`,`X7`; `inner_recursion_lowered` conjoins it into the inner `P`.
- The progress binder is now freshened against the statement's `p`/`m`/`n`, not
  just the body index. (Without this the binder `p` captured
  `bignum_from_memory(z,p)` and the goal showed `bignum_from_memory(z,0)` at the
  exit — a real capture bug, now fixed and visible in the exit precondition.)
- The exit branch emits `contained (z+8*i,8)(z,8*p)` and transfers the array's
  non-overlap to the stored limb (`SUBBLOCK_CONTAINED`, `CONTAINED_SELF`,
  `SUBBLOCK_NONOVERLAPPING`, added to the in-answer library). The types are
  pinned to `int64` so the generic lemma matches; the non-overlap list uses the
  array pointers (`word x`,`word y`), not the operand values.

The exit still fails at `str x6,[z,8*i]` with *"could not prove that updates will
not modify the program code"*: the driver canonicalises addresses to
`word_add base (iword off)`, and the sub-block fact must be supplied in that
canonical form. The zero-trip pass remains `ALL_TAC`. Both remain **open**.

---

## 3. The emitted artifact and the real residual

```
$ ../../target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .../answer.txt
ROUTE_REASON reason=madd-answer bytes=12038 … outer_head=pc + 0x10 outer_test=pc + 0x84
             inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=12038 …
$ sha256sum answer.txt
073c4d190b4efebcec4d07d4169654c46d01723e9ed8cc86b91e17c1c0d71a53  380694 bytes
```

Sealed capture against the stamped kernel + genuine prelude, using the emitted
artifact only (`.bench/xcii162/capture_final2`):

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 900M --timeout 1800 --workdir .bench/xcii162/capture_final2
emitted tactic: … bytes=380694 sha256=073c4d19…
=== capture exit rc=0 ===
===RESIDUAL===
4 subgoals (4 total)
EMITTED_SUBGOALS=4
```

### 3.1 Per-ensure outcome (measured, not claimed)

| ensure | tactic | outcome |
|---|---|---|
| side `0 < N_i` | `TRY (ASM_ARITH_TAC)` | **closed** |
| back edge | `ARM_SIM_TAC EXEC (1--1)` | **closed** |
| initial `(pc+16, outer inv i) → (pc+80, inv at N_i)` | `ARM_ACCSIM_TAC [2;3;4] (1--16)` | **open** — symbolic `b.ls` |
| body `(pc+80, inv (i'+1)) → (pc+112, inv i')` | `ARM_ACCSIM_TAC [3;5;6;7] (1--8)` | **open** — 3-conjunct algebra |
| exit `(pc+112, inv 0) → (pc+132, outer inv (i+1))` | `ARM_SIM_TAC (1--5)` | **open** — store self-modification |
| zero-trip `(pc+16, inv i) → (pc+132, inv (i+1))` under `N_i=0` | `ALL_TAC` | **open** — named residual |

---

## 4. The exact remaining goals (verbatim from the capture)

The four residual conclusions, in stack order:

1. **Exit (goal 1)** — `ensures arm`, `read PC s = word (pc + 112)` →
   `word (pc + 132)`. Its precondition now carries the ghost outer relation
   `2 EXP (64*i)*(2 EXP 64*h0 + l0) + bignum_from_memory (word z,p) = c + nsum {x9 | x9 < i}(…)`
   **and** the accumulator relation with the full diagonal, so the relation is
   threaded; the store still cannot be shown non-modifying.
2. **Body (goal 2)** — the three-conjunct value goal:

```
`val (read X6 s8) +
 18446744073709551616 * val (read X7 s8) +
 340282366920938463463374607431768211456 * val (read X8 s8) =
 18446744073709551616 * h0 +
 l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
 (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) *
      val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)`
```

3. **Initial (goal 3)** — `ensures arm`, `read PC s = word (pc + 16)` → `word (pc + 80)`,
   blocked at the symbolic `b.ls` (§2.2).
4. **Zero-trip (goal 4)** — `ensures arm`, `read PC s = word (pc + 16)` →
   `word (pc + 132)`, under `MIN (i+1) m − ((i+1)−n) = 0`; the decoded `b.ls`
   is taken straight to `pc+0x74`, then the epilogue stores the low limb.

Because the residual is 4, the evaluator (`retrieve` / `emit` / `combine` /
`run-answers`) is **not run**; no judge `OK` or `PROFILE` is claimed.

---

## 5. Six anchors byte-identical

Re-emitted by the live identity check and asserted against
`research/receipts/xcii22-provenance-audit.json`
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii162/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii162/anchors`):

```
$ sha256sum .bench/xcii162/anchors/*.txt                          bytes
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add          376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub          376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add          372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub          376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows  373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows  377206
```

All six match exactly.

---

## 6. Tests, clippy, ledger

```
$ tools/cap.sh --timeout 3000 4G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline
103 test binaries, 0 `FAILED` lines, rc=0
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=3662513 rc=0 sampled_group_peak_rss_kb=333620 max_process_vmhwm_kb=307712

$ tools/cap.sh --timeout 1800 4G -- env CARGO_PROFILE_TEST_DEBUG=0 cargo clippy \
    --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s   (rc=0)
cap.sh: group=3666033 rc=0 sampled_group_peak_rss_kb=48632 max_process_vmhwm_kb=27524

$ tools/cap.sh --timeout 600 4G -- cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`axis_a_ledger` still asserts exactly **253** `official_accepted` rows; the ledger
and aggregates are untouched. `tests/tools_derive.rs` and
`tests/tools_arith_derive.rs` pass with the new prologue assertion and the
threaded-invariant assertion; `tests/tools_emit.rs` still shows the six anchor
answers byte-identical.

---

## 7. Diff

```
$ git --no-pager diff --stat
 src/tools/arith_derive/madd_library.rs |  27 +++
 src/tools/arith_derive/positional.rs   |  68 +++++--
 src/tools/derive.rs                    |  28 +++-
 src/tools/emit.rs                      |  65 +++++--
 tests/tools_arith_derive.rs            |  27 +++-
 tests/tools_derive.rs                  |  27 +++
 6 files changed, 231 insertions(+), 11 deletions(-)
```

No ledger, `REPORT.md`, `.bench`, evaluator/setup script, object, tag or README is
touched; no `.o` is committed. The only library additions are the three general
sub-block non-overlap lemmas (no `madd` literal, no `CHEAT_TAC`).

---

## 8. What this does **not** prove

- **The inner `P*` bundle is not closed.** Two conjuncts close; four subgoals
  remain (§4). The evaluator is not run, no judge `OK`/`PROFILE`; both `madd`
  rows stay `superseded`, ledger 253.
- **The initial `b.ls` is unresolved.** The prologue set is now correct
  (`[2;3;4]`), but the symbolic PC needs a mid-simulation split.
- **The body algebra is missing.** The 192-bit congruence and the one-term
  `nsum` append are named, not discharged.
- **The exit store is still refused** (address canonicalisation), and the
  zero-trip pass is untouched.
- **Scope.** ARM `madd`, base `B = 2^64`. x86 `madd` (T11.26.2) and family reuse
  (T11.27.7) are untouched.

---

## 9. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 900 3G -- cargo build --offline --bin emit
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii162/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 900M -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
$ cd ../..
$ sha256sum .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
    # 073c4d19…  380694 bytes
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 900M --timeout 1800 --workdir .bench/xcii162/capture_final2
    # EMITTED_SUBGOALS=4
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii162/anchors.txt \
    TEKMERION_XCII30_DUMP=.bench/xcii162/anchors \
    cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities
$ tools/cap.sh --timeout 3000 4G -- cargo test --offline
$ tools/cap.sh --timeout 1800 4G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii162/**`) are git-ignored.
