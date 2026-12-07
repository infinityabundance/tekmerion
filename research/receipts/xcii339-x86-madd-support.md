# XCII.339 — an x86-state variant of the shared `madd` support library (T11.53.2, continued)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `aa01c16`, `XCII.338`).
- **Tasks:** T11.53.2 / T11.54.8.2.
- **Scope:** `tools/madd_prelude_x86_check.ml` (new), `src/tools/arith_derive/madd_library.rs`,
  `src/tools/arith_derive/mod.rs`, `src/tools/emit.rs` (two splice points and one refusal
  message), `tests/tools_derive.rs` (one test), `research/sealed/frozen.json`
  (+ `frozen-superseded-aa01c16.json`), `research/receipts/xcii293-refreeze.md`, this receipt,
  and one progress note in `TODO.md`. No change to `src/tools/bridge.ml`, `BIGNUM_OPS`, the
  sealed set, the sealed task ids, the kernel scripts, or any golden answer.
- **Result in one line:** the shared `madd` support library now has an `x86state` mirror that is
  selected when the answer is over `x86state`; the ARM answer remains **byte-identical**. All five
  affected lemmas prove `hyps=0 / mask=[1,2,3]` in the genuine x86 prelude. The armstate/x86state
  type error the XCII.338 candidate hit is **gone**. The x86 candidate still does **not** close:
  the composed tactic now raises `Failure("Unparsed input following term")` because the *derived
  inner invariant* still spells decoded x86 operands and versioned carries as raw HOL variables
  (`qword ptr [r12]`, `r14@0`, `r13@0`). Coverage stays **255/898**; no golden changed.

## 0. Resource record

`free -g` before the first proof/capture:

```
              total        used        free      shared  buff/cache   available
Mem:             125          72          30           0          23          53
Swap:            125          87          37
```

Available memory stayed at or above 36 GB (3 × 12 G) before every build, replay, capture and
test (observed 51–70 GB). Every allocating command ran through `tools/cap.sh 12G`; captures used
`tools/cap.sh --timeout … 12G`. No HOL proof build was run; `.bench/hol-light-stamp3` was not
rebuilt. Disk: 128 G free on the project volume (≥ 3 G throughout).

## 1. The x86-state variant (`tools/madd_prelude_x86_check.ml`)

The ARM support library `tools/madd_prelude_check.ml` is unchanged (its text is inlined into the
ARM `madd` answer and that answer must stay `123653 / f6397ed4…`). A new mirror is produced from
it by substituting the state type in the five lemmas that bind one:

| lemma | line | ARM binder | x86 binder |
| --- | ---: | --- | --- |
| `SUM_RECOVER` | 23 | `(s:armstate)` | `(s:x86state)` |
| `SUBS_LS_STATE` | 106 | `(s:armstate)` | `(s:x86state)` |
| `BIGNUM_FROM_MEMORY_UPDATE_64` | 134 | `(s:armstate)` | `(s:x86state)` |
| `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64` | 272 | `(s:armstate)` | `(s:x86state)` |
| `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` | 311 | `(s:armstate)` `(s':armstate)` | `(s:x86state)` `(s':x86state)` |

Every other byte (proofs, comments, the ten state-free lemmas) is identical. The lemmas use the
state only as the carrier for `read`/`write`/`bignum_from_memory`, so the proofs are unchanged.

**Why duplicate and select rather than generalise.** A single state-polymorphic copy would only be
acceptable if the ARM inlined text remained byte-identical; the safest way to guarantee that is to
leave `tools/madd_prelude_check.ml` untouched and add a mirror. `madd_library_from_repo` is now a
thin wrapper returning the `armstate` generation, so every existing caller is unchanged.

### 1.1 Selection at the splice point

`madd_library_from_repo_for_state(repo, state_type)` reads `MADD_CORE_SCRIPT` plus the ARM prelude
for `"armstate"` and the x86 mirror for anything else. Only one prelude is ever spliced, so their
shared lemma ids cannot collide. The two answer-assembly splice points in `src/tools/emit.rs`
(`inlined_answer_solver_free_with_seed`, `inlined_answer_with`) choose the state from the raw tactic:

```rust
let state_type = if tactic.contains("x86state") { "x86state" } else { "armstate" };
arith_derive::madd_library_from_repo_for_state(repo, state_type)?
```

An ARM `madd` tactic names only `armstate`, so it takes the original branch and the ARM answer is
unchanged; an x86 `madd` tactic names `x86state` (e.g. `(s4:x86state)`), so it splices the mirror.

### 1.2 The five lemmas prove in the genuine x86 prelude

Replayed with the same harness the ARM companion check uses (`.bench/xcii339/x86-replay.sh`,
adapted from `XCII.165`'s `replay.sh`), which opens `X25_prelude_x86` + `X25_defs` — the exact
environment `capture_emitted.sh --arch x86` builds:

```
$ .bench/xcii339/x86-replay.sh tools/madd_prelude_x86_check.ml .bench/xcii339/x86-replay '<the five>'
=== replay exit rc=0 ===
SUM_RECOVER hyps=0 mask=[1,2,3]
SUBS_LS_STATE hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_UPDATE_64 hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 hyps=0 mask=[1,2,3]
BIGNUM_FROM_MEMORY_POINTWISE_FRAME hyps=0 mask=[1,2,3]
===REPLAY_OK===
```

The full 376-line script replays without error, so every state-free lemma (and every dependent
block) proves as well.

## 2. The partial capture — still `Residual 2`, and the library is not involved

Command (verbatim; ran under `tools/cap.sh` via the capture driver):

```
$ tools/capture_emitted.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --mode partial --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --emit-bin target/debug/emit_x86 \
    --workdir .bench/xcii339/x86madd-partial
ROUTE_REASON reason=madd-partial candidate=frame+outer-loop
emitted tactic: .bench/xcii339/x86madd-partial/emitted.tactic bytes=676 sha256=b05446f31e195ced26ee3ffc48a0b12ef45b109d6ebaf4c53bc9d86efa73b5c6
CAPTURE_OUTCOME={"outcome":"Residual","problem":"2a988e9a5a3b35192174e1c36c922bb7bbb26f03f2960da038364df049f4eb61","attempt":"c5259c90863b68bab9a73c9dbd364d2b179042a66b3f7740008cc0dc3f8f4d49","subgoals":2,"snapshot_sha256":"444d17edb57490c59a55492f2d1e773fd5d7ff508510a5f32f9b5975249fed64","snapshot_bytes":5029,"verified_close":false}
EMITTED_SUBGOALS=2
```

The emitted partial tactic is **byte-identical** to XCII.338's (`676 / b05446f3…`), and the goal
snapshot is the same (`444d17ed…`, `5029 B`): the two residual goals are the `p = 0` and `~(p = 0)`
branch cases of the partial skeleton, whose premise hypotheses are `13 [p = 0]` and
`13 [~(p = 0)]`. The partial path (`muladd_const_partial_tactic`) does not inline the support
library at all, so the library variant cannot change this count — the "suspected cause" in the
XCII.338 brief is **not** the cause of the 2 residual goals. The two goals are the skeleton's
deliberately undischarged `ensures x86` loop obligations.

## 3. The full answer candidate — the type error is fixed, a parse error remains

The default `--mode answer` path still refuses x86 by name (fail-closed: it must not emit a
non-closing candidate). To test the composed candidate on the actual goal, a scratch `emit_x86`
was built with the stale refusal bypassed (`if false && …`, one token, not committed; source
restored immediately):

```
/tmp/emit_x86_xcii339_scratch  sha256=96f0836f0e3a4dd75bc90e5a5c831697974af05df39b7063b639d4a500c33918
```

Applying that candidate in the genuine x86 prelude:

```
$ tools/capture_emitted.sh --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --mode answer --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --emit-bin /tmp/emit_x86_xcii339_scratch \
    --workdir .bench/xcii339/x86madd-answer
emitted tactic: .bench/xcii339/x86madd-answer/emitted.tactic bytes=80834 sha256=2df77f905c59c4db8ab9a732eeba35517ae2c8a4eb4198238fbec1e61ef6bde6
===TACTIC EXCEPTION===
Failure("Unparsed input following term")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"2a988e9a5a3b35192174e1c36c922bb7bbb26f03f2960da038364df049f4eb61","attempt":"aa232a0f2e424cec5ac3fa1abfee9ca224406a39e30137a277f6501161828496","reason":"Failure(\"Unparsed input following term\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
```

The `s cannot have type armstate and x86state simultaneously` error is gone: the inlined library is
now `x86state` and the library `prove` blocks load and replay. A new, distinct blocker surfaced.

### 3.1 Localising the parse failure

The answer is an OCaml expression whose HOL backtick quotations are parsed at evaluation time, so
the failure is a malformed quotation. Each of the 300 quotations in the tactic body was parsed
individually in the x86 prelude (`.bench/xcii339/parse-quotes.ml`); exactly three fail:

```
FAIL 17: Failure("Unparsed input following term")
FAIL 38: Hol_lib.Noparse
FAIL 232: Failure("Unparsed input following term")
===PARSE_DONE fails=3 total=301===
```

The three failing quotations are the lowered invariant and its consequences; each contains:

```
... nsum {r10 | r10 < i} (\r10. 2 EXP (64 * r10) * nsum {k | ...} (\k. c4 k)) = ...
    c + nsum {r10 | r10 < i} (\r10. ... (\k. (rax k * qword ptr [r12] k)))
    + 2 EXP 64*r14@0 + r13@0 ...
```

`qword ptr [r12]`, `r14@0`, `r13@0` are not HOL terms: they are decoded x86 **operand
spellings** and **versioned carry names** that the derivation records as value names. `lower_name`
returns them verbatim when the token is neither a register role nor an array, and `element_read`
uses the decoded operand as an `operand_function` name. On ARM the analogous tokens are register
names (`x3`, `x6@0` → `val (read X3 s)`), which are valid; on x86 a memory operand is `qword ptr
[r12]` and a versioned carry is `r14@0`. This is the exact new blocker; it is in the derived
relation/invariant naming, not in the support library and not in the tactic vocabulary.

Note the ARM answer renders the same PADOWN invariant through the `rd(ptr,idx,st)` form
(`val (read (memory :> bytes64 …)) * val (read …)`) and carries `h0`/`l0` ghosts; the x86
candidate's inner summary path emits the raw typed names instead. Rendering those through the state
role map (or teaching the derivation that an x86 memory operand is an array element) is the
remaining work.

## 4. Goldens — byte-identical

Re-emitted with `--mode answer` after the change:

```
29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  arm.bignum_add
123653 f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  arm.bignum_madd
25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  x86.bignum_add
5760   9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  x86.bignum_muladd10
```

All four match the XCII.323/XCII.338 acceptance set (`arm.add` `29473/8daa5155…`,
`arm.madd` `123653/f6397ed4…`, `x86.add` `25663/2b098f22…`, `x86.muladd10`
`5760/9c605873…`). The x86 `madd` route refuses, so there is no x86 `madd` answer and its golden is
unchanged by construction.

## 5. Re-freeze (the engine binaries changed)

`src/tools/emit.rs` and `src/tools/arith_derive/madd_library.rs` changed, so both release engine
binaries changed and the XCII.326 freeze became stale. Release binaries rebuilt, freeze generated
twice, `cmp` identical, committed. Full text appended to `research/receipts/xcii293-refreeze.md`
under the XCII.339 heading; the superseded file is
`research/sealed/frozen-superseded-aa01c16.json` (the freeze carried by HEAD `aa01c16`).

| | superseded (`aa01c16`) | new (`XCII.339`) |
| --- | --- | --- |
| `emit` | `91c72a2b7c9d…` | `4b1dd7b69353…` |
| `emit_x86` | `0b867ff4e897…` | `27374df3aff0…` |

Full new digests: `emit` `4b1dd7b693536a8fde13a53baad795f9672c94f5dafc2e7d69e4171a18548a7b`
(5,429,920 B), `emit_x86` `27374df3aff0329377bea45067a4769ef078058f97923b5d6102258234be8c6e`
(5,285,216 B). `frozen.json` sha256 is
`3dae04fc11b709b8597d05d6b96823db7f54be7326832691c1f9efb4dd58d883`; `manifest_sha256` is
`4437f90f…` (the frozen target selection did not change); `egress: unverified`.
`tests/xcii228_sealed_freeze.rs` is green (4/4). No sealed target ran under this freeze, and no
sealed ARM `muladd10` was probed. `tools/madd_prelude_x86_check.ml` is a non-sealed proof script and
is deliberately **not** added to the sealed freeze's kernel-script set: the sealed set is ARM and
never inlines the x86 mirror, so the trusted base does not grow.

## 6. Validation

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile … rc=0
$ tools/cap.sh 12G -- cargo build --release --offline --bin emit --bin emit_x86
    Finished `release` profile … rc=0
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_derive
    test result: ok. 31 passed; 0 failed  (incl. the new test below)
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
    test result: ok. 4 passed; 0 failed
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline --no-fail-fast
    rc=0; every `test result: ok`; 0 failed
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … rc=0
```

New test in `tests/tools_derive.rs`:

- `the_x86_support_library_differs_only_in_the_state_binders` — the ARM generation is unchanged
  and is what `madd_library_from_repo`/`madd_library_from_repo_for_state(repo,"armstate")` return;
  the x86 generation contains `(s:x86state)` and no `:armstate`; substituting the two state
  binders in the ARM text reproduces the x86 text exactly; the three scripts are tracked.

## 7. Provenance and scope

- **Cross-ISA transfer, not discovery** (protocol §14). The x86 `madd` is an exposed analogue; the
  sealed set contains `arm.bignum_madd`, not the x86 one. The x86 statement and object are exposed;
  no sealed query or proof was read, probed, or emitted.
- The derivation is the shared one; the support library is the canonical lemma set with only the
  state binder changed. The x86 mirror is verified in the genuine x86 prelude, not assumed.
- **Not claimed:** an x86 `madd` answer, a judge `OK`, a dependency-closed replay, or coverage 256.
  The default x86 `madd` route still refuses and writes no answer file. The new measured blocker is
  the un-lowered decoded x86 operand / versioned carry names in the derived invariant
  (`qword ptr [r12]`, `r14@0`, `r13@0`).

## 8. Files

- `tools/madd_prelude_x86_check.ml` — new x86-state mirror (armstate → x86state in the five
  state-binding lemmas).
- `src/tools/arith_derive/madd_library.rs` — `MADD_PRELUDE_X86_SCRIPT`,
  `madd_library_from_repo_for_state`; `madd_library_from_repo` delegates with `"armstate"`.
- `src/tools/arith_derive/mod.rs` — export the new items.
- `src/tools/emit.rs` — select the variant by the tactic's state type at both splice points;
  the x86 refusal message now names the measured parse blocker.
- `tests/tools_derive.rs` — the state-binder test.
- `research/sealed/frozen.json` (+ `frozen-superseded-aa01c16.json`),
  `research/receipts/xcii293-refreeze.md` — re-freeze.
- `TODO.md` — progress note under T11.53.2 (checkboxes unchanged; not closed).
