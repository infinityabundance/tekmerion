# XCII.157 — the addend bound `c < B^p`, and conjunct 2 closes (T11.27.6 / T11.26.1)

**Status: the missing invariant element is derived from the specification's limb
structure, not assumed, and conjunct 2 now closes on the actual exit subgoal.
The addend `c` is the entry content of the destination array, a `p`-word bignum
(`bignum_from_memory(z,val p) s0 = c`), so `BIGNUM_FROM_MEMORY_BOUND` gives
`c < 2 EXP(64*p)`. Carrying that as a loop-invariant conjunct lets the terminal
carry apply `CARRY_TERM` (`EXIT_CARRY`): under `m+n<=p` the truncated pair sum is
`a*b` (`TRUNCEQ`), `a*b < B^p` (`PROD_BOUND`), and with conjunct 1
(`mem = (a*b+c) MOD B^p`) the carried high word is `0` and
`B^p * val cout + mem = a*b+c`. In the sealed capture the initial obligation
re-discharges with the bound, the exit closes end-to-end, and the **only**
residual is the pre-existing outer-body / inner-`P*` bundle (1 subgoal, down from
2). The whole `madd` close still does not complete, so `emit --mode answer`
refuses (`rc=1`, no `answer.txt`), no evaluator runs, and no judge `OK` is
claimed. Six anchors byte-identical, `cargo test --offline` green, clippy
`-D warnings` clean, ledger untouched at 253.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          57          63           0           5          67
Swap:            125         124           0

$ free -g                     # before the final test/clippy runs
               total        used        free      shared  buff/cache   available
Mem:             125          61          58           0           5          63
```

Cap = `min(12G, available/3)` = 12G (available 67G, then 63G); every command ran
through `tools/cap.sh`. The build/test group used 8G (peak `sampled_group_peak_rss_kb`
≈ 2.64 GB, max process ≤ 0.74 GB); the HOL captures used `MEMCAP=3G` and peaked at
≈ 188 MB. One process at a time; no network; the stamped kernel
`.bench/hol-light-stamp3` and the approved genuine prelude `.bench/xcii34/gen`
were reused with no rebuild. `.bench/` is git-ignored.

---

## 2. How `c < B^p` is derived (not a `madd` literal)

The specification's precondition (`.bench/xcii157/madd/wd/.../query.txt`) is

```
bignum_from_memory(x,val m) s = a  /\  bignum_from_memory(y,val n) s = b
  /\  bignum_from_memory(z,val p) s = c
```

so the addend `c` is the entry content of the destination region, which is a
`p`-word bignum. `BIGNUM_FROM_MEMORY_BOUND` (genuine upstream, `common/bignum.ml`)
states `bignum_from_memory(ptr,n) s < 2 EXP(64*n)`. Rewriting the precondition
gives `c < 2 EXP(64*p)`.

The derivation lives in the shared invariant machinery, not in a routine literal:

- `StateRoleMap::addend_bounds` (`src/tools/arith_derive/positional.rs`) reads the
  array roles. An `ArrayRole` that records **both** its declared limb `count` and
  its captured entry value `original` is a `count`-word bignum at entry; the method
  returns `(original, count)` for exactly those. The destination role is the only
  one with an `original` (the operand arrays carry `source_value`, not `original`),
  so for `madd` this is `("c", "p")` and nothing is hard-wired.
- `StateRoleMap::lower_addend_bound` renders `<original> < 2 EXP (64 * <count>)`
  with the role renames applied (so the typed `P` and the statement's `p` agree).
- `StateRoleMap::lower_invariant_at` appends each such bound as a conjunct to the
  lowered loop invariant, after the positional relation. It uses the array's
  declared length, not the loop counter, so the bound is constant across passes.

This is sound structurally: any overwritten destination whose entry value is
captured and whose length is declared is a `count`-word bignum, so the bound holds
regardless of which routine reaches the lowering. A role map with no captured
`original` contributes no conjunct (tested).

---

## 3. Re-discharged obligations

### 3.1 The outer initial obligation

`PositionalRelation::outer_initial_obligation` emits the derivation and the exact
tactic the capture runs. The decoded preamble is four instructions to the outer
loop head (`pc + 0x10`); it never writes `z`, so the loop-head state `s4` still
reads the addend:

```
read (memory :> bytes (word z,8 * p)) (s4:armstate) = c
```

`BIGNUM_FROM_MEMORY_BOUND` then bounds that read by `2 EXP(64*p)`, and the goal
`c < 2 EXP(64*p)` follows by rewriting `c` to the read:

```
SUBGOAL_THEN `read (memory :> bytes (word z,8 * p)) (s4:armstate) < 2 EXP (64 * p)` ASSUME_TAC THENL
  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN
   MATCH_ACCEPT_TAC (ISPECL [`p:num`; `word z:int64`; `s4:armstate`] BIGNUM_FROM_MEMORY_BOUND);
   ALL_TAC] THEN
SUBGOAL_THEN `c = read (memory :> bytes (word z,8 * p)) (s4:armstate)` (fun th -> REWRITE_TAC[th]) THENL
  [ASM_REWRITE_TAC[]; ALL_TAC] THEN
ASM_REWRITE_TAC[]
```

The sealed capture runs exactly this in the initial branch of the candidate and
the initial obligation closes: after the main candidate there are **2** residual
subgoals (the outer body and the exit), not 3. Without this proof the bound would
be a third residual.

### 3.2 The body obligation

The body obligation now preserves `c < 2 EXP(64*p)` as well. The bound is a fact
about the free addend `c` and the declared length `p`; neither changes across a
pass, so the conjunct is carried by the antecedent invariant unchanged. No new
arithmetic is required (the value is state-independent); the body's remaining
open part is the inner-`P*` bundle, which is pre-existing and independent of this
change.

---

## 4. Conjunct 2 closes (verbatim from the sealed capture)

The probe is `.bench/xcii157/probe.sh` (stamp3 kernel + genuine prelude + object
`bignum_madd.o`) applied to `.bench/xcii157/cand157.txt` — XCII.156's candidate
with (i) the invariant extended by ` /\ c < 2 EXP (64 * p)` and (ii) the initial
branch extended by §3.1. The exit is rotated to the head (`r 1`) as in XCII.156.
After conjunct 1 closes, `DISCH_TAC` assumes `m+n<=p`, and the exact residual goal
is:

```
`2 EXP (64 * p) * val cout + read (memory :> bytes (word z,8 * p)) s3 =
 a * b + c`
```

with the invariant conjunct now available as hypothesis `14`:

```
 14 [`c < 2 EXP (64 * p)`]
 16 [`2 EXP (64 * p) * (2 EXP 64 * val (read X7 s3) + val cout) +
      read (memory :> bytes (word z,8 * p)) s3 = c + <truncated diagonal sum>`]
 30 [`read X0 s3 = cout`]
 ...
 39 [`m + n <= p`]
```

The closer (`EXIT_CARRY`, the `CARRY_TERM` package) needs `0<p`, `a*b<B^p`,
`c<B^p`, `mem=(a*b+c) MOD B^p`, and the invariant. Each premise is derived:

- `0 < p` from `~(p = 0)` (the non-zero loop branch);
- `a < B^m`, `b < B^n` from `BIGNUM_FROM_MEMORY_BOUND` on the preserved arrays;
- `a*b < B^p` by `PROD_BOUND` (`a<B^m`, `b<B^n`, `m+n<=p`);
- the truncated pair sum equals `a*b` by `DIAG_TRUNC` → `TRUNCEQ` → `BIGPROD`;
- `mem = (a*b+c) MOD B^p` by `CONJ1` at `S = d_rhs` composed with the bridge
  hypothesis (`lowdigits` unfolds to `MOD`);
- `c < B^p` is the new invariant conjunct (hypothesis 14).

Verbatim status from `.bench/xcii157/e2.log`:

```
===STEP abbrev_dA OK===
===STEP abbrev_dB OK===
===STEP rw_eq ... rw_diag_prove OK===
===STEP Zbound ... Zbound_prove OK===
===STEP sumA ... sumB_prove OK===
===STEP bridge ... bridge_prove OK===
===STEP split OK===
===STEP conj1 OK===
===STEP conj2disch OK===
===STEP a_bound ... a_bound_prove OK===
===STEP b_bound ... b_bound_prove OK===
===STEP prod_bound ... prod_bound_prove OK===
===STEP dr_eq ... dr_eq_prove OK===
===STEP mem_mod ... mem_mod_prove OK===
===STEP p_pos ... p_pos_prove OK===
===STEP exit_carry OK===
===STEP final OK===
```

and the stack, which was 2 subgoals after the candidate, is 1 subgoal after
`exit_carry`:

```
===STEP exit_carry OK===
1 subgoal (1 total)
...
`0 < MIN (i + 1) m - ((i + 1) - n) /\
 ensures arm (...) (...) (...)`
```

That residual is the **outer body obligation** (the inner `P*` bundle), the same
pre-existing gap XCII.148–XCII.156 record. Conjunct 2 is closed; the inner bundle
is not.

### 4.1 The lemmas used (all proved in the genuine prelude)

`.bench/xcii157/lemmas.ml` is XCII.156's library plus, for this step:

- `PROD_BOUND` — `a < B^m /\ b < B^n /\ m+n <= p ==> a*b < B^p`, via `LT_MULT2`,
  `EXP_ADD` and `EXP2_LE`;
- `EXP2_LE` — `A <= B ==> 2 EXP A <= 2 EXP B` (base 2, from `LE_EXP`);
- `EXIT_CARRY_S` — `EXIT_CARRY` relaxed so the truncated pair sum `S` (not
  syntactically `a*b`) can be used, with `S = a*b` supplied by `TRUNCEQ`.

`PROD_BOUND` and `EXP2_LE` were checked on their own (`.bench/xcii157/prodtest.ml`):
`===LEMMA EXP2_LE OK===`, `===LEMMA PROD_BOUND OK===`. No statement was weakened and
no lemma was ported from the upstream proof.

---

## 5. What was changed (shared machinery only)

`src/tools/arith_derive/positional.rs`:

- `StateRoleMap::addend_bounds` / `lower_addend_bound` — derive `<original> <
  2 EXP(64*count)` from the array role's `original` and `count`;
- `StateRoleMap::lower_invariant_at` — append those bounds as invariant conjuncts;
- `PositionalRelation::outer_initial_obligation` — the derivation and tactic of §3.1,
  now emitted as obligation `(0)` by `discharge_obligations`;
- `PositionalRelation::outer_exit_attachment` — conjunct 2 now applies
  `EXIT_CARRY` (`PROD_BOUND`, `TRUNCEQ`, `CONJ1`) instead of merely naming that
  `c < B^p` is missing; `carried_words` names the carried registers from the typed
  carried endpoint.

`tests/tools_arith_derive.rs`: the new test
`the_invariant_carries_the_addend_bound_from_the_limb_structure` pins the
derivation (`addend_bounds() == [("c","p")]`, the invariant conjunct, the initial
tactic, and that a role map without a captured `original` contributes nothing);
`the_outer_exit_names_the_operand_reads_for_bridge_pos` now pins the carried bound
and the `EXIT_CARRY`/`PROD_BOUND` application.

`emit.rs` was not touched; the change is confined to the positional emitter that
only the `madd` arm calls, so the add/sub anchors never enter it.

---

## 6. The close still refuses, and why

`emit --mode answer` for `arm.bignum_madd.BIGNUM_MADD_CORRECT`:

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out .bench/xcii157/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
rc=1   (no answer.txt written)
```

The emitter's `madd` arm never returns a whole proof; it refuses at close with the
typed reason. Because no `answer.txt` is produced, `combine-answer-and-setup.py`,
`run-answers.sh` and the judge are **not** run. No judge `OK`, no `PROFILE`. Both
`madd` rows stay `superseded`; the ledger is untouched at 253.

The remaining open obligation is the outer body / inner-`P*` bundle: the five-part
antecedent of the partial-range rule (inner initial, per-iteration body, inner
exit with the `nsum` split) plus the zero-trip split. This receipt closes the
terminal carry (conjunct 2); it does not claim the inner bundle.

---

## 7. Six anchors byte-identical

Re-emitted from this tree with `target/debug/emit` / `emit_x86` (`--mode answer`),
one capped process at a time into `.bench/xcii157/anchors/`:

```
$ sha256sum .bench/xcii157/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt            376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt            376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt            372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt            376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt    373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt    377206
```

All six match the published identities and byte counts.

---

## 8. Tests, clippy, ledger

```
$ free -g   # available 63G -> cap 12G
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; ...
cap.sh: group=3170772 rc=0 sampled_group_peak_rss_kb=2643700 max_process_vmhwm_kb=733376

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.82s
cap.sh: group=3178803 rc=0 sampled_group_peak_rss_kb=2295164 max_process_vmhwm_kb=654176

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 8G -- \
    cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo test --offline` exits `rc=0` (104 suites `ok`). The ledger is untouched:
`axis_a_ledger` still asserts exactly **253** `official_accepted` rows.

---

## 9. What this does **not** prove

- **The `madd` close is still open.** The remaining residual is the outer body /
  inner-`P*` bundle; `emit --mode answer` refuses (`rc=1`), no evaluator, no
  `PROFILE`, no judge `OK`. Both `madd` rows stay `superseded`; ledger 253.
- **Conjunct 2 is closed in the sealed capture, not emitted as an evaluator
  answer.** The capture is the real exit subgoal; the emitter still does not emit a
  whole proof.
- **Scope.** ARM `madd`, base `B = 2^64`. The x86 transfer (T11.26.2) and family
  reuse (T11.27.7) are untouched.
