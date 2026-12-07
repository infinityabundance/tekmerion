# XCII.340 — lower the x86 operands/carries in the `madd` renderer (T11.53.2, continued)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `ca50d50`, `XCII.339`).
- **Tasks:** T11.53.2.1/.2/.3, T11.54.8.2.
- **Scope:** `src/tools/arith_derive/positional.rs` (the shared lowering: inner-operand
  index guard, `xor r,r` entry zeroing, entry-boundary lowering, prelude-constant binder
  freshness, a new `x86_inner_operand_arrays` helper, and a `xcii340_tests` module),
  `src/tools/emit.rs` (x86 inner-product operand registration, reserved binders, the
  trimmed core exec rule, and the refusal message), `research/sealed/frozen.json`
  (+ `frozen-superseded-ca50d50.json`), `research/receipts/xcii293-refreeze.md`, `TODO.md`,
  and this receipt. No change to `tools/bridge.ml`, `BIGNUM_OPS`, the sealed set, the sealed
  task ids, the kernel scripts, or any golden answer.
- **Result in one line:** the three quotations that failed to parse now **parse and
  typecheck** (`fails=0 total=373`), by lowering the decoded inner-product operands
  (`rax`, `qword ptr [r12]`) to the operand-array limb reads those routes already emit,
  dropping the `xor r,r`-zeroed entry carries, and keeping sum binders fresh of x86 prelude
  constants (`r10` is a gpr constant). The simulation now uses the trimmed core exec rule.
  Applying the full candidate to the x86 goal **still does not close**: it exhausts the
  **12 G address-space cap** during the first inner-body `X86_VACCSTEP_KEEP_TAC` step to
  `s1` (`allocation failure during minor GC`; `max_process_vmhwm_kb=12317252`). That is a **capped** result,
  not a retry. Coverage stays **255/898**; all four goldens are byte-identical.

## 0. Resource record

`free -g` before the first build/capture (and observed 34–45 GB available throughout):

```
              total        used        free      shared  buff/cache   available
Mem:             125          87          34           0           4          38
Swap:            125          74          51
```

Every allocating command ran through `tools/cap.sh 12G`; captures used
`tools/cap.sh --timeout … 12G`. Available memory stayed at or above 36 GB (3 × 12 G) before
every build/capture. No HOL Light build was run; `.bench/hol-light-stamp3` was not rebuilt.
Disk stayed above 3 G. The full-proof run **fired the cap** (see §3.3): per AGENTS.md §7a
that is recorded as `capped` with the limit and is not re-run without it.

## 1. The three quotations

The full x86 candidate at `ca50d50` (80,834 B) failed in the kernel with
`Failure("Unparsed input following term")`. Per-quotation parsing localised the failure to
three quotations, each the derived invariant / inner summary / exit relation, with decoded
x86 operands and versioned carries spelled as raw HOL variables. Before (excerpts; the
quotations are `quotes.txt` indices 17, 38, 232):

```
... nsum {r10 | r10 < k} (\r10. 2 EXP (64 * r10) * nsum {...} (\k1. (rax k1 * qword ptr [r12] k1)))
    + 2 EXP 64*r14@0 + r13@0 ...
... \p1:num s. (... c4 k ...) ... (rax k * qword ptr [r12] k) ... r14@0 + r13@0 ...
... nsum {...} (\k. (rax k * qword ptr [r12] k)) ... + 2 EXP 64*r14@0 + r13@0 ...
```

After the fixes the same three quotations render as ordinary HOL state reads/binders
(quoted verbatim from the new tactic, 81,327 B):

```
\k s. read R10 s = word k /\ … /\ 2 EXP (64 * k) * (2 EXP 64*val (read R14 s) + val (read R13 s))
  + bignum_from_memory(word z,p) s + 2 EXP (3 * 64)*nsum {r101 | r101 < k}
  (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)}
  (\k1. c4 k1)) = c + nsum {r101 | r101 < k}
  (\r101. 2 EXP (64 * r101) * nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)}
  (\k1. (val (read (memory :> bytes64 (word_add (word y) (word (8 * (k1))))) s) *
         val (read (memory :> bytes64 (word_add (word x) (word (8 * (k1))))) s)))) /\ c < 2 EXP (64 * p)
```

```
\p1:num s. ((… 2 EXP (64 * i) * (2 EXP 64*h0 + l0) + bignum_from_memory(word z,p) s
  + 2 EXP (3 * 64)*nsum {r101 | r101 < i} … (\k. c4 k)) = c
  + nsum {r101 | r101 < i} … (\k. (val (read (memory :> bytes64 (word_add (word y) (word (8 * (k))))) s) *
    val (read (memory :> bytes64 (word_add (word x) (word (8 * (k))))) s)))) …)
  /\ (val (read R13 s) + 2 EXP 64*val (read R14 s) + 2 EXP (2 * 64)*val (read R15 s)
  + 2 EXP (3 * 64)*nsum {j | j < …} (\j. c4 j) = 2 EXP 64*h0 + l0
  + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s)
  + nsum {j | j < …} (\j. (… word y … * … word x …))) … /\ (read ZF s <=> p1 = 0))
```

```
2 EXP (64 * val (read R10 s9)) * (2 EXP 64*val (read R14 s9) + val (read R13 s9))
  + bignum_from_memory(word z,p) s9 + 2 EXP (3 * 64)*nsum {r101 | r101 < val (read R10 s9)} … (\k. c4 k)
  = c + nsum {r101 | r101 < val (read R10 s9)} … (\k. (… word y … * … word x …))
```

The operand reads use exactly the accessor the x86 `add`/`muladd`/`madd` routes emit,
`val (read (memory :> bytes64 (word_add (word PTR) (word (8 * IDX)))) s)`, with the decoded
diagonal transforms `((i + 1) - n) + k` and `i - (((i + 1) - n) + k)`; the entry carries are
the ghosts/site reads the invariant binds (`h0`, `l0`).

## 2. The renderer change (all shared, no routine name)

The root cause was that the decoded x86 operand spellings never reached the role map, so
`lower_name`/`element_read` returned them verbatim, and the outer sum binder reused a
decoded register token that x86 happens to define as a constant.

1. **Inner-product operands.** The ARM limb scan looked only for `ldr`; an x86 inner body
   loads one operand into a register (`mov rax, qword ptr [r11+rbx*8]`) and feeds the other
   to `mul` as a memory operand (`mul qword ptr [r12]`). New shared helper
   [`arith_derive::x86_inner_operand_arrays`] recognises the `lea` pointer setup
   (`r12 ← [rcx+…]`, `r11 ← [r9+…]`) and the `mov`/`mul` loads, and returns
   `(operand token, array token)` in product order. `emit.rs` registers each token as a
   `RegisterRole::Limb` of the decoded operand array, so `lower_state_read` renders it as the
   array element (`element_read`) at the decoded diagonal index. `rax → b` (decreasing),
   `qword ptr [r12] → a` (increasing). No new accessor is invented.
2. **Diagonal guard.** `inner_operand_indices` required the ARM orientation
   (`operand_left` decreasing, `operand_right` increasing). The x86 load order is the
   opposite, so it refused (`NotADiagonal`). The guard is now orientation-agnostic (the two
   loads must walk the diagonal in *opposite* directions); the returned pair is still
   `(increasing, decreasing)`, so the ARM output is unchanged.
3. **Versioned carries.** `EntryBoundary::render` emitted the raw typed words (`r14@0`,
   `r13@0`). New `EntryBoundary::render_lowered` lowers each through the role map, forcing
   the entry point for an `@0` version (ghost `h0`/`l0` or the `s0` read). In addition,
   `entry_words_zeroed` now recognises x86 `xor r, r` (the same decoded fact as ARM's
   `mov r, xzr` / `eor r, xzr, xzr`), so this object's pre-loop carries — zeroed at
   `0x19`–`0x1c`, before the head `0x1e` — are recognised as zero and the boundary is
   omitted, exactly as the ARM route already did.
4. **Binder freshness (a follow-on type error).** With (1)–(3) the quotations *parsed* but
   three **typechecks** failed: the outer sum binder was named `r10`, which the x86 prelude
   defines as a lowercase gpr constant, so `nsum {r10 | r10 < k}` read `r10` as the constant
   and `k` could not be `num`. `StateRoleMap` now carries `reserved_binders`, and binder
   freshness (`freshen` = `fresh_binder` plus the reserved names) avoids them; `emit.rs`
   records the x86 decoded register/array tokens as reserved. ARM records nothing, so the
   ARM binder names (`x9`) are unchanged. Result: `r10 → r101`.

## 3. Capture sequence (verbatim)

### 3.1 Per-quotation parse (adapted XCII.339 harness, all 373 unique quotations)

After (1)–(3), before (4):

```
FAIL 176: Failure("typechecking error (initial type assignment): k cannot have type num and gpr simultaneously")
FAIL 194: Failure("typechecking error (initial type assignment): i cannot have type num and gpr simultaneously")
FAIL 338: Failure("typechecking error (initial type assignment): val has type (N)word->num, it cannot be used with type (?415305)word->gpr")
===PARSE_DONE fails=3 total=373===
```

After (4):

```
===PARSE_DONE fails=0 total=373===
```

The three original `Unparsed input following term` / `Noparse` failures are gone, and the
three overloading failures they had masked are gone too.

### 3.2 Partial capture (unchanged: `Residual 2`)

```
$ tools/capture_emitted.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --mode partial --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --emit-bin target/debug/emit_x86 \
    --workdir .bench/xcii340/x86madd-partial
ROUTE_REASON reason=madd-partial candidate=frame+outer-loop
emitted tactic: …/x86madd-partial/emitted.tactic bytes=676 sha256=b05446f31e195ced26ee3ffc48a0b12ef45b109d6ebaf4c53bc9d86efa73b5c6
CAPTURE_OUTCOME={"outcome":"Residual","problem":"2a988e9a…","attempt":"d91092f3528b13a3f3f9c25aa5cec8f95e6b4fbf7bf31808349de7083258ca2a","subgoals":2,"snapshot_sha256":"444d17edb57490c59a55492f2d1e773fd5d7ff508510a5f32f9b5975249fed64","snapshot_bytes":5029,"verified_close":false}
EMITTED_SUBGOALS=2
```

The partial tactic and snapshot are byte-identical to XCII.339 (`676 / b05446f3…`,
`444d17ed… / 5029 B`): the partial skeleton does not inline the library or the derived
invariant, so the renderer change cannot move it. The two goals are still the skeleton's
`p = 0` / `~(p = 0)` branches.

### 3.3 Full answer (scratch bypass of the fail-closed refusal, probe only)

First run, after (1)–(4) but before the exec-rule fix — a new, distinct blocker:

```
emitted tactic: …/x86madd-answer/emitted.tactic bytes=81261 sha256=0df2cd6f87121282b054d80a83126d93c6fbe8a44ca0d78a7c07d0bb4bb89bf9
===TACTIC EXCEPTION===
Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_madd_tmc` from ths")
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"2a988e9a…","attempt":"fe6cf763…","reason":"Failure(\"X86_CONV: can't find `bytes_loaded .. .. bignum_madd_tmc` from ths\")"}
```

The exposed x86 `madd` statement loads `bytes_loaded s (word pc) (BUTLAST bignum_madd_tmc)`,
which needs the **trimmed core exec rule**; the capture binds the untrimmed
`BIGNUM_MADD_EXEC = X86_MK_EXEC_RULE bignum_madd_tmc` (the x86 `add` statement, by contrast,
loads the full `bignum_add_tmc`). `assemble_madd_candidate` now shadows the exec name locally
with `X86_MK_CORE_EXEC_RULE bignum_madd_tmc`, exactly as the `muladd_const` close does
(XCII.319). The simulation then starts.

Second run, with the core exec rule — **the cap fires**:

```
emitted tactic: …/x86madd-answer/emitted.tactic bytes=81327 sha256=c41a40fd215e557fa6abf64d124ca2d24693f4327b096de74b20e2b02b606197
=== capture exit rc=134 ===
Stepping to state s1
Fatal error: allocation failure during minor GC
cap.sh: group=1547143 rc=134 sampled_group_peak_rss_kb=12317252 max_process_vmhwm_kb=12317252
CAPTURE_OUTCOME={"outcome":"ProcessFailed","problem":"2a988e9a…","attempt":"9ff3a225d458c2414d30308669554fbb93785bb700e2b25de17c7890afe3ea09","reason":"capture exited 134"}
EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)
```

**Classified `capped`, not a retry.** Peak VmHWM/RSS `12317252` KB (≈11.75 GiB) under the 12 GiB
`RLIMIT_AS`; the failure is a term blow-up during the first inner-body
`X86_VACCSTEP_KEEP_TAC` step to `s1`, not a parse or type error. Per AGENTS.md §7a the cap
is not raised here.

## 4. Goldens — byte-identical

Re-emitted with `--mode answer` from the rebuilt release engines:

```
29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  arm.bignum_add
123653 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  arm.bignum_madd
25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  x86.bignum_add
5760   9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  x86.bignum_muladd10
```

All four match the XCII.323/XCII.338/XCII.339 acceptance set. The x86 `madd` route still
refuses on the default `--mode answer` path (fail-closed), so there is no x86 `madd` golden.

## 5. Validation

```
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --lib xcii340
    test result: ok. 4 passed; 0 failed
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_derive
    test result: ok. 31 passed; 0 failed
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii228_sealed_freeze
    test result: ok. 4 passed; 0 failed
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline --no-fail-fast
    rc=0; 183 `test result: ok`; 0 `test result: FAILED`
$ tools/cap.sh --timeout 2400 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … rc=0
```

New tests in `src/tools/arith_derive/positional.rs` (`mod xcii340_tests`):

- `an_x86_self_xor_zeroes_the_entry_words` — `xor r, r` clears a word; a missing or
  different register does not.
- `the_inner_index_relation_accepts_both_orientations` — either load orientation is accepted,
  the returned pair is `(increasing, decreasing)`, and a same-direction pair is refused.
- `reserved_binders_are_not_shadowed` — `freshen("r10", …)` is `r10` with no reserved names
  (ARM) and different once `r10` is reserved (x86).
- `the_x86_product_operands_map_to_their_arrays` — the `lea`+`mov`+`mul` slice decodes to
  `[(rax, b-array), (qword ptr [r12], a-array)]`.

## 6. Re-freeze (the engine binaries changed)

`src/tools/emit.rs` and `src/tools/arith_derive/positional.rs` changed, so both release
engine binaries changed and the XCII.339 freeze became stale. Superseded freeze preserved as
`research/sealed/frozen-superseded-ca50d50.json`; new freeze generated twice, `cmp`
identical, installed. Full text appended to `research/receipts/xcii293-refreeze.md` under the
XCII.340 heading.

| | superseded (XCII.339, `ca50d50`) | new (XCII.340) |
| --- | --- | --- |
| `emit` | `4b1dd7b69353…` | `ca19339a4e0d…` |
| `emit_x86` | `27374df3aff0…` | `74c4119ba1d4…` |

`frozen.json` sha256 `e8adfaba7b03d844c8c6ae52b1e2ac468df9f31a5c7eea5611ba0cfca6b1b32b`;
`manifest_sha256` `4437f90f…` (unchanged); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze and
the sealed ARM `muladd10` was not probed. The new code is non-sealed renderer wiring.

## 7. Provenance and scope

- **Cross-ISA transfer, not discovery** (protocol §14). The x86 `madd` is an exposed
  analogue; the sealed set contains `arm.bignum_madd`, not the x86 one. The x86 statement and
  object are exposed; no sealed query or proof was read, probed, or emitted.
- The lowering is the shared one; the x86 operand/carry forms are recognised from the decoded
  instructions and the role map, never from a routine or task name. ARM answers are
  byte-identical (four goldens).
- **Not claimed:** an x86 `madd` answer, a judge `OK`, a dependency-closed replay, or coverage
  256. The default x86 `madd` route still refuses and writes no answer file. The measured
  next blocker is the 12 GiB address-space cap firing during the first inner-body simulation
  step (`Stepping to state s1`, `allocation failure during minor GC`; peak
  `max_process_vmhwm_kb=12317252`, ≈11.75 GiB) — a term blow-up in the simulation, not a parse
  or type error.

## 8. Files

- `src/tools/arith_derive/positional.rs` — `inner_operand_indices` orientation-agnostic guard;
  `entry_words_zeroed` `xor r,r`; `EntryBoundary::render_lowered`; `StateRoleMap::reserved_binders`
  + `freshen`; `x86_inner_operand_arrays` (+ `x86_bracket_contents`, `x86_address_base`);
  binder freshness at the sum sites; `mod xcii340_tests`.
- `src/tools/emit.rs` — x86 operand-role registration; reserved binders; the trimmed core exec
  rule wrapper; the refusal message now names the capped simulation blocker.
- `research/sealed/frozen.json` (+ `frozen-superseded-ca50d50.json`),
  `research/receipts/xcii293-refreeze.md` — re-freeze.
- `TODO.md` — progress note under T11.53.2 (checkboxes unchanged; not closed).
