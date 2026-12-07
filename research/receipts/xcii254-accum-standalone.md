# XCII.254 — the standalone, kernel-checked state-free accumulator theorem and the general addition-carry lemma

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `962b068` (checked out; no commit, no branch, no push — the orchestrator commits)
- **Status:** kernel-checked on the existing stamped image (`.bench/hol-light-stamp3`); no
  rebuild, no re-freeze, no emitter change.
- **Result in one line:** both `ADD_CARRY_BITVAL` and `MADD_ACC_FOLD_STATEFREE` close with
  `hyps=0` and axiom stamp `[1; 2; 3]`; the check prints `===ACCUM_CLOSURE_OK===`.

## 1. The two theorems

Checked by `tools/accum_closure_check.ml`, which is self-contained: it loads only the standard
`Library/words.ml` (for `bitval`/`BITVAL_CLAUSES`) and nothing from the project tree (not
`tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum base). It is a self-contained copy of
the statements so the kernel check does not depend on how `bridge.ml` or the emitter is wired.

### D1 — `ADD_CARRY_BITVAL` (addition counterpart of `SUB_FLAG_ARITH`)

```
|- !B (b:bool) s x y:num.
     0 < B /\ s < B /\ B * bitval b + s = x + y
     ==> (b <=> B <= x + y)
```

This is the general addition-carry characterisation: `B` is arbitrary, there is no 64, no
routine name and no field constant. It is the addition counterpart of the subtraction form
`SUB_FLAG_ARITH` already in `tools/bridge.ml`. It is held **standalone** in
`tools/accum_closure_check.ml`; folding it into `bridge.ml` is **deferred** for the reason in
§5 (it is not a madd-specific inline helper, which was the review's actual concern).

### D2 — `MADD_ACC_FOLD_STATEFREE` (state-free accumulator identity)

```
|- !h0 l0 Z b2 b3 s2 s3:num.
     h0 < 2 EXP 64 /\
     l0 < 2 EXP 64 /\
     Z < 2 EXP 64 /\
     b2 = bitval (2 EXP 64 <= l0 + Z) /\
     b3 = bitval (2 EXP 64 <= h0 + b2) /\
     s2 = (l0 + Z) MOD 2 EXP 64 /\
     s3 = (h0 + b2) MOD 2 EXP 64
     ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
         2 EXP 64 * h0 + l0 + Z
```

No live state, no memory and no registers: the two carry bits and the two truncated digit
sums are *named hypotheses*, and the conclusion is the exact two-word reassembly. The proof
text is the verified `MADD_ACC_FOLD` proof from `src/tools/emit.rs` (that proof was checked at
`.bench/xcii244/probe/fold_only.out` → `=== MADD_ACC_FOLD OK ===`).

## 2. Verbatim kernel output

`free -g` recorded immediately before the run (§7a): `total 125, used 46, free 38,
buff/cache 39, available 78`.

Command (one process, capped; `--timeout 1800`):

```
tools/cap.sh --timeout 1800 6G -- bash -c 'cat tools/accum_closure_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

(`LINE_EDITOR=env` is required because `ledit` is not installed on this host and `hol.sh`
defaults to it; `env` is a no-op launcher with the same command tail.)

First run — a load failure, reported rather than hidden. The stamped core image does not
preload the word library, so the first invocation stopped with:

```
Error: Unbound value BITVAL_CLAUSES
Error: Unbound value bitval
Error: Unbound value ADD_CARRY_BITVAL
Error: Unbound value accum_theorems
```

Fix: the script now starts with `needs "Library/words.ml";;`, i.e. the canonical `bitval`,
not a local stand-in. Re-run (once) — stdout tail verbatim (the leading `#` are the OCaml
toplevel prompts):

```
#           ADD_CARRY_BITVAL hyps=0 stamp=[1; 2; 3]
MADD_ACC_FOLD_STATEFREE hyps=0 stamp=[1; 2; 3]
val it : unit = ()
#   val it : unit = ()
#   val standard_mask : thm -> bool = <fun>
#           ===ACCUM_CLOSURE_OK===
val it : unit = ()
#
cap.sh: group=1405062 rc=0 sampled_group_peak_rss_kb=250408 max_process_vmhwm_kb=238628
```

Exit status `0`; `check_axioms ()` printed nothing (success). Both theorems carry no
hypotheses and exactly the three permitted axioms (`1 = ETA_AX`, `2 = SELECT_AX`,
`3 = INFINITY_AX`).

| theorem | hyps | axiom stamp |
|---|---:|---|
| `ADD_CARRY_BITVAL` | 0 | `[1; 2; 3]` |
| `MADD_ACC_FOLD_STATEFREE` | 0 | `[1; 2; 3]` |

`===ACCUM_CLOSURE_OK===`

## 3. The Level 1–4 test framework (review A §7)

| level | what it establishes | status |
|---|---|---|
| **Level 1 — emission** | The emitter constructs the accumulator close text from the decoded relations. The state-free identity is emitted as a local tactic lemma (`MADD_ACC_CLOSE_HELPERS` in `src/tools/emit.rs`). | **Implemented** (XCII.239/242). |
| **Level 2 — isolated theorem** | Each lemma is proved once, standalone, on the stamped kernel, with `hyps=0` and mask `[1; 2; 3]`. | **This receipt.** `ADD_CARRY_BITVAL` and `MADD_ACC_FOLD_STATEFREE` both pass (`===ACCUM_CLOSURE_OK===`). |
| **Level 3 — live instantiation** | The emitter applies the same identity inside the real obligation through a **fully instantiated `ISPECL`** of `MADD_ACC_FOLD` (with the `(sum_s2:int64)`/`(sum_s3:int64)` type pin), and the ARM `bignum_madd` close reaches `EMITTED_SUBGOALS=0`. | **Implemented** (XCII.242; closed XCII.245). |
| **Level 4 — end-to-end certification** | The official evaluator admits the sealed target: `arm.bignum_madd.BIGNUM_MADD_CORRECT` judges `OK` / `PROFILE … 4.763 OK`. | **Implemented** (XCII.245/246). |

**Level 2 does not substitute for Level 3 or Level 4.** A standalone theorem says the
mathematics is true in the kernel; it does not say the emitter instantiates it at the right
terms, in the right place, or that the official evaluator accepts the resulting artifact.
Today Level 3 and Level 4 are evidenced independently by XCII.242/245/246; this receipt adds
the missing Level 2 evidence but changes neither of them.

## 4. FRF diagnostic-class mapping (review A §6)

The Fact-Retention Framework (`src/tools/forensics.rs`) is **exploration-plane data**. It is
not a proof object and the trusted checker never reads it. Its failure-class enum still has
**two** variants (`SemanticDependencyLoss`, `RepresentationIncompatibility`); it was **not**
expanded. The seven classes named by the review map as follows.

| review class | current FRF mechanism | status |
|---|---|---|
| missing mathematical relationship | `trace_unavailable`: `required_facts` vs `retained_facts`; a lost relationship is recorded as `FailureClass::SemanticDependencyLoss`. | **Implemented** (XCII.247). |
| missing semantic fact | `trace_unavailable` / `trace_unavailable_deep` (`retained_elsewhere`, `derivable`, equivalence closure); class `SemanticDependencyLoss`. | **Implemented** (XCII.247). |
| equivalent-but-incompatible representation | `trace_unavailable_deep` follows the symmetric-transitive equivalence closure (`through_equivalents`); class `RepresentationIncompatibility`. Limitation recorded by XCII.248: a type under-constraint (`sum_s2 : ?word`) has no dedicated typed-provenance class, so it is recorded in the closest existing class with the mismatch stated. | **Partially implemented** (no dedicated typed-provenance class; enum unchanged). |
| incorrect theorem instantiation | No FRF record. The `madd` instantiation defect was fixed operatively by the `(sum_s2:int64)` type pin and the fully instantiated `ISPECL`, not diagnosed by a typed-instance checker. | **Not yet implemented.** |
| failed tactic composition | No FRF record. Composition failure is observable only at close time through the strict controls (`TEKMERION_STRICT_ACC`, `TEKMERION_STRICT_ZT`), which are not ledger entries. | **Not yet implemented.** |
| swallowed failure | No FRF record. `TRY`-guarded closes are made observable by the strict controls (guard removed, arm ends in `NO_TAC`), not by a ledger diagnostic. `refute_locally` records local refutation evidence, not swallowing. | **Not yet implemented.** |
| excessive context | No FRF record; the ledger records assumptions/uses but has no context-size cause. | **Not yet implemented.** |

This is a documentation mapping only. It does not add an enum variant and does not claim that
any of the "not yet implemented" classes is covered by the two existing ones.

## 5. `tools/bridge.ml` — the fold-in is deferred, and why

The review asks that the general lemma live in `tools/bridge.ml` rather than as a
madd-specific inline helper. The second half of that concern is fully met: the lemma is general
(arbitrary `B`, no routine name, no field constant) and is proved standalone with `hyps=0`.
The first half — placing it in `bridge.ml` — is **deferred to a dedicated library-change event**,
for a concrete reason found while doing it:

`tools/bridge.ml` is inlined **whole** into every shipped answer (`tests/tools_emit.rs`; the
`inline_answer` part list is pinned at 390 parts and `tests/tools_receipt.rs` pins
`BRIDGE_DIGEST`). Adding one top-level phrase therefore:

1. changes all 27 reference answers under `tests/fixtures/answers/` (348034 vs 347665 bytes for
   `x86.bignum_add_p25519`, first difference at the inserted lemma);
2. moves `BRIDGE_DIGEST` and the part count (390 -> 391); and
3. for the four rows emitted on the `inlined_answer` path, moves the answer identity that
   `research/axis-a/current-emission.csv` and the identity bindings record.

That is a band-of-record library change (golden re-record, digest/part-count update, identity
rebinding, then a prelude rebuild and re-freeze), not a side effect that should ride along with
an unused lemma. Doing it here would have rebound accepted answers while the pilot engine is
frozen (XCII.252) and the `madd` artifact is settled (XCII.245). The edit was therefore
**reverted**; the general lemma remains proved and available in the standalone check, which is
the Level-2 evidence the review asked for. When the library is next revised deliberately, this
lemma is added to `bridge.ml` in that event, with the goldens re-recorded and the freeze
re-taken in the same commit.

## 6. D4 — the `loadt` bridge test is omitted, and why

`tools/hol_tests/accum_closure.ml` was **not** added. The full `loadt tools/bridge.ml` needs
`bignum_of_wordlist` and `BIGNUM_OF_WORDLIST_EQ_0`, which live in the s2n-bignum base
(`.bench/s2n-bignum/common/bignum.ml`), not in the stamped core image; `bridge.ml` also needs
the CaDiCaL/`csat_lib` session that `bridge_flag_wordify.ml` sets up. Loading all of that is
heavy and its failure would be pre-existing, not a result of this change. Per the brief the
optional test is omitted; the standalone check in §2 is the kernel evidence for
`ADD_CARRY_BITVAL`.

## 7. Scope

- **`src/tools/emit.rs` was NOT changed.** The frozen engine still uses the inline
  `MADD_ACC_FOLD` local to the emitted tactic. Folding `ADD_CARRY_BITVAL` into the prelude
  would require a prelude rebuild and a re-freeze; that is a separate, recorded event and is
  not done here.
- No sealed artifact, `frozen.json`, `coverage`, `arith_derive`, prelude or `.bench/` content
  was modified.
- **No new target is claimed.** Coverage stays **254/898**. No new `madd`-style target is
  admitted or re-admitted by this receipt.
- No existing test was weakened or deleted.

## 8. Commands run

```
free -g
# total 125, used 46, free 38, buff/cache 39, available 78

tools/cap.sh --timeout 1800 6G -- bash -c 'cat tools/accum_closure_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
# ... (first run: Unbound value bitval -> needs "Library/words.ml" added)
# ... ADD_CARRY_BITVAL hyps=0 stamp=[1; 2; 3]
# ... MADD_ACC_FOLD_STATEFREE hyps=0 stamp=[1; 2; 3]
# ... ===ACCUM_CLOSURE_OK===
# cap.sh: group=1405062 rc=0 sampled_group_peak_rss_kb=250408 max_process_vmhwm_kb=238628

tools/cap.sh 12G -- cargo test --offline --test xcii254_accum_standalone
# running 2 tests ... test result: ok. 2 passed; 0 failed; 0 ignored
tools/cap.sh 12G -- cargo test --offline
# 171 test-result-ok blocks, 0 FAILED (green; the bridge.ml edit was reverted)
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# Finished `dev` profile ... rc=0
git --no-optional-locks status --short
git --no-pager diff --stat
```

The check line above is verbatim from this session. The first run's `Unbound value bitval` is
reported, not erased: the run that produced `===ACCUM_CLOSURE_OK===` is the one with
`needs "Library/words.ml"` at the top of the check script.

## 9. Acceptance status — the bridge fold-in was reverted; the suite is green

While evaluating D1, the orchestrator found that editing `tools/bridge.ml` cascades exactly as
§5 describes (27 reference answers, `BRIDGE_DIGEST`, part count 390 -> 391, and the
`inlined_answer` identities). That is a deliberate library-change event, so the edit was
**reverted** and the general lemma kept standalone. With `bridge.ml` restored to `HEAD`:

- `tools/bridge.ml` is byte-identical to `HEAD` (no `ADD_CARRY_BITVAL` in it);
- the targeted test `xcii254_accum_standalone` passes (2 tests);
- the full suite is green (171 `test result: ok` blocks, 0 FAILED);
- clippy is clean.

The kernel result in §2 stands on its own: both theorems are checked on the stamped image with
`hyps=0` and mask `[1; 2; 3]`. The bridge fold-in is recorded as deferred (§5), not as done. No
answer, identity, coverage row or freeze was changed by this receipt.

## 10. Correction (XCII.262)

The text in §1 says "The proof text is the verified `MADD_ACC_FOLD` proof from
`src/tools/emit.rs`". Precisely: `tools/accum_closure_check.ml` carries its **own**
tactic proof of `MADD_ACC_FOLD_STATEFREE`, adapted from the `MADD_ACC_FOLD` proof
embedded in `src/tools/emit.rs`. It is not the same text and it does not load
`emit.rs`; the two are the same construction, written independently in the check
script. This does not change the kernel result (§2): both theorems still close with
`hyps=0` and stamp `[1; 2; 3]`.
